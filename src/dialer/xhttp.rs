use super::*;
use http_body_util::{BodyExt, Full};
use hyper::{Request, body::Bytes, client::conn::http1};
use hyper_util::rt::TokioIo;

fn parse(m: Message, p: &Profile) -> Result<(Request<()>, bool)> {
    ensure!(m.is_text() && m.len() <= 65536);
    let t: Task = serde_json::from_str(m.to_text()?)?;
    let get = t.stream == Some(true);
    ensure!(if get {
        t.method == "GET"
    } else {
        let method = p
            .xhttp_extra
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("uplinkHTTPMethod"))
            .and_then(|(_, v)| v.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("POST");
        t.method == method && matches!(method, "POST" | "PUT" | "PATCH" | "GET")
    });
    let u = url::Url::parse(&t.url)?;
    let base = p
        .path
        .split('?')
        .next()
        .unwrap_or("/")
        .trim_end_matches('/');
    ensure!(
        u.scheme() == "https"
            && u.host_str() == Some(p.host.to_ascii_lowercase().as_str())
            && u.username().is_empty()
            && u.password().is_none()
            && u.fragment().is_none()
            && (u.port().is_none() || u.port() == Some(p.port))
            && (u.path() == base || u.path().starts_with(&format!("{base}/")))
    );
    let mut req = Request::builder()
        .method(t.method.as_str())
        .uri(&u[url::Position::BeforePath..])
        .header(
            "Host",
            &u[url::Position::BeforeHost..url::Position::AfterPort],
        )
        .header("Connection", "close");
    if let Some(r) = t.extra.referrer {
        req = req.header("Referer", r);
    }
    if let Some(h) = t.extra.headers {
        for (k, v) in h.as_object().context("invalid headers")? {
            ensure!(crate::config::allowed_header(k));
            if let Some(values) = v.as_array() {
                for value in values {
                    req = req.header(k, value.as_str().context("invalid header")?);
                }
            } else {
                req = req.header(k, v.as_str().context("invalid header")?);
            }
        }
    }
    if let Some(cookies) = t.extra.cookies {
        let mut pairs = Vec::new();
        for (key, value) in cookies.as_object().context("invalid XHTTP cookies")? {
            let encode = |s: &str| {
                url::form_urlencoded::byte_serialize(s.as_bytes())
                    .collect::<String>()
                    .replace('+', "%20")
            };
            pairs.push(format!(
                "{}={}",
                encode(key),
                encode(value.as_str().context("invalid cookie")?)
            ));
        }
        if !pairs.is_empty() {
            req = req.header("Cookie", pairs.join("; "));
        }
    }
    Ok((req.body(())?, get))
}

pub(super) async fn session(
    mut ws: Ws<TcpStream>,
    m: Message,
    p: &Profile,
    c: &tls::Connector,
    ani: Option<&Engine>,
    drivers: super::Drivers,
) -> Result<()> {
    let (req, get) = match parse(m, p) {
        Ok(v) => v,
        Err(e) => {
            ws.send(Message::text("fail")).await?;
            return Err(e);
        }
    };
    ws.send(Message::text("ok")).await?;
    let body = if get {
        Bytes::new()
    } else {
        let Message::Binary(b) = timeout(WAIT, ws.next())
            .await?
            .context("missing upload")??
        else {
            anyhow::bail!("expected binary upload")
        };
        b
    };
    let size = body.len();
    let exchange = async {
        let io = TokioIo::new(transport(p, c, ani).await?);
        let classify = |e: hyper::Error| {
            if ani.is_some() {
                recovery::transport(e)
            } else {
                e.into()
            }
        };
        let (mut tx, conn) = http1::handshake(io).await.map_err(classify)?;
        let driver = {
            let mut set = drivers.lock().unwrap();
            while set.try_join_next().is_some() {}
            let done = Completed;
            crate::lab_event("driver");
            set.spawn(async move {
                let _done = done;
                let _ = conn.await;
            })
        };
        let guard = Driver(driver);
        let response = tx
            .send_request(req.map(|_| Full::new(body)))
            .await
            .map_err(classify)?;
        if ani.is_some() && !response.status().is_success() {
            return Err(recovery::http(response.status()));
        }
        ensure!(
            response.status().is_success(),
            "XHTTP status {}",
            response.status()
        );
        Ok::<_, anyhow::Error>((response.into_body(), guard))
    };
    let response = timeout(WAIT, exchange).await.map_err(|e| {
        if ani.is_some() {
            recovery::timeout(e)
        } else {
            e.into()
        }
    });
    if !get {
        let ok = matches!(response, Ok(Ok(_)));
        ws.send(Message::text(if ok { "ok" } else { "fail" }))
            .await?;
        if ok {
            UP.fetch_add(size as u64, Ordering::Relaxed);
        }
        drop(response??);
    } else {
        let (mut body, _driver) = response??;
        loop {
            tokio::select! {
                msg=ws.next()=>match msg {Some(Ok(Message::Ping(_)|Message::Pong(_)))=>continue,_=>break},
                frame=body.frame()=>{
                    let Some(frame)=frame else {break};
                    if let Ok(bytes)=frame?.into_data(){
                        let len=bytes.len();
                        timeout(WAIT,ws.send(Message::binary(bytes))).await??;
                        DOWN.fetch_add(len as u64,Ordering::Relaxed);
                    }
                }
            }
        }
    }
    ws.close(None).await?;
    Ok(())
}
struct Completed;
impl Drop for Completed {
    fn drop(&mut self) {
        crate::lab_event("driver_done")
    }
}
struct Driver(tokio::task::AbortHandle);
impl Drop for Driver {
    fn drop(&mut self) {
        crate::lab_event("driver_abort");
        self.0.abort();
    }
}

#[test]
fn xhttp_profile_and_task_scope() {
    let mut file: serde_json::Value =
        serde_json::from_str(include_str!("../../config.example.json")).unwrap();
    file["xray"] = serde_json::json!(std::env::current_exe().unwrap());
    let link = file["vless"].as_str().unwrap().replace(
        "type=ws",
        "type=xhttp&mode=auto&host=cdn.example&sni=tls.example",
    );
    file["vless"] = serde_json::json!(link);
    let load = |v: &serde_json::Value| crate::config::from_file(&serde_json::to_vec(v).unwrap());
    let p = load(&file).unwrap();
    assert_eq!(p.tls_name(), "tls.example");
    let config = p.generated();
    let stream = &config["outbounds"][0]["streamSettings"];
    assert_eq!(stream["xhttpSettings"]["mode"], "packet-up");
    assert!(stream.get("wsSettings").is_none());
    let task = |url: &str| {
        Message::text(
            serde_json::json!({"method":"GET","streamResponse":true,"url":url}).to_string(),
        )
    };
    assert!(parse(task("https://cdn.example/ws/id?x=1"), &p).is_ok());
    assert!(parse(task("https://other.example/ws/id"), &p).is_err());
    assert!(parse(task("https://cdn.example/ws-other/id"), &p).is_err());
    file["vless"] = serde_json::json!(link.replace("auto", "stream-one"));
    assert!(load(&file).is_err());
}

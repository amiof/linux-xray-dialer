use crate::ani::{Engine, recovery};
use crate::{Profile, tls};
use anyhow::{Context, Result, ensure};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use futures_util::{
    FutureExt, SinkExt, StreamExt,
    stream::{SplitSink, SplitStream},
};
use serde::Deserialize;
use std::{sync::Arc, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
    task::JoinSet,
    time::{sleep, timeout},
};
use tokio_tungstenite::tungstenite::{Error as WsError, error::ProtocolError};
use tokio_tungstenite::{
    WebSocketStream as Ws, client_async_with_config,
    tungstenite::{Message, client::IntoClientRequest, protocol::WebSocketConfig},
};

use std::sync::atomic::{AtomicU64, Ordering};
pub static UP: AtomicU64 = AtomicU64::new(0);
pub static DOWN: AtomicU64 = AtomicU64::new(0);
pub const MAX_SESSIONS: usize = 256;
const WAIT: Duration = Duration::from_secs(30);
fn limits(performance: bool, local: bool) -> Option<WebSocketConfig> {
    Some(
        WebSocketConfig::default()
            .read_buffer_size(if performance && !local { 16384 } else { 8192 })
            .write_buffer_size(if performance && local { 16384 } else { 0 })
            .max_message_size(Some(1024 * 1024))
            .max_frame_size(Some(1024 * 1024))
            .max_write_buffer_size(2 * 1024 * 1024),
    )
}
#[derive(Deserialize, Default)]
struct Extra {
    protocol: Option<String>,
    referrer: Option<String>,
    headers: Option<serde_json::Value>,
    cookies: Option<serde_json::Value>,
}
#[derive(Deserialize)]
struct Task {
    method: String,
    url: String,
    #[serde(default)]
    extra: Extra,
    #[serde(rename = "streamResponse")]
    stream: Option<bool>,
}
fn request(msg: Message, url: &str) -> Result<tokio_tungstenite::tungstenite::http::Request<()>> {
    ensure!(msg.is_text() && msg.len() <= 16384);
    let t: Task = serde_json::from_str(msg.to_text()?)?;
    ensure!(t.method == "WS" && t.url == url && t.stream != Some(false));
    let mut req = url.into_client_request()?;
    if let Some(ed) = t.extra.protocol {
        ensure!(!ed.is_empty() && URL_SAFE_NO_PAD.decode(&ed)?.len() <= 8192);
        req.headers_mut()
            .insert("Sec-WebSocket-Protocol", ed.parse()?);
    }
    Ok(req)
}
async fn control(port: u16, performance: bool) -> Result<Ws<TcpStream>> {
    let addr = format!("127.0.0.1:{port}");
    let mut tcp = TcpStream::connect(&addr).await?;
    tcp.write_all(format!("GET / HTTP/1.0\r\nHost: {addr}\r\n\r\n").as_bytes())
        .await?;
    let mut buf = Vec::new();
    tcp.take(65536).read_to_end(&mut buf).await?;
    let html = std::str::from_utf8(&buf)?;
    ensure!(html.starts_with("HTTP/1.0 200 ") || html.starts_with("HTTP/1.1 200 "));
    let token = html
        .split_once("/websocket?token=")
        .and_then(|(_, s)| s.get(..36))
        .context("missing token")?;
    let token = uuid::Uuid::parse_str(token)?;
    let tcp = TcpStream::connect(&addr).await?;
    tcp.set_nodelay(true)?;
    Ok(client_async_with_config(
        format!("ws://{addr}/websocket?token={token}"),
        tcp,
        limits(performance, true),
    )
    .await?
    .0)
}
async fn pump<A: AsyncRead + AsyncWrite + Unpin, B: AsyncRead + AsyncWrite + Unpin>(
    mut src: SplitStream<&mut Ws<A>>,
    mut dst: SplitSink<&mut Ws<B>, Message>,
    upstream: bool,
    batch: bool,
) -> Result<()> {
    let mut heartbeat = tokio::time::interval(Duration::from_secs(25));
    heartbeat.tick().await;
    loop {
        let msg = tokio::select! {
            _=heartbeat.tick(), if upstream=>Message::Ping(Default::default()),
            frame=timeout(Duration::from_secs(if upstream { 90 } else { 75 }),src.next())=>match frame?.transpose()?{
                Some(m @ (Message::Text(_)|Message::Binary(_)))=>m,
                // Tungstenite queues a pong and flushes it on the next read.
                Some(Message::Ping(_)|Message::Pong(_))=>continue,
                _=>return Ok(())
            }
        };
        let mut bytes = msg.len() as u64;
        if batch && bytes < 4096 {
            // Drain only frames already available. Never wait to fill a batch.
            let ended = timeout(WAIT, async {
                dst.feed(msg).await?;
                for _ in 1..16 {
                    match src.next().now_or_never() {
                        None => break,
                        Some(Some(Ok(m @ (Message::Text(_) | Message::Binary(_))))) => {
                            bytes += m.len() as u64;
                            dst.feed(m).await?;
                            if bytes >= 16384 {
                                break;
                            }
                        }
                        Some(Some(Ok(Message::Ping(_) | Message::Pong(_)))) => continue,
                        end => {
                            dst.flush().await?;
                            end.flatten().transpose()?;
                            return Ok::<_, WsError>(true);
                        }
                    }
                }
                dst.flush().await?;
                Ok(false)
            })
            .await??;
            DOWN.fetch_add(bytes, Ordering::Relaxed);
            if ended {
                return Ok(());
            }
            continue;
        }
        timeout(WAIT, dst.send(msg)).await??;
        (if upstream { &UP } else { &DOWN }).fetch_add(bytes, Ordering::Relaxed);
    }
}
async fn relay<A: AsyncRead + AsyncWrite + Unpin, B: AsyncRead + AsyncWrite + Unpin>(
    a: &mut Ws<A>,
    b: &mut Ws<B>,
    performance: bool,
) -> Result<()> {
    let (a_tx, a_rx) = a.split();
    let (b_tx, b_rx) = b.split();
    tokio::select! {
        result=pump(a_rx,b_tx,true,false)=>result.context("to_upstream"),
        result=pump(b_rx,a_tx,false,performance)=>result.context("to_xray"),
    }
}
mod xhttp;
async fn transport(
    p: &Profile,
    c: &tls::Connector,
    ani: Option<&Engine>,
) -> Result<Box<dyn tls::Stream>> {
    if p.core_tls() {
        let port = p.tls_port.context("ECH and pcs require managed Xray TLS")?;
        let tcp = TcpStream::connect(("127.0.0.1", port)).await?;
        tcp.set_nodelay(true)?;
        crate::lab_event("bridge");
        return Ok(Box::new(tcp));
    }
    if let Some(engine) = ani {
        return engine.open(p, c).await;
    }
    let tcp = TcpStream::connect((p.address.as_str(), p.port)).await?;
    tcp.set_nodelay(true)?;
    handshake(p, c, tcp, p.fragment).await
}
pub(crate) async fn handshake(
    p: &Profile,
    c: &tls::Connector,
    tcp: TcpStream,
    fragment: crate::config::Fragment,
) -> Result<Box<dyn tls::Stream>> {
    if fragment.enabled {
        c.connect(p.tls_name(), tls::FirstWrite::new(tcp, fragment))
            .await
    } else {
        c.connect(p.tls_name(), tcp).await
    }
}
async fn session(
    mut local: Ws<TcpStream>,
    m: Message,
    p: Arc<Profile>,
    c: tls::Connector,
    ani: Option<Arc<Engine>>,
    drivers: Drivers,
) -> Result<()> {
    let ani = ani.as_deref();
    if p.xhttp {
        return xhttp::session(local, m, &p, &c, ani, drivers).await;
    }
    let open = async {
        let req = request(m, &p.url())?;
        let stream = transport(&p, &c, ani).await?;
        Ok::<_, anyhow::Error>(
            client_async_with_config(req, stream, limits(p.performance, false))
                .await
                .map_err(|e| {
                    if ani.is_some() {
                        recovery::ws(e)
                    } else {
                        e.into()
                    }
                })?
                .0,
        )
    };
    let mut remote = match timeout(WAIT, open).await {
        Ok(Ok(remote)) => remote,
        failed => {
            let _ = timeout(Duration::from_secs(1), local.send(Message::text("fail"))).await;
            return Err(match failed {
                Ok(Err(e)) => e,
                Err(e) if ani.is_some() => recovery::timeout(e),
                _ => anyhow::anyhow!("setup failed"),
            });
        }
    };
    timeout(WAIT, local.send(Message::text("ok"))).await??;
    let result = relay(&mut local, &mut remote, p.performance).await;
    let _ = timeout(Duration::from_secs(1), async {
        tokio::join!(local.close(None), remote.close(None))
    })
    .await;
    result
}

type Drivers = Arc<std::sync::Mutex<JoinSet<()>>>;
#[derive(Default)]
pub struct Sessions {
    tasks: JoinSet<()>,
    drivers: Drivers,
}
impl Sessions {
    pub async fn shutdown(&mut self) {
        self.tasks.shutdown().await;
        let mut drivers = std::mem::take(&mut *self.drivers.lock().unwrap());
        drivers.shutdown().await;
        crate::lab_event("drivers_joined");
    }
}
pub async fn run(
    port: u16,
    p: Profile,
    health: tokio::sync::watch::Sender<(&'static str, usize)>,
) -> Result<()> {
    let mut sessions = Sessions::default();
    let result = run_owned(port, p, health, &mut sessions).await;
    sessions.shutdown().await;
    result
}
pub async fn run_owned(
    port: u16,
    p: Profile,
    health: tokio::sync::watch::Sender<(&'static str, usize)>,
    sessions: &mut Sessions,
) -> Result<()> {
    let ani = Engine::recovery(&p).await?;
    let c = p.backend.build()?;
    let p = Arc::new(p);
    let tasks = &mut sessions.tasks;

    loop {
        while tasks.try_join_next().is_some() {}
        let Ok(Ok(mut ws)) = timeout(
            Duration::from_secs(4),
            control(port, p.performance && !p.xhttp),
        )
        .await
        else {
            health.send_replace(("reconnecting", tasks.len()));
            sleep(Duration::from_millis(300)).await;
            continue;
        };
        let task = loop {
            let state = if tasks.len() == MAX_SESSIONS {
                "at capacity"
            } else {
                "ready"
            };
            health.send_replace((state, tasks.len()));
            tokio::select! {
                _ = tasks.join_next(), if !tasks.is_empty() => continue,
                frame = ws.next() => break frame,
            }
        };
        match task {
            Some(Ok(m)) if m.is_text() => {
                // Xray blocks waiting for the task acknowledgement while the pool is full.
                if tasks.len() == MAX_SESSIONS
                    && timeout(Duration::from_secs(3), tasks.join_next())
                        .await
                        .is_err()
                {
                    let _ = timeout(Duration::from_secs(1), ws.send(Message::text("fail"))).await;
                    continue;
                }
                let (p, c, ani) = (p.clone(), c.clone(), ani.clone());
                let drivers = sessions.drivers.clone();
                tasks.spawn(async move {
                    if let Err(err) = session(ws, m, p, c, ani, drivers).await {
                        log_end(err);
                    }
                });
            }
            _ => sleep(Duration::from_millis(300)).await,
        }
    }
}
fn log_end(err: anyhow::Error) {
    let kind = match err.downcast_ref::<WsError>() {
        Some(WsError::Protocol(ProtocolError::ResetWithoutClosingHandshake)) => "unclean_close",
        Some(WsError::Protocol(_)) => "ws_protocol",
        Some(WsError::Io(_)) => "io",
        Some(_) => "ws",
        None => "setup_or_timeout",
    };
    let direction = match err.to_string().as_str() {
        "to_upstream" => "to_upstream",
        "to_xray" => "to_xray",
        _ => "setup",
    };
    eprintln!(r#"{{"event":"session_ended","kind":"{kind}","direction":"{direction}"}}"#)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn task() {
        let url = "wss://example.org/ws";
        let msg = |u: &str, ed: &str| {
            Message::text(serde_json::json!({"method":"WS","url":u,"extra":{"protocol":ed},"streamResponse":true}).to_string())
        };
        assert_eq!(
            request(msg(url, "AQI"), url).unwrap().headers()["sec-websocket-protocol"],
            "AQI"
        );
        assert!(request(msg("wss://other/ws", "AQI"), url).is_err());
        assert!(request(msg(url, "!!"), url).is_err());
        assert!(request(Message::text("{"), url).is_err());
    }

    #[tokio::test]
    async fn duplex_and_ping() {
        for performance in [false, true] {
            UP.store(0, Ordering::Relaxed);
            DOWN.store(0, Ordering::Relaxed);
            check_relay(performance).await;
        }
    }
    async fn check_relay(performance: bool) {
        use tokio_tungstenite::tungstenite::protocol::Role;
        let (a, b) = tokio::io::duplex(2048);
        let (c, d) = tokio::io::duplex(2048);
        let mut local = Ws::from_raw_socket(a, Role::Server, None).await;
        let mut upstream = Ws::from_raw_socket(d, Role::Server, None).await;
        let mut x = Ws::from_raw_socket(b, Role::Client, limits(performance, true)).await;
        let mut y = Ws::from_raw_socket(c, Role::Client, limits(performance, false)).await;
        let task = tokio::spawn(async move { relay(&mut x, &mut y, performance).await });
        timeout(Duration::from_secs(2), async {
            upstream.send(Message::Ping(vec![7].into())).await.unwrap();
            assert_eq!(
                upstream.next().await.unwrap().unwrap(),
                Message::Pong(vec![7].into())
            );
            local.send(Message::binary(vec![1, 2])).await.unwrap();
            upstream.send(Message::text("hello")).await.unwrap();
            assert_eq!(local.next().await.unwrap().unwrap(), Message::text("hello"));
            assert_eq!(
                upstream.next().await.unwrap().unwrap(),
                Message::binary(vec![1, 2])
            );
            assert_eq!(UP.load(Ordering::Relaxed), 2);
            assert_eq!(DOWN.load(Ordering::Relaxed), 5);
            for i in 0..40 {
                upstream.feed(Message::binary(vec![i; 16])).await.unwrap();
            }
            upstream.flush().await.unwrap();
            for i in 0..40 {
                assert_eq!(
                    local.next().await.unwrap().unwrap(),
                    Message::binary(vec![i; 16])
                );
            }
            local.close(None).await.unwrap();
            task.await.unwrap().unwrap();
        })
        .await
        .unwrap();
    }
}

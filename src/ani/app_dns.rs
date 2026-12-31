use super::*;
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use hickory_resolver::proto::{
    op::{Message, MessageType, Query, ResponseCode},
    rr::{Name, RecordType},
};
use http_body_util::{BodyExt, Empty, Limited};
use hyper::{Request, body::Bytes, client::conn::http1};
use hyper_util::rt::TokioIo;
use settings::AppDns;

pub struct Client {
    policy: AppDns,
    tls: crate::tls::Connector,
}
impl Client {
    pub fn load(dir: &std::path::Path) -> Result<Option<Self>> {
        settings::app_dns(dir)?
            .map(|policy| {
                Ok(Self {
                    policy,
                    #[cfg(unix)]
                    tls: crate::tls::Backend::Openssl.build()?,
                    #[cfg(windows)]
                    tls: crate::tls::Backend::Rustls.build()?,
                })
            })
            .transpose()
    }
    async fn query(&self, host: &str, kind: RecordType, ip: IpAddr) -> Result<Vec<IpAddr>> {
        let p = &self.policy;
        let mut q = Message::query();
        q.metadata.recursion_desired = true;
        q.add_query(Query::query(
            Name::from_ascii(format!("{}.", host.trim_end_matches('.')))?,
            kind,
        ));
        let wire = URL_SAFE_NO_PAD.encode(q.to_vec()?);
        let socket = TcpStream::connect((ip, 443)).await?;
        socket.set_nodelay(true)?;
        let stream = manual::Stream::new(socket, p.split.then_some(backend::Operation::SniRecord));
        let tls = self.tls.connect(&p.name, stream).await?;
        let (mut tx, driver) = http1::handshake(TokioIo::new(tls)).await?;
        let request = Request::get(format!("{}?dns={wire}", p.path))
            .header("Host", &p.name)
            .header("Accept", "application/dns-message")
            .body(Empty::<Bytes>::new())?;
        let receive = async {
            let response = tx.send_request(request).await?;
            ensure!(
                response.status() == 200
                    && response
                        .headers()
                        .get("content-type")
                        .and_then(|v| v.to_str().ok())
                        .is_some_and(|v| v.split(';').next() == Some("application/dns-message")),
                "invalid DoH response"
            );
            let bytes = Limited::new(response.into_body(), 65535)
                .collect()
                .await
                .map_err(|_| anyhow::anyhow!("invalid DNS body"))?
                .to_bytes();
            let reply = Message::from_vec(&bytes)?;
            ensure!(
                reply.metadata.id == q.metadata.id
                    && reply.metadata.message_type == MessageType::Response
                    && !reply.metadata.truncation
                    && reply.metadata.response_code == ResponseCode::NoError
                    && reply.queries == q.queries,
                "DNS response mismatch or negative answer"
            );
            let mut name = q.queries[0].name().clone();
            for _ in 0..8 {
                let Some(next) = reply.answers.iter().find_map(|r| match &r.data {
                    hickory_resolver::proto::rr::RData::CNAME(alias) if r.name == name => {
                        Some(alias.0.clone())
                    }
                    _ => None,
                }) else {
                    break;
                };
                name = next;
            }
            Ok::<_, anyhow::Error>(
                reply
                    .answers
                    .iter()
                    .filter(|r| r.name == name && r.record_type() == kind)
                    .filter_map(|r| r.data.ip_addr())
                    .take(8)
                    .collect::<Vec<_>>(),
            )
        };
        tokio::pin!(receive);
        tokio::select! {biased; r=&mut receive=>r,done=driver=>{done?;receive.await}}
    }
    pub async fn resolve(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>> {
        if let Ok(ip) = host.parse() {
            return Ok(vec![SocketAddr::new(ip, port)]);
        }
        let mut last = anyhow::anyhow!("No DoH addresses");
        for &ip in &self.policy.addresses {
            let pair = async {
                tokio::join!(
                    self.query(host, RecordType::A, ip),
                    self.query(host, RecordType::AAAA, ip)
                )
            };
            match timeout(
                Duration::from_millis(2500.min(5600 / self.policy.addresses.len() as u64)),
                pair,
            )
            .await
            {
                Ok((a, b)) => {
                    let mut ips = Vec::new();
                    for answer in [a, b] {
                        match answer {
                            Ok(v) => ips.extend(v),
                            Err(e) => last = e,
                        }
                    }
                    if !ips.is_empty() {
                        return Ok(ips
                            .into_iter()
                            .map(|ip| SocketAddr::new(ip, port))
                            .collect());
                    }
                }
                Err(_) => last = anyhow::anyhow!("DoH timeout"),
            }
        }
        Err(last.context("Encrypted DNS failed"))
    }
}
pub async fn configure(
    dir: &std::path::Path,
    p: &mut crate::Profile,
    check: bool,
) -> Result<Option<AppDns>> {
    let Some(client) = Client::load(dir)? else {
        return Ok(None);
    };
    if !check {
        let ips = client.resolve(&p.address, p.port).await?;
        let addr = ips
            .iter()
            .find(|a| a.is_ipv4() || !p.ipv4_only)
            .context("no compatible VPN endpoint address")?;
        p.address = addr.ip().to_string();
    }
    p.dns = Some(client.policy.addresses[0]);
    Ok(Some(client.policy))
}
pub fn apply(config: &mut serde_json::Value, d: &AppDns) {
    use serde_json::json;
    config["dns"] = json!({"hosts":{(d.name.clone()):d.addresses},"servers":[format!("https://{}{}",d.name,d.path)],"tag":"app-doh","disableFallback":true});
    if config["routing"].is_null() {
        config["routing"] = json!({"rules":[]})
    }
    config["routing"]["rules"].as_array_mut().unwrap().insert(
        0,
        json!({"type":"field","inboundTag":["app-doh"],"outboundTag":"vpn"}),
    );
    for out in config["outbounds"].as_array_mut().unwrap() {
        match out["tag"].as_str() {
            Some("dns-out") => {
                out["settings"] = json!({"nonIPQuery":"drop"});
                out.as_object_mut().unwrap().remove("streamSettings");
            }
            Some("direct") => out["settings"] = json!({"domainStrategy":"ForceIP"}),
            Some("vpn") => out["targetStrategy"] = json!("ForceIP"),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn encrypted_dns_takes_priority_in_proxy_and_tun() {
        let dns = AppDns {
            name: "cloudflare-dns.com".into(),
            addresses: vec!["1.1.1.1".parse().unwrap()],
            path: "/dns-query".into(),
            split: true,
        };
        let mut source: serde_json::Value =
            serde_json::from_str(include_str!("../../config.example.json")).unwrap();
        source["xray"] = json!(std::env::current_exe().unwrap());
        source["dns"] = json!("8.8.8.8");
        source["routing"] =
            json!({"rules":[{"kind":"domain","values":["example.org"],"action":"direct"}]});
        for mode in ["proxy", "tun"] {
            source["mode"] = json!(mode);
            let mut profile =
                crate::config::from_file(&serde_json::to_vec(&source).unwrap()).unwrap();
            profile.dns = Some(dns.addresses[0]);
            let mut generated = profile.generated();
            apply(&mut generated, &dns);
            assert_eq!(
                generated["dns"]["servers"][0],
                "https://cloudflare-dns.com/dns-query"
            );
            assert_eq!(generated["dns"]["disableFallback"], true);
            assert_eq!(generated["routing"]["rules"][0]["inboundTag"][0], "app-doh");
            assert_eq!(generated["routing"]["rules"][0]["outboundTag"], "vpn");
            let outbounds = generated["outbounds"].as_array().unwrap();
            assert!(
                outbounds
                    .iter()
                    .any(|o| o["tag"] == "dns-out" && o["settings"]["nonIPQuery"] == "drop")
            );
            assert!(
                outbounds
                    .iter()
                    .any(|o| o["tag"] == "direct" && o["settings"]["domainStrategy"] == "ForceIP")
            );
        }
    }
}

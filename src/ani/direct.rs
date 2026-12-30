use super::*;
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    net::TcpListener,
    task::JoinSet,
};
type Client = BufReader<TcpStream>;

async fn socks(c: &mut Client) -> Result<(String, u16)> {
    ensure!(c.read_u8().await? == 5, "expected SOCKS5");
    let n = c.read_u8().await? as usize;
    let mut buf = [0; 255];
    c.read_exact(&mut buf[..n]).await?;
    if !buf[..n].contains(&0) {
        c.write_all(&[5, 255]).await?;
        anyhow::bail!("no supported authentication")
    }
    c.write_all(&[5, 0]).await?;
    c.read_exact(&mut buf[..4]).await?;
    ensure!(buf[..3] == [5, 1, 0], "expected SOCKS CONNECT");
    let host = match buf[3] {
        1 => std::net::Ipv4Addr::from(c.read_u32().await?).to_string(),
        4 => std::net::Ipv6Addr::from(c.read_u128().await?).to_string(),
        3 => {
            let n = c.read_u8().await? as usize;
            c.read_exact(&mut buf[..n]).await?;
            std::str::from_utf8(&buf[..n])?.to_ascii_lowercase()
        }
        _ => anyhow::bail!("unsupported address type"),
    };
    Ok((host, c.read_u16().await?))
}
async fn http(c: &mut Client) -> Result<(String, u16)> {
    let mut buf = Vec::new();
    while !buf.ends_with(b"\r\n\r\n") {
        ensure!(buf.len() < 8192, "header too large");
        buf.push(c.read_u8().await?);
    }
    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut req = httparse::Request::new(&mut headers);
    ensure!(
        req.parse(&buf)?.is_complete() && req.method == Some("CONNECT"),
        "expected HTTP CONNECT"
    );
    ensure!(
        !req.headers
            .iter()
            .any(|h| ["content-length", "transfer-encoding"]
                .iter()
                .any(|n| h.name.eq_ignore_ascii_case(n))),
        "CONNECT body forbidden"
    );
    let a = req
        .path
        .context("missing authority")?
        .parse::<hyper::http::uri::Authority>()?;
    ensure!(
        !a.as_str().contains('@')
            && settings::valid(&a.host().trim_matches(['[', ']']).to_ascii_lowercase()),
        "invalid CONNECT authority"
    );
    Ok((
        a.host().trim_matches(['[', ']']).to_ascii_lowercase(),
        a.port_u16().context("missing port")?,
    ))
}
fn public_address(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v) => {
            !v.is_private()
                && !v.is_loopback()
                && !v.is_link_local()
                && !v.is_documentation()
                && v.octets()[0] != 0
                && v.octets()[0] < 224
                && !matches!(
                    v.octets(),
                    [100, 64..=127, _, _] | [198, 18..=19, _, _] | [192, 0, 0, _]
                )
        }
        IpAddr::V6(v) => {
            v.segments()[0] >> 13 == 1
                && !matches!(
                    v.segments(),
                    [0x2001, 0..=0x1ff, ..] | [0x2002, ..] | [0x2001, 0xdb8, ..]
                )
        }
    }
}
impl Engine {
    async fn dial(
        &self,
        host: &str,
        port: u16,
        ips: &[IpAddr],
        resolver: &dns::Resolver,
    ) -> Attempt<TcpStream> {
        let start = Instant::now();
        let addrs = if ips.is_empty() {
            match resolver.lookup(host, port).await {
                Ok(a) => a,
                Err(f) => {
                    self.record(&format!("direct/{host}/{port}/dns"), start, Some(f.kind))
                        .await;
                    return Err(f);
                }
            }
        } else {
            ips.iter().map(|ip| SocketAddr::new(*ip, port)).collect()
        };
        let config = self.settings.direct.as_ref().unwrap();
        let key = format!("direct/{host}/{port}/{addrs:?}");
        let mut candidates = Vec::new();
        for addr in &addrs {
            if !config.hosts.contains_key(host) && !public_address(addr.ip()) {
                continue;
            }
            if [config.socks5, config.http_connect].contains(&Some(*addr)) {
                continue;
            }
            let id = format!("{key}/{addr}");
            let mut rank = (1, 0u64, 0u64);
            if addrs.len() > 1 {
                match self.stats(&id, None).await {
                    Ok(s) if s.usable(now()) => {
                        let n = s.ok.saturating_add(s.failed).max(1);
                        rank = (0, s.failed.saturating_mul(1000) / n, s.total_ms / n)
                    }
                    Ok(s) if s.cooling(now()) => rank.0 = 2,
                    Err(e) => eprintln!("ANI profile read failed: {e}"),
                    _ => {}
                }
            }
            candidates.push((rank, *addr, id))
        }
        candidates.sort_by_key(|c| c.0);
        let mut last = None;
        for (_, addr, id) in candidates {
            let start = Instant::now();
            let result = connect(&[addr]).await;
            self.record(&id, start, result.as_ref().err().map(|f| f.kind))
                .await;
            match result {
                Ok(stream) => return Ok(stream),
                Err(f) if f.kind == Kind::Offline => return Err(f),
                Err(f) => last = Some(f),
            }
        }
        Err(last.unwrap_or_else(|| {
            Failure::new(
                Stage::Tcp,
                Kind::Unavailable,
                anyhow::anyhow!("no permitted address"),
            )
        }))
    }
    async fn setup(
        &self,
        c: &mut Client,
        is_socks: bool,
        resolver: &dns::Resolver,
    ) -> Result<TcpStream> {
        let (host, port) = if is_socks {
            socks(c).await?
        } else {
            http(c).await?
        };
        let config = self.settings.direct.as_ref().unwrap();
        let allowed = config
            .hosts
            .get(&host)
            .map(Vec::as_slice)
            .or_else(|| {
                (config.all_domains && settings::valid(&host) && host.parse::<IpAddr>().is_err())
                    .then_some(&[][..])
            })
            .filter(|_| port != 0);
        let result = match allowed {
            Some(ips) => self
                .dial(&host, port, ips, resolver)
                .await
                .map_err(Failure::report),
            None => Err(anyhow::anyhow!("destination denied")),
        };
        if is_socks {
            let mut reply = vec![5, if allowed.is_none() { 2 } else { 1 }, 0];
            let addr = match &result {
                Ok(s) => {
                    reply[1] = 0;
                    s.local_addr()?
                }
                Err(_) => SocketAddr::from(([0; 4], 0)),
            };
            match addr.ip() {
                IpAddr::V4(ip) => {
                    reply.push(1);
                    reply.extend(ip.octets())
                }
                IpAddr::V6(ip) => {
                    reply.push(4);
                    reply.extend(ip.octets())
                }
            }
            reply.extend(addr.port().to_be_bytes());
            c.write_all(&reply).await?;
        } else {
            c.write_all(if result.is_ok() {
                b"HTTP/1.1 200 Connection Established\r\n\r\n"
            } else if allowed.is_none() {
                b"HTTP/1.1 403 Forbidden\r\n\r\n"
            } else {
                b"HTTP/1.1 502 Bad Gateway\r\n\r\n"
            })
            .await?;
        }
        result
    }
}
// Only reframe a complete initial ClientHello record. Preserve trailing records verbatim.
fn split_record(data: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    if data.len() < 9 || data[0] != 22 || data[1] != 3 || !matches!(data[2], 1..=3) || data[5] != 1
    {
        return None;
    }
    let len = u16::from_be_bytes([data[3], data[4]]) as usize;
    if !(42..=16384).contains(&len)
        || data.len() < 5 + len
        || data[6] != 0
        || usize::from(u16::from_be_bytes([data[7], data[8]])) + 4 != len
    {
        return None;
    }
    let mut first = data[..6].to_vec();
    first[3..5].copy_from_slice(&1u16.to_be_bytes());
    let mut rest = data[..3].to_vec();
    rest.extend_from_slice(&((len - 1) as u16).to_be_bytes());
    rest.extend_from_slice(&data[6..]);
    Some((first, rest))
}
async fn pump(
    mut r: impl AsyncRead + Unpin,
    mut w: impl AsyncWrite + Unpin,
    activity: &tokio::sync::watch::Sender<Instant>,
) -> io::Result<u64> {
    let mut buf = [0; 8192];
    let mut bytes = 0;
    loop {
        let n = r.read(&mut buf).await?;
        if n == 0 {
            w.shutdown().await?;
            return Ok(bytes);
        }
        w.write_all(&buf[..n]).await?;
        bytes += n as u64;
        activity.send_replace(Instant::now());
    }
}
async fn upload(
    mut r: impl AsyncRead + Unpin,
    mut w: tokio::net::tcp::OwnedWriteHalf,
    split: bool,
    urgent: bool,
    tx: &tokio::sync::watch::Sender<Instant>,
) -> io::Result<u64> {
    if !split && !urgent {
        return pump(r, w, tx).await;
    }
    let mut buf = vec![0; 8192];
    let mut n = r.read(&mut buf).await?;
    if n > 0
        && buf[0] == 22
        && let Ok(result) = timeout(Duration::from_millis(200), async {
            loop {
                let end = hello::needed(&buf[..n]);
                if end == 0 || end > buf.len() {
                    break;
                }
                while n < end {
                    let got = r.read(&mut buf[n..end]).await?;
                    if got == 0 {
                        return Ok::<_, io::Error>(());
                    }
                    n += got;
                }
            }
            Ok(())
        })
        .await
    {
        result?
    }
    let data = &buf[..n];
    if let Some((first, rest)) = split.then(|| split_record(data)).flatten() {
        w.write_all(&first).await?;
        tokio::time::sleep(Duration::from_millis(5)).await;
        w.write_all(&rest).await?;
    } else {
        #[cfg(target_os = "linux")]
        let data = if let Some(pos) = urgent.then(|| hello::sni_offset(data)).flatten() {
            w.write_all(&data[..pos]).await?;
            hello::urgent(w.as_ref()).await?;
            &data[pos..]
        } else {
            data
        };
        w.write_all(data).await?;
    }
    drop(buf);
    if n > 0 {
        tx.send_replace(Instant::now());
    }
    Ok(n as u64 + pump(r, w, tx).await?)
}
async fn relay(
    client: Client,
    remote: TcpStream,
    idle: Duration,
    split: bool,
    urgent: bool,
) -> Result<()> {
    if split || urgent {
        remote.set_nodelay(true)?
    }
    let (cr, cw) = tokio::io::split(client);
    let (rr, rw) = remote.into_split();
    let start = Instant::now();
    let (tx, mut rx) = tokio::sync::watch::channel(start);
    let copy = async { tokio::try_join!(upload(cr, rw, split, urgent, &tx), pump(rr, cw, &tx)) };
    tokio::pin!(copy);
    loop {
        tokio::select! {
            res = &mut copy => {
                let (up,down) = res.map_err(|e|Failure::classify(Stage::Relay,e.into()).report())?;
                eprintln!(r#"{{"up":{up},"down":{down}}}"#);
                return Ok(())
            },
            res = timeout(idle,rx.changed()) => if res.is_err(){
                let kind = if *rx.borrow()==start {Kind::NoData} else {Kind::Stalled};
                return Err(Failure::new(Stage::Relay,kind,anyhow::anyhow!("idle timeout")).report())
            }
        }
    }
}
async fn bind(addr: Option<SocketAddr>) -> Result<Option<TcpListener>> {
    match addr {
        Some(a) => Ok(Some(TcpListener::bind(a).await?)),
        None => Ok(None),
    }
}
async fn accept(l: &Option<TcpListener>) -> io::Result<TcpStream> {
    match l {
        Some(l) => Ok(l.accept().await?.0),
        None => std::future::pending().await,
    }
}
pub async fn serve(desktop: bool) -> Result<()> {
    let e = Engine::load().await?.context("missing ani.json")?;
    let d = e.settings.direct.as_ref().context("direct mode disabled")?;
    let resolver = Arc::new(dns::Resolver::new(d.encrypted_dns.as_ref())?);
    let socks = bind(d.socks5).await?;
    let http = bind(d.http_connect).await?;
    let mut tasks = JoinSet::new();
    #[cfg(unix)]
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    if desktop {
        println!("ready");
    }
    let parent = async {
        if !desktop {
            return std::future::pending::<()>().await;
        }
        let _ = tokio::io::stdin().read_u8().await;
    };
    tokio::pin!(parent);
    let stop = async {
        #[cfg(unix)]
        tokio::select! {_=term.recv()=>{},_=tokio::signal::ctrl_c()=>{}}
        #[cfg(not(unix))]
        let _ = tokio::signal::ctrl_c().await;
    };
    tokio::pin!(stop);
    loop {
        let (stream, is_socks) = tokio::select! {
            _ = &mut stop => break,
            _ = &mut parent => break,
            Some(res) = tasks.join_next(), if !tasks.is_empty() => { res?; continue },
            s = accept(&socks), if tasks.len() < 256 => (s?,true),
            s = accept(&http), if tasks.len() < 256 => (s?,false)
        };
        let engine = e.clone();
        let resolver = resolver.clone();
        tasks.spawn(async move {
            let mut client = BufReader::new(stream);
            let result = async {
                let remote = timeout(
                    Duration::from_secs(16),
                    engine.setup(&mut client, is_socks, &resolver),
                )
                .await
                .map_err(|e| Failure::new(Stage::Transport, Kind::Timeout, e.into()).report())??;
                relay(
                    client,
                    remote,
                    Duration::from_secs(300),
                    engine.settings.direct.as_ref().unwrap().split_hello,
                    engine.settings.direct.as_ref().unwrap().urgent_sni,
                )
                .await
            }
            .await;
            if let Err(e) = result {
                eprintln!("ANI direct: {e}")
            }
        });
    }
    drop((socks, http));
    if timeout(Duration::from_secs(2), tasks.join_all())
        .await
        .is_err()
    {
        eprintln!("ANI shutdown deadline reached")
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn public_domains_exclude_local_answers() {
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "::1",
            "::ffff:192.168.1.1",
            "169.254.169.254",
            "fd00::1",
        ] {
            assert!(!public_address(ip.parse().unwrap()));
        }
        assert!(public_address("8.8.8.8".parse().unwrap()));
    }
    #[test]
    fn hello_record_preserves_handshake_and_following_data() {
        let mut input = vec![22, 3, 1, 0, 42, 1, 0, 0, 38];
        input.extend(0..38);
        input.extend([20, 3, 3, 0, 1, 1]);
        assert!(split_record(&input[..46]).is_none());
        let (a, b) = split_record(&input).unwrap();
        assert_eq!(a, [22, 3, 1, 0, 1, 1]);
        assert_eq!(&b[..5], &[22, 3, 1, 0, 41]);
        assert_eq!([&a[5..], &b[5..]].concat(), input[5..]);
        input[0] = 23;
        assert!(split_record(&input).is_none());
    }
    use super::*;
    async fn pair() -> (TcpStream, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let a = TcpStream::connect(listener.local_addr().unwrap())
            .await
            .unwrap();
        (a, listener.accept().await.unwrap().0)
    }
    #[tokio::test]
    async fn idle_without_data_and_stalled_after_progress() {
        for (send, expected) in [(false, Kind::NoData), (true, Kind::Stalled)] {
            let (mut client, local) = pair().await;
            let (upstream, mut server) = pair().await;
            if send {
                client.write_all(b"a").await.unwrap()
            }
            let err = relay(
                BufReader::new(local),
                upstream,
                Duration::from_millis(40),
                false,
                false,
            )
            .await
            .unwrap_err();
            assert_eq!(err.downcast_ref::<Kind>(), Some(&expected));
            let mut data = Vec::new();
            server.read_to_end(&mut data).await.unwrap();
            assert_eq!(data.len(), usize::from(send))
        }
    }
    #[tokio::test]
    async fn malformed_connect_is_rejected() {
        for authority in [
            "user@host:443",
            "host",
            "bad..name:443",
            "host:443 HTTP/1.1\r\nTransfer-Encoding: chunked\r\nX:",
        ] {
            let (mut client, server) = pair().await;
            client
                .write_all(format!("CONNECT {authority} HTTP/1.1\r\n\r\n").as_bytes())
                .await
                .unwrap();
            assert!(http(&mut BufReader::new(server)).await.is_err());
        }
    }
    #[tokio::test]
    async fn unsupported_auth_and_http_header_limit() {
        let (mut client, local) = pair().await;
        client.write_all(&[5, 1, 2]).await.unwrap();
        assert!(socks(&mut BufReader::new(local)).await.is_err());
        assert_eq!(client.read_u16().await.unwrap(), 0x05ff);
        let (mut client, local) = pair().await;
        client.write_all(&[b'a'; 8192]).await.unwrap();
        assert!(http(&mut BufReader::new(local)).await.is_err())
    }
}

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
async fn direct_connect(addr: SocketAddr, mss: Option<u16>) -> Attempt<TcpStream> {
    let Some(mss) = mss else {
        return connect(&[addr]).await;
    };
    timed(Stage::Tcp, async {
        #[cfg(target_os = "linux")]
        {
            use std::os::fd::AsRawFd;
            use tokio::net::TcpSocket;
            let socket = if addr.is_ipv4() {
                TcpSocket::new_v4()?
            } else {
                TcpSocket::new_v6()?
            };
            let value = libc::c_int::from(mss);
            // SAFETY: socket and integer remain live for this synchronous call.
            let rc = unsafe {
                libc::setsockopt(
                    socket.as_raw_fd(),
                    libc::IPPROTO_TCP,
                    libc::TCP_MAXSEG,
                    std::ptr::from_ref(&value).cast(),
                    std::mem::size_of_val(&value) as libc::socklen_t,
                )
            };
            if rc != 0 {
                return Err(io::Error::last_os_error().into());
            }
            Ok(socket.connect(addr).await?)
        }
        #[cfg(not(target_os = "linux"))]
        anyhow::bail!("TCP MSS {mss} requires Linux")
    })
    .await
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
                    self.record(
                        &format!("direct/{host}/{port}/dns"),
                        start,
                        self.plan.observe(Some(&f)),
                    )
                    .await;
                    return Err(f);
                }
            }
        } else {
            ips.iter().map(|ip| SocketAddr::new(*ip, port)).collect()
        };
        let config = self.settings.direct.as_ref().unwrap();
        let key = format!("direct/{host}/{port}/{addrs:?}");
        let key = match config.tcp_mss {
            Some(mss) => format!("{key}/mss-{mss}"),
            None => key,
        };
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
            let result = direct_connect(addr, config.tcp_mss).await;
            self.record(&id, start, self.plan.observe(result.as_ref().err()))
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
fn hello_len(data: &[u8]) -> Option<usize> {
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
    Some(len)
}

#[derive(Clone, Copy, PartialEq)]
struct WriteOptions {
    urgent: bool,
    early: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum RecordMode {
    Off,
    Split,
    Multi(usize),
}

pub(super) fn multi_record(data: &[u8], size: usize) -> Option<Vec<u8>> {
    let end = 5 + hello_len(data)?;
    let mut wire = Vec::with_capacity(data.len() + (end / size) * 5);
    for part in data[5..end].chunks(size) {
        wire.extend_from_slice(&data[..3]);
        wire.extend_from_slice(&(part.len() as u16).to_be_bytes());
        wire.extend_from_slice(part);
    }
    wire.extend_from_slice(&data[end..]);
    Some(wire)
}

fn split_record(data: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let len = hello_len(data)?;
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
// Send the TLS header and first payload byte separately.
// This changes write boundaries only, never the handshake bytes.
async fn write_prefix(w: &mut (impl AsyncWrite + Unpin), data: &[u8]) -> io::Result<()> {
    if data.len() <= 6 {
        return w.write_all(data).await;
    }
    w.write_all(&data[..6]).await?;
    tokio::time::sleep(Duration::from_millis(5)).await;
    w.write_all(&data[6..]).await
}

async fn upload(
    mut r: impl AsyncRead + Unpin,
    mut w: tokio::net::tcp::OwnedWriteHalf,
    split: RecordMode,
    options: WriteOptions,
    tx: &tokio::sync::watch::Sender<Instant>,
) -> io::Result<u64> {
    let manual = super::manual::selected().map_err(io::Error::other)?;
    if split == RecordMode::Off && !options.urgent && !options.early && manual.is_none() {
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
    if let RecordMode::Multi(size) = split
        && let Some(wire) = multi_record(data, size)
    {
        if options.early {
            write_prefix(&mut w, &wire).await?;
        } else {
            w.write_all(&wire).await?;
        }
    } else if let Some((first, rest)) = manual
        .and_then(|op| super::manual::split(data, op))
        .or_else(|| {
            (split == RecordMode::Split)
                .then(|| split_record(data))
                .flatten()
        })
    {
        // Split Hello already produces a six-byte first record. Apply the
        // early write to its continuation too, preserving both record lengths.
        if options.early {
            write_prefix(&mut w, &first).await?;
        } else {
            w.write_all(&first).await?;
        }
        if options.early || manual.is_some() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        if options.early && split == RecordMode::Split && manual.is_none() {
            write_prefix(&mut w, &rest).await?;
        } else {
            w.write_all(&rest).await?;
        }
    } else {
        #[cfg(target_os = "linux")]
        let data = if options.urgent
            && let Some(pos) = hello::sni_offset(data)
        {
            if options.early {
                write_prefix(&mut w, &data[..pos]).await?;
            } else {
                w.write_all(&data[..pos]).await?;
            }
            hello::urgent(w.as_ref()).await?;
            &data[pos..]
        } else {
            data
        };
        if options.early
            && !options.urgent
            && split == RecordMode::Off
            && manual.is_none()
            && hello_len(data).is_some()
        {
            write_prefix(&mut w, data).await?;
        } else {
            w.write_all(data).await?;
        }
    }
    drop(buf);
    if n > 0 {
        tx.send_replace(Instant::now());
    }
    Ok(n as u64 + pump(r, w, tx).await?)
}
async fn relay(
    client: impl AsyncRead + AsyncWrite + Unpin,
    remote: TcpStream,
    idle: Duration,
    split: RecordMode,
    options: WriteOptions,
) -> Result<()> {
    if split != RecordMode::Off
        || options.urgent
        || options.early
        || super::manual::selected()?.is_some()
    {
        remote.set_nodelay(true)?
    }
    let (cr, cw) = tokio::io::split(client);
    let (rr, rw) = remote.into_split();
    let start = Instant::now();
    let (tx, mut rx) = tokio::sync::watch::channel(start);
    let copy = async { tokio::try_join!(upload(cr, rw, split, options, &tx), pump(rr, cw, &tx)) };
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
    let e = Engine::load(None).await?.context("missing ani.json")?;
    let d = e.settings.direct.as_ref().context("direct mode disabled")?;
    let split = if !e.plan.has(backend::Operation::SplitRecord) {
        RecordMode::Off
    } else if d.multi_record {
        RecordMode::Multi(usize::from(d.record_size.unwrap_or(32)))
    } else {
        RecordMode::Split
    };
    let options = WriteOptions {
        urgent: e.plan.has(backend::Operation::UrgentSni),
        early: d.split_prefix.unwrap_or(
            d.oob_split_prefix
                || split == RecordMode::Split
                || super::manual::selected()?.is_some(),
        ),
    };
    let resolver = Arc::new(dns::Resolver::direct(&e.dir, d.encrypted_dns.as_ref())?);
    let parent = async {
        if !desktop {
            return std::future::pending::<()>().await;
        }
        #[cfg(unix)]
        if let Ok(fd) = std::os::fd::AsFd::as_fd(&std::io::stdin()).try_clone_to_owned()
            && let Ok(mut pipe) = tokio::net::unix::pipe::Receiver::from_owned_fd(fd)
        {
            let _ = pipe.read_u8().await;
            return;
        }
        #[cfg(unix)]
        loop {
            let mut poll = libc::pollfd {
                fd: 0,
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: poll borrows a single live descriptor entry synchronously.
            if unsafe { libc::poll(&mut poll, 1, 0) } != 0 {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        #[cfg(not(unix))]
        let _ = tokio::io::stdin().read_u8().await;
    };
    tokio::pin!(parent);

    let socks = tokio::select! {biased; _=&mut parent=>return Ok(()),r=bind(d.socks5)=>r?};
    let http = tokio::select! {biased; _=&mut parent=>return Ok(()),r=bind(d.http_connect)=>r?};
    let mut tasks = JoinSet::new();
    #[cfg(unix)]
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    if desktop {
        #[cfg(unix)]
        {
            let mut poll = libc::pollfd {
                fd: 0,
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: inspect the inherited cancellation pipe before publishing.
            if unsafe { libc::poll(&mut poll, 1, 0) } != 0 {
                return Ok(());
            }
        }
        use std::io::Write;
        writeln!(std::io::stdout().lock(), "ready")?;
    }
    let stop = async {
        #[cfg(unix)]
        tokio::select! {_=term.recv()=>{},_=tokio::signal::ctrl_c()=>{}}
        #[cfg(not(unix))]
        let _ = tokio::signal::ctrl_c().await;
    };
    tokio::pin!(stop);
    let result: Result<()> = async {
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
                    .map_err(|e| {
                        Failure::new(Stage::Transport, Kind::Timeout, e.into()).report()
                    })??;
                    relay(client, remote, Duration::from_secs(300), split, options).await
                }
                .await;
                if let Err(e) = result {
                    eprintln!("ANI direct: {e}")
                }
            });
        }
        Ok(())
    }
    .await;
    crate::lab_event("cancel");
    drop((socks, http));
    crate::lab_event("drain");
    if timeout(Duration::from_secs(2), async {
        while tasks.join_next().await.is_some() {}
    })
    .await
    .is_err()
    {
        eprintln!("ANI shutdown deadline reached");
        crate::lab_event("abort");
        tasks.shutdown().await;
    }
    crate::lab_event("joined");
    result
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
        assert!(multi_record(&input[..46], 32).is_none());
        for size in [1, 8, 16, 32, 42, 64, 4096] {
            let wire = multi_record(&input, size).unwrap();
            let mut rest = wire.as_slice();
            for expected in input[5..47].chunks(size) {
                assert_eq!(rest[..3], input[..3]);
                assert_eq!(
                    u16::from_be_bytes([rest[3], rest[4]]) as usize,
                    expected.len()
                );
                assert_eq!(&rest[5..5 + expected.len()], expected);
                rest = &rest[5 + expected.len()..];
            }
            assert_eq!(rest, &input[47..]);
        }
        let wire = multi_record(&input, 32).unwrap();
        assert_eq!(&wire[..5], &[22, 3, 1, 0, 32]);
        assert_eq!(&wire[37..42], &[22, 3, 1, 0, 10]);
        assert_eq!([&wire[5..37], &wire[42..]].concat(), input[5..]);
        let (a, b) = split_record(&input).unwrap();
        assert_eq!(a, [22, 3, 1, 0, 1, 1]);
        assert_eq!(&b[..5], &[22, 3, 1, 0, 41]);
        assert_eq!([&a[5..], &b[5..]].concat(), input[5..]);
        input[0] = 23;
        assert!(split_record(&input).is_none());
    }
    use super::*;
    #[tokio::test]
    async fn early_write_preserves_prefix_and_reports_closed_peer() {
        let mut bytes = Vec::new();
        let input = [22, 3, 1, 0, 80, 1, 0, 0, 76];
        for len in [0, 5, 6, 9] {
            bytes.clear();
            write_prefix(&mut bytes, &input[..len]).await.unwrap();
            assert_eq!(bytes, input[..len]);
        }
        let (mut writer, reader) = tokio::io::duplex(6);
        let send = write_prefix(&mut writer, &input);
        let receive = async move {
            let mut reader = reader;
            let mut header = [0; 6];
            reader.read_exact(&mut header).await.unwrap();
            assert_eq!(header, input[..6]);
        };
        let (result, ()) = tokio::join!(send, receive);
        assert!(result.is_err());
    }
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn direct_mss_limits_outgoing_socket_only() {
        use std::os::fd::AsRawFd;
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        for limit in [Some(96), None] {
            let socket = direct_connect(listener.local_addr().unwrap(), limit)
                .await
                .map_err(Failure::report)
                .unwrap();
            let (mut peer, _) = listener.accept().await.unwrap();
            let mut size = 0i32;
            let mut len = std::mem::size_of_val(&size) as libc::socklen_t;
            // SAFETY: size and its length are writable for the duration of getsockopt.
            let rc = unsafe {
                libc::getsockopt(
                    socket.as_raw_fd(),
                    libc::IPPROTO_TCP,
                    libc::TCP_MAXSEG,
                    std::ptr::from_mut(&mut size).cast(),
                    &mut len,
                )
            };
            assert_eq!(rc, 0);
            assert!(size > 0);
            assert_eq!(size <= 96, limit.is_some());
            let mut socket = socket;
            socket.write_all(&[42; 1024]).await.unwrap();
            let mut data = [0; 1024];
            peer.read_exact(&mut data).await.unwrap();
            assert_eq!(data, [42; 1024]);
        }
    }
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
                RecordMode::Off,
                WriteOptions {
                    urgent: false,
                    early: false,
                },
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

// A private in-memory client exercises the same upload path as CONNECT, without
// binding a listener or updating the live worker's settings and address stats.
pub async fn probe(
    dir: &std::path::Path,
    host: &str,
    mode: &str,
    mss: Option<u16>,
    early: bool,
) -> Result<serde_json::Value> {
    ensure!(
        settings::valid(host) && host.contains('.') && host.parse::<IpAddr>().is_err(),
        "Invalid domain"
    );
    let config = settings::read(dir)?.and_then(|s| s.direct);
    let d = config.as_ref();
    let manual = manual::selected()?;
    let split = match (mode, manual) {
        ("default" | "split" | "multi", None) => match mode {
            "split" => RecordMode::Split,
            "multi" => RecordMode::Multi(d.and_then(|v| v.record_size).unwrap_or(32).into()),
            _ => RecordMode::Off,
        },
        ("urgent", None) if cfg!(target_os = "linux") => RecordMode::Off,
        ("sni-write", Some(backend::Operation::SniWrite))
        | ("sni-record", Some(backend::Operation::SniRecord)) => RecordMode::Off,
        _ => anyhow::bail!("Unsupported Direct method"),
    };
    let options = WriteOptions {
        urgent: mode == "urgent",
        early,
    };
    let start = Instant::now();
    let mut stage = "DNS";
    let code = timeout(Duration::from_secs(10), async {
        let pins = d
            .and_then(|v| v.hosts.get(host))
            .filter(|ips| !ips.is_empty());
        let addresses = if let Some(ips) = pins {
            ips.iter().map(|ip| SocketAddr::new(*ip, 443)).collect()
        } else {
            dns::Resolver::direct(dir, d.and_then(|v| v.encrypted_dns.as_ref()))?
                .lookup(host, 443)
                .await
                .map_err(Failure::report)?
        };
        let mut last = anyhow::anyhow!("No public address");
        for addr in addresses.into_iter().filter(|a| public_address(a.ip())) {
            stage = "TCP";
            let remote = match direct_connect(addr, mss).await {
                Ok(s) => s,
                Err(e) => {
                    last = e.report();
                    continue;
                }
            };
            stage = "TLS";
            let (client, proxy) = tokio::io::duplex(16384);
            let request = async {
                #[cfg(unix)]
                let backend = crate::tls::Backend::Openssl;
                #[cfg(windows)]
                let backend = crate::tls::Backend::Rustls;
                let mut tls = backend.build()?.connect(host, client).await?;
                stage = "HTTP";
                tls.write_all(
                    format!("HEAD / HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n")
                        .as_bytes(),
                )
                .await?;
                tls.flush().await?;
                let mut buf = Vec::new();
                loop {
                    ensure!(buf.len() < 65536, "Response headers too large");
                    ensure!(
                        tls.read_buf(&mut buf).await? > 0,
                        "Incomplete HTTPS response"
                    );
                    let mut headers = [httparse::EMPTY_HEADER; 128];
                    let mut response = httparse::Response::new(&mut headers);
                    if response.parse(&buf)?.is_complete() {
                        return response.code.context("Missing HTTP status");
                    }
                }
            };
            tokio::select! {
                result = request => return result,
                result = relay(proxy,remote,Duration::from_secs(10),split,options) => {
                    result?;
                    anyhow::bail!("Connection closed")
                }
            }
        }
        Err(last)
    })
    .await
    .map_err(|_| anyhow::anyhow!("{stage} timeout (10s)"))??;
    Ok(serde_json::json!({"code":code,"ms":start.elapsed().as_millis()}))
}

#[tokio::test]
async fn probe_rejects_invalid_targets_and_unknown_modes() {
    let dir = std::path::Path::new("unused-probe-config");
    for host in ["localhost", "127.0.0.1", "bad.test:80", "bad.test\r\nX: y"] {
        assert_eq!(
            probe(dir, host, "default", None, false)
                .await
                .unwrap_err()
                .to_string(),
            "Invalid domain"
        );
    }
    assert!(
        probe(dir, "example.com", "invalid", None, false)
            .await
            .unwrap_err()
            .to_string()
            .contains("Unsupported")
    );
}

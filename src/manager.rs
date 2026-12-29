use crate::{Profile, config, dialer};
use anyhow::{Context, Result, bail, ensure};
#[cfg(unix)]
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
#[cfg(unix)]
use tokio::net::{UnixListener, UnixStream};
#[cfg(unix)]
use tokio::signal::unix::{SignalKind, signal};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::Command,
    time::{sleep, timeout},
};

fn options() -> fs::OpenOptions {
    let mut opts = fs::OpenOptions::new();
    opts.write(true);
    #[cfg(unix)]
    opts.mode(0o600);
    opts
}
struct Remove(PathBuf);
impl Drop for Remove {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

mod tun;
fn process(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    #[cfg(windows)]
    c.creation_flags(0x08000000);
    #[cfg(unix)]
    let parent = std::process::id();
    // Only async-signal-safe Linux calls between fork and exec.
    #[cfg(unix)]
    unsafe {
        c.pre_exec(move || {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM, 0, 0, 0) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            if libc::getppid() as u32 != parent {
                return Err(std::io::Error::from_raw_os_error(libc::ESRCH));
            }
            Ok(())
        });
    }
    c.kill_on_drop(true);
    c
}
fn command(p: &Profile, file: &Path) -> Command {
    let mut c = process(&p.xray);
    if let Some(dir) = &p.routing.assets {
        c.env("XRAY_LOCATION_ASSET", dir);
    }
    c.args(["run", "-c"])
        .arg(file)
        .env_remove("xray.browser.dialer")
        .env_remove("XRAY_BROWSER_DIALER")
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    c
}
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows::owns;
#[cfg(unix)]
fn owns(pid: u32, port: u16) -> Result<bool> {
    let address = format!("0100007F:{port:04X}");
    let table = fs::read_to_string("/proc/net/tcp")?;
    let Some((uid, inode)) = table.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        if fields.nth(1)? == address && fields.nth(1)? == "0A" {
            Some((fields.nth(3)?.parse::<u32>().ok()?, fields.nth(1)?))
        } else {
            None
        }
    }) else {
        return Ok(false);
    };
    let target = PathBuf::from(format!("socket:[{inode}]"));
    let scan = || -> std::io::Result<bool> {
        for entry in fs::read_dir(format!("/proc/{pid}/fd"))? {
            match fs::read_link(entry?.path()) {
                Ok(link) if link == target => return Ok(true),
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                _ => (),
            }
        }
        Ok(false)
    };
    match scan() {
        // File capabilities can make the child's FD links unreadable. Only
        // accept same-user listeners for a live child with CAP_NET_ADMIN.
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            let status = fs::read_to_string(format!("/proc/{pid}/status"))?;
            let caps = status
                .lines()
                .find_map(|l| l.strip_prefix("CapEff:"))
                .and_then(|v| u64::from_str_radix(v.trim(), 16).ok())
                .unwrap_or_default();
            Ok(uid == unsafe { libc::geteuid() } && caps & (1 << 12) != 0)
        }
        result => Ok(result?),
    }
}
#[cfg(unix)]
fn native_tun_ready(interface: &str) -> Result<bool> {
    Ok(fs::read_to_string("/proc/net/dev")?.lines().any(|line| {
        line.split_once(':')
            .is_some_and(|(name, _)| name.trim() == interface)
    }))
}
pub async fn serve(dir: &Path, mut p: Profile, check: bool) -> Result<()> {
    p.xray = config::resolve_xray(&p.xray)?;
    if p.routing.assets.is_none() {
        p.routing.assets = crate::geodata::installed(dir).pop();
    }
    p.select_uplink()?;
    let mut generated = p.generated();
    let tunnel = tun::prepare(&mut p, dir, &mut generated, check).await?;
    if p.core_tls() {
        let local = std::net::TcpListener::bind("127.0.0.1:0")?;
        let port = local.local_addr()?.port();
        p.tls_port = Some(port);
        let mut tls = serde_json::json!({"serverName":p.tls_name(),"alpn":["http/1.1"]});
        for (key, value) in [
            ("echConfigList", &p.ech),
            ("pinnedPeerCertSha256", &p.pcs),
            ("fingerprint", &p.fingerprint),
        ] {
            if !value.is_empty() {
                tls[key] = serde_json::json!(value);
            }
        }
        generated["inbounds"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "tag":"dialer-tls","listen":"127.0.0.1","port":port,"protocol":"dokodemo-door",
                "settings":{"address":p.address,"port":p.port,"network":"tcp"}
            }));
        generated["outbounds"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "tag":"remote-tls","protocol":"freedom","settings":{},
                "streamSettings":{"network":"raw","security":"tls","tlsSettings":tls}
            }));
        if generated["routing"].is_null() {
            generated["routing"] = serde_json::json!({"rules":[]});
        }
        generated["routing"]["rules"]
            .as_array_mut()
            .context("missing routing rules")?
            .insert(
                0,
                serde_json::json!({
                    "type":"field","inboundTag":["dialer-tls"],"outboundTag":"remote-tls"
                }),
            );
    }
    let file = dir.join(format!("{}.json", uuid::Uuid::new_v4()));
    let out = config::private(&file)?;
    let guard = Remove(file.clone());
    serde_json::to_writer(out, &generated)?;
    ensure!(
        timeout(
            Duration::from_secs(8),
            command(&p, &file).arg("-test").status()
        )
        .await?
        .context("cannot run Xray, check executable path and permissions")?
        .success(),
        "Xray rejected the configuration. Check routing categories and geoip.dat / geosite.dat if used"
    );

    if check {
        println!("Configuration validated");
        return Ok(());
    }
    let lock = options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("lock"))?;
    lock.try_lock().context("already running")?;
    let socket = dir.join("control");
    if let Ok(meta) = socket.symlink_metadata() {
        #[cfg(windows)]
        ensure!(meta.is_file(), "unexpected control file");
        #[cfg(unix)]
        ensure!(meta.file_type().is_socket(), "unexpected control file");
        fs::remove_file(&socket)?;
    }
    #[cfg(unix)]
    let mut term = signal(SignalKind::terminate())?;
    #[cfg(unix)]
    let shutdown = async {
        tokio::select! { _ = term.recv()=>(), _ = tokio::signal::ctrl_c()=>() }
    };
    #[cfg(windows)]
    let shutdown = tokio::signal::ctrl_c();
    tokio::pin!(shutdown);
    let port = std::net::TcpListener::bind("127.0.0.1:0")?
        .local_addr()?
        .port();
    #[cfg(unix)]
    {
        let _probe = std::net::TcpListener::bind(("127.0.0.1", p.socks))
            .context("SOCKS port already in use")?;
        if p.mode == config::Mode::Tun && p.tun_engine == config::TunEngine::Xray {
            ensure!(
                !native_tun_ready(p.interface())?,
                "TUN interface already exists"
            );
        }
    }
    let mut child = command(&p, &file)
        .env("XRAY_BROWSER_DIALER", format!("127.0.0.1:{port}"))
        .stdout(Stdio::piped())
        .spawn()?;
    let mut access = BufReader::new(child.stdout.take().context("missing Xray stdout")?).lines();
    let mut reading = true;
    let mut requests = std::collections::VecDeque::new();
    #[cfg(windows)]
    let _job = windows::supervise(&child)?;
    let pid = child.id().context("missing child")?;
    timeout(Duration::from_secs(5), async {
        loop {
            ensure!(child.try_wait()?.is_none(), "Xray exited at startup");
            #[cfg(unix)]
            let ready = p.mode != config::Mode::Tun
                || p.tun_engine != config::TunEngine::Xray
                || native_tun_ready(p.interface())?;
            #[cfg(windows)]
            let ready = true;
            if ready
                && owns(pid, port)?
                && owns(pid, p.socks)?
                && match p.tls_port {
                    Some(t) => owns(pid, t)?,
                    None => true,
                }
            {
                break;
            }
            sleep(Duration::from_millis(50)).await;
        }
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("Xray listeners unavailable")??;
    drop(guard);
    let mode = p.mode;
    let status = format!(
        "Running • Xray PID {pid} • {mode:?} • {:?} • VLESS/{}/TLS • SOCKS 127.0.0.1:{}\n",
        p.backend,
        if p.xhttp { "XHTTP" } else { "WS" },
        p.socks
    );
    let (tx, mut rx) = tokio::sync::watch::channel(("starting", 0));
    let started = std::time::Instant::now();
    let connection = serde_json::json!({"mode":mode,"fragment":p.fragment,"mux":p.mux,"performance":p.performance,"allow_dns_leaks":p.allow_dns_leaks,"tun_engine":p.tun_engine,"pid":pid,"address":p.address,"host":p.host,"port":p.port,"socks":p.socks,"backend":p.backend,"xray":p.xray});
    #[cfg(target_os = "linux")]
    let dns_service =
        (mode == config::Mode::Tun && !p.allow_dns_leaks).then(|| tun::dns_service(&p));
    let worker = dialer::run(port, p, tx);
    tokio::pin!(worker);
    tokio::select! {
        r = &mut worker => return r,
        r = timeout(Duration::from_secs(6),rx.wait_for(|state| state.0 == "ready")) => {
            r.context("control handshake timeout")??;
        }
    }
    let mut tunnel = match tunnel {
        Some(t) => Some(t.start().await?),
        None => None,
    };
    #[cfg(target_os = "linux")]
    if let Some(dns_service) = dns_service {
        timeout(Duration::from_secs(5), async {
            loop {
                if Command::new("/usr/bin/systemctl")
                    .args(["is-active", "--quiet", dns_service])
                    .status()
                    .await
                    .is_ok_and(|s| s.success())
                {
                    break;
                }
                sleep(Duration::from_millis(150)).await;
            }
        })
        .await
        .with_context(|| format!("DNS protection failed to start. Check {dns_service}"))?;
    }
    #[cfg(windows)]
    let _dns_guard = if mode == config::Mode::Tun {
        Some(
            windows::dns::protect()
                .await
                .context("Windows DNS protection failed")?,
        )
    } else {
        None
    };
    #[cfg(windows)]
    let mut listener = windows::Listener::bind(&socket)?;
    #[cfg(unix)]
    let listener = UnixListener::bind(&socket)?;
    let _socket = Remove(socket);
    eprintln!(r#"{{"event":"ready"}}"#);
    let mut stopping = None;
    let mut failure = None;
    loop {
        tokio::select! {
            _ = &mut shutdown => break,
            _ = tun::wait(&mut tunnel) => bail!("TUN helper exited"),
            _ = child.wait() => {failure=Some(anyhow::anyhow!("Xray exited"));break},
            result = &mut worker => {failure=result.err();break},
            line = access.next_line(), if reading => match line {
                Ok(Some(line)) if line.contains(" accepted ") || line.contains(" rejected ") => {
                    // Keep the JSON reply within the control socket's 128 KiB limit.
                    if line.len() <= 480 && !line.chars().any(char::is_control) {
                        requests.truncate(119);
                        requests.push_front(line);
                    }
                }
                Ok(Some(_)) => (),
                Err(e) if e.kind() == std::io::ErrorKind::InvalidData => (),
                _ => reading = false,
            },
            client = listener.accept() => {
                let (mut s,_) = client?;
                match timeout(Duration::from_millis(500), s.read_u8()).await {
                    Ok(Ok(b'q')) => { stopping = Some(s); break }
                    Ok(Ok(op @ (b'm' | b'r'))) => {
                        use std::sync::atomic::Ordering::Relaxed;
                        let (state, active) = *rx.borrow();
                        let mut reply = serde_json::json!({"connection":connection, "state":state, "active":active,
                            "limit":dialer::MAX_SESSIONS,"uptime":started.elapsed().as_millis(),
                            "up":dialer::UP.load(Relaxed),"down":dialer::DOWN.load(Relaxed)});
                        if op == b'r' {
                            reply["requests"] = serde_json::json!(requests);
                        }
                        let _ = timeout(Duration::from_millis(500), s.write_all(reply.to_string().as_bytes())).await;
                    }
                    Ok(Ok(b's')) => {
                        let (state, active) = *rx.borrow();
                        let reply = format!("{status}Control {state}\nSessions {active}/{}\n", dialer::MAX_SESSIONS);
                        let _ = s.write_all(reply.as_bytes()).await;
                    }
                    _ => ()
                }
            }
        }
    }
    drop(listener);
    if let Some(t) = tunnel {
        t.stop().await?;
    }
    if let Some(err) = failure {
        return Err(err);
    }
    // The unreaped child still owns this PID.
    #[cfg(unix)]
    unsafe {
        libc::kill(pid as libc::pid_t, libc::SIGTERM);
    }
    #[cfg(windows)]
    child.start_kill()?;
    if timeout(Duration::from_secs(2), child.wait()).await.is_err() {
        child.kill().await?;
    }
    eprintln!(r#"{{"event":"stopped"}}"#);
    if let Some(mut s) = stopping {
        s.write_all(b"Stopped\n").await?;
    }
    Ok(())
}
pub async fn query(dir: &Path, stop: bool) -> Result<Option<String>> {
    request(dir, if stop { b'q' } else { b's' }).await
}
pub async fn request(dir: &Path, op: u8) -> Result<Option<String>> {
    #[cfg(unix)]
    let connection = UnixStream::connect(dir.join("control")).await;
    #[cfg(windows)]
    let connection = windows::connect(dir);
    let mut s = match connection {
        Ok(s) => s,
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
            ) =>
        {
            return Ok(None);
        }
        Err(e) => return Err(e.into()),
    };
    s.write_u8(op).await?;
    let mut buf = String::new();
    timeout(
        Duration::from_secs(4),
        s.take(131072).read_to_string(&mut buf),
    )
    .await??;
    ensure!(!buf.is_empty(), "lost supervisor");
    Ok(Some(buf))
}
pub async fn start(dir: &Path, config: Option<&Path>) -> Result<()> {
    ensure!(query(dir, false).await?.is_none(), "already running");
    let log = options()
        .create(true)
        .append(true)
        .open(dir.join("events.log"))?;
    let mut command = Command::new(std::env::current_exe()?);
    command.arg("serve");
    if let Some(path) = config {
        command.arg("--config").arg(path);
    }
    #[cfg(unix)]
    command.process_group(0);
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log)
        .spawn()?;
    for _ in 0..220 {
        sleep(Duration::from_millis(100)).await;
        ensure!(
            child.try_wait()?.is_none(),
            "startup failed, see native-dialer logs"
        );
        if let Some(status) = query(dir, false).await? {
            print!("{status}");
            return Ok(());
        }
    }
    child.kill().await?;
    bail!("startup timed out")
}

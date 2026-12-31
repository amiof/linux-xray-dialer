use crate::{Profile, config, dialer};
use anyhow::{Context, Result, bail, ensure};
#[cfg(unix)]
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt};
#[cfg(windows)]
use std::os::windows::fs::MetadataExt;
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
    opts.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    opts
}
struct Remove(PathBuf, String);
fn identity(path: &Path) -> std::io::Result<String> {
    let m = path.symlink_metadata()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(format!("{}-{}", m.dev(), m.ino()))
    }
    #[cfg(windows)]
    {
        Ok(format!("{:?}", m.creation_time()))
    }
}
impl Remove {
    async fn release(&mut self) {
        loop {
            let error = match identity(&self.0) {
                Ok(id) if id != self.1 => break,
                Ok(_) => fs::remove_file(&self.0).err(),
                Err(e) => Some(e),
            };
            if error.is_none_or(|e| e.kind() == std::io::ErrorKind::NotFound) {
                break;
            }
            eprintln!("CleanupPending: owned path");
            sleep(Duration::from_secs(1)).await;
        }
        self.1.clear();
    }

    fn owned(path: PathBuf) -> Result<Self> {
        let id = identity(&path)?;
        Ok(Self(path, id))
    }
}
impl Drop for Remove {
    fn drop(&mut self) {
        if identity(&self.0).is_ok_and(|id| id == self.1) && fs::remove_file(&self.0).is_err() {
            eprintln!("CleanupPending: owned file removal failed")
        }
    }
}

#[cfg(unix)]
fn record(mut lock: &fs::File, generation: uuid::Uuid, phase: &str, resource: &str) -> Result<()> {
    use std::io::{Seek, Write};
    lock.rewind()?;
    write!(lock, "{generation} {phase} {resource}")?;
    lock.set_len(lock.stream_position()?)?;
    Ok(())
}
#[cfg(unix)]
fn generation(dir: &Path) -> Result<Option<String>> {
    let path = dir.join("lock");
    if !path.try_exists()? {
        return Ok(None);
    }
    let lock = options().open(&path)?;
    if lock.try_lock().is_ok() {
        return Ok(None);
    }
    let text = fs::read_to_string(path)?;
    Ok(Some(
        text.split_whitespace()
            .next()
            .and_then(|s| uuid::Uuid::parse_str(s).ok())
            .map_or("unknown".into(), |v| v.to_string()),
    ))
}
#[cfg(unix)]
async fn reconcile(dir: &Path, id: &str) -> Result<()> {
    timeout(Duration::from_secs(4), async {
        while let Some(current) = generation(dir)? {
            ensure!(id == current, "Superseded");
            sleep(Duration::from_millis(25)).await;
        }
        Ok(())
    })
    .await
    .with_context(|| format!("CleanupPending {id}: agent resources"))?
}

#[cfg(unix)]
pub mod handoff;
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
pub async fn serve(
    dir: &Path,
    mut p: Profile,
    check: bool,
    #[cfg(unix)] launch: Option<&handoff::Launch>,
    #[cfg(unix)] private: bool,
) -> Result<()> {
    #[cfg(unix)]
    let agent = if !check && private {
        Some(handoff::Agent::receive().await?)
    } else {
        None
    };
    macro_rules! startup {
        ($future:expr) => {{
            #[cfg(unix)]
            let value = tokio::select! {
                biased;
                _ = async {
                    if let Some(launcher)=launch {launcher.cancelled().await}
                    else {handoff::cancelled(&agent).await}
                } => bail!("startup cancelled"),
                r = $future => r,
            };
            #[cfg(windows)]
            let value = $future.await;
            value
        }};
    }

    crate::ani::manual::validate(&p)?;
    p.xray = config::resolve_xray(&p.xray)?;
    if p.routing.assets.is_none() {
        p.routing.assets = crate::geodata::installed(dir).pop();
    }
    p.select_uplink()?;
    let app_dns = startup!(crate::ani::app_dns::configure(dir, &mut p, check))?;
    let mut generated = p.generated();
    if let Some(d) = app_dns {
        crate::ani::app_dns::apply(&mut generated, &d);
    }
    let mut probe = Probe(None);
    let prepared: Result<_> =
        async { startup!(tun::prepare(&mut p, dir, &mut generated, check, &mut probe)) }.await;
    probe.finish().await;
    let tunnel = prepared?;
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
    let mut guard = Some(Remove::owned(file.clone())?);
    serde_json::to_writer(out, &generated)?;
    let mut validator = command(&p, &file)
        .arg("-test")
        .spawn()
        .context("cannot run Xray, check executable path and permissions")?;
    let checked: Result<_> = async {
        Ok(startup!(timeout(
            Duration::from_secs(8),
            validator.wait()
        ))??)
    }
    .await;
    if checked.is_err() {
        reap(&mut validator, Duration::ZERO).await;
    }
    ensure!(
        checked?.success(),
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
        #[cfg(unix)]
        {
            let previous = fs::read_to_string(dir.join("lock"))?;
            ensure!(
                previous.split_whitespace().nth(2) == Some(identity(&socket)?.as_str()),
                "unowned control socket"
            );
        }
        fs::remove_file(&socket)?;
    }
    #[cfg(unix)]
    let instance = agent
        .as_ref()
        .map_or_else(uuid::Uuid::new_v4, handoff::Agent::generation);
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
    let mut stopping = None;
    let mut running_tunnel = None;
    let mut sessions = dialer::Sessions::default();
    #[cfg(windows)]
    let mut job = None;
    #[cfg(windows)]
    let mut dns_guard = None;
    let mut control_guard = None;
    let outcome: Result<()> = async {
        #[cfg(unix)]
        record(&lock, instance, "Starting", "-")?;
        #[cfg(windows)]
        { job = Some(windows::supervise(&child)?); }
        let mut access = BufReader::new(child.stdout.take().context("missing Xray stdout")?).lines();
        let mut reading = true;
        let mut requests = std::collections::VecDeque::new();
        let pid = child.id().context("missing child")?;
        startup!(timeout(Duration::from_secs(5), async {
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
        }))
        .context("Xray listeners unavailable")??;
        if let Some(mut file)=guard.take(){file.release().await;}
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
        let worker = dialer::run_owned(port, p, tx,&mut sessions);
        tokio::pin!(worker);
        startup!(async {
            tokio::select! {
                r = &mut worker => return r,
                r = timeout(Duration::from_secs(6),rx.wait_for(|state| state.0 == "ready")) => {
                    r.context("control handshake timeout")??;
                }
            }
            Ok::<_, anyhow::Error>(())
        })?;
        if let Some(t) = tunnel {
            startup!(t.start(&mut running_tunnel))?;
        }
        #[cfg(target_os = "linux")]
        if let Some(dns_service) = dns_service {
            startup!(timeout(Duration::from_secs(5), async {
                loop {
                    if probe.output(Command::new("/usr/bin/systemctl")
                        .args(["is-active", "--quiet", dns_service]))
                        .await
                        .is_ok_and(|s| s.status.success())
                    {
                        break;
                    }
                    sleep(Duration::from_millis(150)).await;
                }
            }))
            .with_context(|| format!("DNS protection failed to start. Check {dns_service}"))?;
        }
        #[cfg(windows)]
        { dns_guard = if mode == config::Mode::Tun {
            Some(
                windows::dns::protect()
                    .await
                    .context("Windows DNS protection failed")?,
            )
        } else {
            None
        }; }
        #[cfg(windows)]
        let mut listener = windows::Listener::bind(&socket)?;
        #[cfg(unix)]
        let listener = UnixListener::bind(&socket)?;
        let _socket = control_guard.insert(Remove::owned(socket)?);
        #[cfg(unix)]
        record(&lock, instance, "Running", &_socket.1)?;
        #[cfg(unix)]
        if let Some(agent) = agent {
            agent
                .commit(&format!(
                    "{status}Control ready\nSessions 0/{}\n",
                    dialer::MAX_SESSIONS
                ))
                .await?;
        }
        eprintln!(r#"{{"event":"ready"}}"#);

        let mut failure = None;
        loop {
            tokio::select! {
                _ = &mut shutdown => break,
                _ = tun::wait(&mut running_tunnel) => bail!("TUN helper exited"),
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
        failure.map_or(Ok(()), Err)
    }.await;
    #[cfg(unix)]
    if record(
        &lock,
        instance,
        "CleanupPending",
        control_guard.as_ref().map_or("-", |g| g.1.as_str()),
    )
    .is_err()
    {
        eprintln!("CleanupPending: generation update failed")
    }
    probe.finish().await;
    let cleanup = if let Some(t) = running_tunnel {
        t.stop().await
    } else {
        Ok(())
    };
    sessions.shutdown().await;
    reap(&mut child, Duration::from_secs(2)).await;
    #[cfg(windows)]
    drop((dns_guard, job));
    for mut owned in [guard, control_guard].into_iter().flatten() {
        owned.release().await;
    }
    #[cfg(unix)]
    let disposition = record(&lock, instance, "Released", "-");
    #[cfg(unix)]
    if disposition.is_err() {
        eprintln!("CleanupPending: disposition update failed")
    }
    drop(lock);
    if cleanup.is_err() {
        eprintln!("TUN cleanup failed")
    }
    outcome?;
    cleanup?;
    #[cfg(unix)]
    disposition?;
    eprintln!(r#"{{"event":"stopped"}}"#);
    if let Some(mut s) = stopping {
        s.write_all(b"Stopped\n").await?;
    }
    Ok(())
}
pub async fn query(dir: &Path, stop: bool) -> Result<Option<String>> {
    let reply = request(dir, if stop { b'q' } else { b's' }).await?;
    #[cfg(unix)]
    if reply.is_none() {
        let lock = dir.join("lock");
        if lock.try_exists()? {
            let text = fs::read_to_string(lock)?;
            if let Some(phase) = text.split_whitespace().nth(1) {
                ensure!(
                    phase == "Released",
                    "CleanupPending: unconfirmed agent exit"
                );
            }
        }
        let launch = dir.join("launch.lock");
        if !stop && launch.try_exists()? {
            options()
                .open(launch)?
                .try_lock()
                .context("Busy: launch or cleanup pending")?;
        }
    }
    Ok(reply)
}
pub async fn request(dir: &Path, op: u8) -> Result<Option<String>> {
    #[cfg(unix)]
    let observed = generation(dir)?;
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
            #[cfg(unix)]
            if let Some(id) = observed {
                if op == b'q' {
                    reconcile(dir, &id).await?;
                } else {
                    bail!("Busy or CleanupPending {id}: agent resources")
                }
            }
            return Ok(None);
        }
        Err(e) => return Err(e.into()),
    };
    #[cfg(unix)]
    if op == b'q' {
        ensure!(
            observed.is_some() && generation(dir)? == observed,
            "Superseded"
        )
    }
    #[cfg(unix)]
    if let Some(id) = &observed {
        let saved = fs::read_to_string(dir.join("lock"))?;
        if saved.split_whitespace().nth(1) == Some("CleanupPending") {
            if op == b'q' {
                reconcile(dir, id).await?;
                return Ok(None);
            }
            bail!("CleanupPending {id}: agent resources")
        }
    }
    let reply: Result<_> = async {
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
    .await;
    #[cfg(unix)]
    if op == b'q'
        && reply.is_err()
        && let Some(id) = observed
    {
        ensure!(
            generation(dir)?.is_none(),
            "CleanupPending {id}: lost stop response"
        );
        bail!("stop response lost after owner release")
    }
    reply
}
pub async fn start(
    dir: &Path,
    config: Option<&Path>,
    #[cfg(unix)] launch: &handoff::Launch,
) -> Result<()> {
    ensure!(request(dir, b's').await?.is_none(), "already running");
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
    command.stdout(Stdio::null()).stderr(log);
    #[cfg(unix)]
    return launch.spawn(command).await;
    #[cfg(windows)]
    {
        let mut child = command.stdin(Stdio::null()).spawn()?;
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
}

// The slot outlives each interruptible wait, including TUN preflight and
// DNS status probes. Dropping the wait closes both readers, never the child.
struct Probe(Option<tokio::process::Child>);
impl Probe {
    async fn output(&mut self, cmd: &mut Command) -> std::io::Result<std::process::Output> {
        self.finish().await;
        let child = self.0.insert(
            cmd.stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .kill_on_drop(true)
                .spawn()?,
        );
        let mut out = child.stdout.take().unwrap();
        let mut err = child.stderr.take().unwrap();
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let (status, _, _) = tokio::try_join!(
            child.wait(),
            out.read_to_end(&mut stdout),
            err.read_to_end(&mut stderr)
        )?;
        self.0 = None;
        Ok(std::process::Output {
            status,
            stdout,
            stderr,
        })
    }
    async fn finish(&mut self) {
        if let Some(mut child) = self.0.take() {
            reap(&mut child, Duration::ZERO).await
        }
    }
}
async fn reap(child: &mut tokio::process::Child, grace: Duration) {
    if child.id().is_none() {
        return;
    }
    #[cfg(unix)]
    if let Some(pid) = child.id() {
        // SAFETY: only the owner signals the still-unreaped child.
        unsafe {
            libc::kill(pid as libc::pid_t, libc::SIGTERM);
        }
        if matches!(timeout(grace, child.wait()).await, Ok(Ok(_))) {
            return;
        }
    }
    #[cfg(windows)]
    let _ = grace;
    loop {
        let _ = child.start_kill();
        if child.wait().await.is_ok() {
            return;
        }
        eprintln!("CleanupPending: child reap");
        sleep(Duration::from_millis(100)).await;
    }
}

#[cfg(all(unix, test))]
mod lifecycle_tests {
    use super::*;
    fn fixture() -> PathBuf {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&dir).unwrap();
        dir
    }
    #[tokio::test]
    async fn pending_rejects_stale_release_and_lost_reply() {
        let dir = fixture();
        let lock = options().create_new(true).open(dir.join("lock")).unwrap();
        lock.try_lock().unwrap();
        let id = uuid::Uuid::new_v4();
        record(&lock, id, "CleanupPending", "child").unwrap();
        assert!(query(&dir, false).await.is_err());
        assert!(reconcile(&dir, "stale").await.is_err());
        record(&lock, id, "Running", "socket").unwrap();
        let listener = UnixListener::bind(dir.join("control")).unwrap();
        let (result, ()) = tokio::join!(query(&dir, true), async {
            let (mut s, _) = listener.accept().await.unwrap();
            assert_eq!(s.read_u8().await.unwrap(), b'q');
        });
        assert!(result.unwrap_err().to_string().contains("CleanupPending"));
        drop(listener);
        drop(lock);
        assert!(query(&dir, false).await.is_err());
        let fresh = options().open(dir.join("lock")).unwrap();
        fresh.try_lock().unwrap();
        record(&fresh, uuid::Uuid::new_v4(), "Released", "-").unwrap();
        drop(fresh);
        assert!(query(&dir, false).await.unwrap().is_none());
        fs::remove_dir_all(dir).unwrap();
    }
    #[tokio::test]
    async fn concurrent_restart_and_private_cancel() {
        let dir = fixture();
        let launch = handoff::Launch::reserve(&dir).unwrap();
        assert!(handoff::Launch::reserve(&dir).is_err());
        let (res, ()) = tokio::join!(handoff::cancel(&dir), async {
            launch.cancelled().await;
            drop(launch);
        });
        drop(res.unwrap());
        drop(handoff::Launch::reserve(&dir).unwrap());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn guard_preserves_replacement() {
        let dir = fixture();
        let path = dir.join("owned");
        fs::write(&path, "old").unwrap();
        let guard = Remove::owned(path.clone()).unwrap();
        fs::rename(&path, dir.join("old")).unwrap();
        fs::write(&path, "other").unwrap();
        drop(guard);
        assert_eq!(fs::read(&path).unwrap(), b"other");
        fs::remove_dir_all(dir).unwrap();
    }
}

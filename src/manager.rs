use crate::{Profile, config, dialer};
use anyhow::{Context, Result, bail, ensure};
use std::{
    fs,
    os::unix::fs::{FileTypeExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{UnixListener, UnixStream},
    process::Command,
    signal::unix::{SignalKind, signal},
    time::{sleep, timeout},
};

struct Remove(PathBuf);
impl Drop for Remove {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn command(p: &Profile, file: &Path) -> Command {
    let mut c = Command::new(&p.xray);
    let parent = std::process::id();
    // Only async-signal-safe Linux calls between fork and exec.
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
fn owns(pid: u32, port: u16) -> Result<bool> {
    let address = format!("0100007F:{port:04X}");
    let table = fs::read_to_string("/proc/net/tcp")?;
    let Some(inode) = table.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        if fields.nth(1)? == address && fields.nth(1)? == "0A" {
            fields.nth(5)
        } else {
            None
        }
    }) else {
        return Ok(false);
    };
    let target = PathBuf::from(format!("socket:[{inode}]"));
    Ok(fs::read_dir(format!("/proc/{pid}/fd"))?
        .flatten()
        .any(|e| fs::read_link(e.path()).ok().as_ref() == Some(&target)))
}
pub async fn serve(dir: &Path, mut p: Profile, check: bool) -> Result<()> {
    p.xray = config::resolve_xray(&p.xray)?;
    let file = dir.join(format!("{}.json", uuid::Uuid::new_v4()));
    let out = config::private(&file)?;
    let guard = Remove(file.clone());
    serde_json::to_writer(out, &p.generated())?;
    ensure!(
        timeout(
            Duration::from_secs(8),
            command(&p, &file).arg("-test").status()
        )
        .await?
        .context("cannot run Xray, check executable path and permissions")?
        .success(),
        "Xray rejected generated configuration"
    );
    if check {
        println!("Configuration validated");
        return Ok(());
    }
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .mode(0o600)
        .write(true)
        .open(dir.join("lock"))?;
    lock.try_lock().context("already running")?;
    let socket = dir.join("control");
    if let Ok(meta) = socket.symlink_metadata() {
        ensure!(meta.file_type().is_socket(), "unexpected control file");
        fs::remove_file(&socket)?;
    }
    let mut term = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let port = std::net::TcpListener::bind("127.0.0.1:0")?
        .local_addr()?
        .port();
    let mut child = command(&p, &file)
        .env("XRAY_BROWSER_DIALER", format!("127.0.0.1:{port}"))
        .spawn()?;
    let pid = child.id().context("missing child")?;
    timeout(Duration::from_secs(5), async {
        loop {
            ensure!(child.try_wait()?.is_none(), "Xray exited at startup");
            if owns(pid, port)? && owns(pid, p.socks)? {
                break;
            }
            sleep(Duration::from_millis(50)).await;
        }
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("Xray listeners unavailable")??;
    drop(guard);
    let status = format!(
        "Running • Xray PID {pid} • {:?} • VLESS/WS/TLS • SOCKS 127.0.0.1:{}\n",
        p.backend, p.socks
    );
    let (tx, mut rx) = tokio::sync::watch::channel(("starting", 0));
    let worker = dialer::run(port, p, tx);
    tokio::pin!(worker);
    tokio::select! {
        r = &mut worker => return r,
        r = timeout(Duration::from_secs(6),rx.wait_for(|state| state.0 == "ready")) => {
            r.context("control handshake timeout")??;
        }
    }
    let listener = UnixListener::bind(&socket)?;
    let _socket = Remove(socket);
    eprintln!(r#"{{"event":"ready"}}"#);
    let mut stopping = None;
    loop {
        tokio::select! {
            _ = term.recv() => break,
            _ = interrupt.recv() => break,
            _ = child.wait() => bail!("Xray exited"),
            result = &mut worker => return result,
            client = listener.accept() => {
                let (mut s,_) = client?;
                match timeout(Duration::from_millis(500), s.read_u8()).await {
                    Ok(Ok(b'q')) => { stopping = Some(s); break }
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
    // The unreaped child still owns this PID.
    unsafe {
        libc::kill(pid as libc::pid_t, libc::SIGTERM);
    }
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
    let mut s = match UnixStream::connect(dir.join("control")).await {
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
    s.write_u8(if stop { b'q' } else { b's' }).await?;
    let mut buf = String::new();
    timeout(Duration::from_secs(4), s.take(512).read_to_string(&mut buf)).await??;
    ensure!(!buf.is_empty(), "lost supervisor");
    Ok(Some(buf))
}
pub async fn start(dir: &Path, config: Option<&Path>) -> Result<()> {
    ensure!(query(dir, false).await?.is_none(), "already running");
    let log = fs::OpenOptions::new()
        .mode(0o600)
        .create(true)
        .append(true)
        .open(dir.join("events.log"))?;
    let mut command = Command::new(std::env::current_exe()?);
    command.arg("serve");
    if let Some(path) = config {
        command.arg("--config").arg(path);
    }
    let mut child = command
        .process_group(0)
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

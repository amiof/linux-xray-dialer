#[path = "../../src/ani/settings.rs"]
pub(super) mod settings;
mod slot;
use super::{Reply, err, write_json};
use serde_json::{Value, json};
use std::{
    io::Read,
    path::Path,
    process::{Child, Command, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};

fn stop(child: &mut Child) -> Result<(), String> {
    drop(child.stdin.take());
    let deadline = Instant::now() + Duration::from_secs(3);
    while child.try_wait().map_err(err)?.is_none() {
        if Instant::now() >= deadline {
            child.kill().map_err(err)?;
            child.wait().map_err(err)?;
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    Ok(())
}

pub use slot::Controller;
use slot::Phase::*;

fn readiness(
    mut pipe: impl Read,
    cancelled: impl Fn() -> bool,
    end: Instant,
) -> Result<(), String> {
    let mut buf = [0; 7];
    let mut n = 0;
    loop {
        if cancelled() {
            return Err("Cancelled".into());
        }
        if Instant::now() >= end {
            return Err("Direct readiness timeout".into());
        }
        match pipe.read(&mut buf[n..]) {
            Ok(0) => return Err("Direct exited before readiness".into()),
            Ok(k) => {
                n += k;
                if &buf[..n] == b"ready\n" {
                    return Ok(());
                }
                if !b"ready\n".starts_with(&buf[..n]) {
                    return Err("Invalid Direct readiness".into());
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::TimedOut
                        | std::io::ErrorKind::Interrupted
                        | std::io::ErrorKind::WouldBlock
                ) =>
            {
                continue;
            }
            Err(e) => return Err(err(e)),
        }
    }
}
type DirectLogs = Arc<std::sync::Mutex<std::collections::VecDeque<String>>>;

fn log_line(logs: &DirectLogs, line: String) {
    let mut lines = logs.lock().unwrap();
    if lines.len() >= 120 {
        lines.pop_back();
    }
    lines.push_front(line);
}

fn capture(logs: DirectLogs, input: impl Read) {
    let mut line = Vec::new();
    for byte in std::io::BufReader::new(input).bytes() {
        match byte {
            Ok(b'\n') => {
                log_line(&logs, String::from_utf8_lossy(&line).into_owned());
                line.clear();
            }
            Ok(b) if line.len() < 1024 => line.push(b),
            Ok(_) => (),
            Err(_) => break,
        }
    }
    if !line.is_empty() {
        log_line(&logs, String::from_utf8_lossy(&line).into_owned());
    }
}

impl Controller {
    pub fn snapshot(&self) -> Value {
        let logs = self
            .logs
            .lock()
            .unwrap()
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        let s = self.state.lock().unwrap();
        json!({"phase":format!("{:?}",s.phase),"logs":logs})
    }

    fn finish(&self, g: u64, error: Option<String>) {
        let mut s = self.state.lock().unwrap();
        if s.generation == g {
            s.failure = error;
            s.phase = Idle;
            s.active = None;
            self.changed.notify_all()
        }
    }
    fn own(&self, g: u64, mut cmd: Command) -> Result<(), String> {
        let cancelled = || self.state.lock().unwrap().phase != Starting;
        #[cfg(unix)]
        let pipe = {
            use std::os::{fd::OwnedFd, unix::net::UnixStream};
            let (pipe, out) = UnixStream::pair().map_err(err)?;
            pipe.set_read_timeout(Some(Duration::from_millis(25)))
                .map_err(err)?;
            cmd.stdout(Stdio::from(OwnedFd::from(out)));
            pipe
        };
        #[cfg(not(unix))]
        cmd.stdout(Stdio::piped());
        if cancelled() {
            return Err("Cancelled".into());
        }
        let child = cmd
            .args(["direct", "--desktop"])
            .stderr(Stdio::piped())
            .stdin(Stdio::piped())
            .spawn()
            .map_err(err)?;
        drop(cmd);
        #[cfg(not(unix))]
        let (child, pipe) = {
            let mut child = child;
            let pipe = child.stdout.take().unwrap();
            (child, pipe)
        };
        self.manage(g, child, pipe)
    }
    fn manage(&self, g: u64, mut child: Child, pipe: impl Read) -> Result<(), String> {
        let cancelled = || self.state.lock().unwrap().phase != Starting;
        let mut reader = None;
        let outcome = (|| {
            if let Some(input) = child.stderr.take() {
                let logs = self.logs.clone();
                reader = Some(
                    std::thread::Builder::new()
                        .spawn(move || capture(logs, input))
                        .map_err(err)?,
                );
            }
            readiness(pipe, cancelled, Instant::now() + Duration::from_secs(22))?;
            if child.try_wait().map_err(err)?.is_some() || !self.transition(g, Starting, Running) {
                return Err("Direct startup interrupted".into());
            }
            log_line(&self.logs, format!("Direct #{g} ready"));
            loop {
                let s = self.state.lock().unwrap();
                if s.phase != Running {
                    break;
                }
                drop(
                    self.changed
                        .wait_timeout(s, Duration::from_millis(25))
                        .unwrap(),
                );
                if child.try_wait().map_err(err)?.is_some() {
                    return Err("Direct worker exited".into());
                }
            }
            Ok(())
        })();
        self.cancel();
        self.state.lock().unwrap().failure = outcome.clone().err();
        while let Err(e) = stop(&mut child) {
            self.state.lock().unwrap().cleanup = Some(e);
            std::thread::sleep(Duration::from_millis(100));
        }
        if let Some(reader) = reader {
            if reader.join().is_err() {
                log_line(&self.logs, "Direct log reader failed".into());
            }
        }
        log_line(
            &self.logs,
            format!(
                "Direct #{g} stopped{}",
                if outcome.is_err() { " (error)" } else { "" }
            ),
        );
        outcome
    }
}
pub fn apply_method(cmd: &mut Command, method: Option<&str>) -> Result<(), String> {
    match method {
        None => {
            cmd.env_remove("ANI_METHOD");
        }
        Some(name @ ("sni-record" | "sni-write")) if cfg!(target_os = "linux") => {
            cmd.env("ANI_METHOD", name);
        }
        Some(name)
            if cfg!(target_os = "linux")
                && name
                    .strip_prefix("multi-record:")
                    .and_then(|s| s.parse::<u16>().ok())
                    .is_some_and(|n| (1..=4096).contains(&n)) =>
        {
            cmd.env("ANI_METHOD", name);
        }
        _ => return Err("Unsupported ANI method".into()),
    }
    Ok(())
}

pub fn control(
    dir: &Path,
    c: &Arc<Controller>,
    action: &str,
    data: Value,
    id: Option<u64>,
    method: Option<&str>,
) -> Reply {
    let mut worker = None;
    if action == "aniStart" {
        let exe = std::env::current_exe()
            .map_err(err)?
            .with_file_name(format!("native-dialer{}", std::env::consts::EXE_SUFFIX));
        let mut cmd = Command::new(exe);
        apply_method(&mut cmd, method)?;
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        worker = Some(cmd);
    }
    if action == "aniStop" {
        let g = c.cancel_request(id)?;
        c.wait(g, true)?;
        return Ok(json!({"running":false}));
    }
    let reservation = if action == "aniStart" {
        Some(c.reserve(id)?)
    } else {
        None
    };
    if let Some((g, false)) = reservation {
        c.wait(g, false)?;
    }
    let config_result = (|| -> Reply {
        let _guard = c.config.lock().map_err(err)?;
        let mut config = match settings::read(dir).map_err(err)? {
            Some(s) => json!(s),
            None => json!({"version":1,"recovery":false}),
        };
        match action {
            "aniRecoveryPrefix" => {
                config["recovery_split_prefix"] =
                    json!(data.as_bool().ok_or("Expected prefix switch")?)
            }
            "aniRecoveryUrgent" => {
                config["recovery_urgent"] = json!(data.as_bool().ok_or("Expected urgent switch")?)
            }
            "aniRecovery" => {
                config["recovery"] = json!(data.as_bool().ok_or("Expected recovery switch")?)
            }
            "aniSave" => {
                if !data.is_object() {
                    return Err("Expected Direct Access settings".into());
                }
                config["direct"] = data;
            }
            "aniStart" => {
                let d = &config["direct"];
                if !d.is_object() {
                    return Err("Save Direct settings in ANI first".into());
                }
                if method.is_some() && (d["split_hello"] == true || d["urgent_sni"] == true) {
                    return Err("Manual ANI method conflicts with split or OOB".into());
                }
                if reservation.unwrap().1 {
                    let mut s = c.state.lock().unwrap();
                    s.active = Some(s.saved);
                }
            }
            "ani" => {}
            _ => return Err("Unknown ANI action".into()),
        }
        if reservation.is_none() && action != "ani" {
            settings::parse(&serde_json::to_vec_pretty(&config).map_err(err)?).map_err(err)?;
            write_json(&dir.join("ani.json"), &config)?;
            let mut s = c.state.lock().unwrap();
            s.saved += 1;
        }

        Ok(config)
    })();
    if let Some((g, new)) = reservation {
        if new {
            if let Err(e) = &config_result {
                c.finish(g, Some(e.clone()));
                return config_result;
            }
            let owner = c.clone();
            if let Err(e) = std::thread::Builder::new().spawn(move || {
                let outcome = owner.own(g, worker.expect("reserved Direct start"));
                owner.finish(g, outcome.err());
            }) {
                c.finish(g, Some(err(e)))
            }
        }
        c.wait(g, false)?;
    }
    let config = config_result?;
    let s = c.state.lock().unwrap();
    Ok(
        json!({"config":config,"running":s.phase==Running,"lifecycle":format!("{:?}",s.phase),"owner":s.boot.to_string(),"generation":s.generation,"activeRevision":s.active,"savedRevision":s.saved,"failure":s.failure,"cleanup":s.cleanup}),
    )
}

#[test]
fn readiness_frames() {
    for bytes in [b"".as_slice(), b"rea", b"garbage", b"ready!xxxxxxxx"] {
        assert!(readiness(bytes, || false, Instant::now() + Duration::from_secs(1)).is_err())
    }
    for cancel in [true, false] {
        assert_eq!(
            readiness(
                b"ready\n".as_slice(),
                || cancel,
                Instant::now() + Duration::from_secs(1)
            )
            .is_ok(),
            !cancel
        )
    }
}
#[cfg(all(test, unix))]
#[test]
fn silent_writer() {
    let (r, _w) = std::os::unix::net::UnixStream::pair().unwrap();
    r.set_read_timeout(Some(Duration::from_millis(10))).unwrap();
    assert!(
        readiness(r, || false, Instant::now() + Duration::from_millis(30))
            .unwrap_err()
            .contains("timeout")
    );
}
#[test]
fn recovery_preserves_direct_and_refuses_bad_input() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("ani.json");
    let sample: Value =
        serde_json::from_str(include_str!("../../docs/adaptive-network/ani.example.json")).unwrap();
    write_json(&file, &sample).unwrap();
    for enabled in [true, false] {
        control(
            dir.path(),
            &Default::default(),
            "aniRecovery",
            json!(enabled),
            None,
            None,
        )
        .unwrap();
        #[cfg(target_os = "linux")]
        control(
            dir.path(),
            &Default::default(),
            "aniRecoveryUrgent",
            json!(enabled),
            None,
            None,
        )
        .unwrap();
        let saved = control(
            dir.path(),
            &Default::default(),
            "ani",
            Value::Null,
            None,
            None,
        )
        .unwrap();
        #[cfg(target_os = "linux")]
        assert_eq!(
            saved["config"]["recovery_urgent"]
                .as_bool()
                .unwrap_or(false),
            enabled
        );
        assert_eq!(saved["config"]["recovery"], enabled);
        assert_eq!(saved["config"]["direct"], sample["direct"]);
        assert_eq!(saved["config"]["network"], sample["network"]);
    }
    std::fs::write(&file, b"{").unwrap();
    assert!(
        control(
            dir.path(),
            &Default::default(),
            "aniRecovery",
            json!(true),
            None,
            None
        )
        .is_err()
    );
    assert_eq!(std::fs::read(file).unwrap(), b"{");
}

#[cfg(all(test, unix))]
#[test]
fn partial_reply_cancelled_before_late_readiness() {
    use std::{io::Write, os::unix::net::UnixStream, sync::mpsc};
    let c = Controller::default();
    let (g, _) = c.reserve(Some(42)).unwrap();
    let (r, mut w) = UnixStream::pair().unwrap();
    r.set_read_timeout(Some(Duration::from_millis(25))).unwrap();
    w.write_all(b"rea").unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::scope(|scope| {
        let reader = scope.spawn(|| {
            let calls = std::cell::Cell::new(0);
            readiness(
                r,
                || {
                    calls.set(calls.get() + 1);
                    if calls.get() == 2 {
                        tx.send(()).unwrap()
                    }
                    c.state.lock().unwrap().phase != Starting
                },
                Instant::now() + Duration::from_secs(2),
            )
        });
        rx.recv_timeout(Duration::from_secs(1)).unwrap();
        c.cancel();
        let _ = w.write_all(b"dy\n");
        let _ = reader.join().unwrap();
        assert!(!c.transition(g, Starting, Running));
        c.finish(g, None);
        assert!(c.wait(g, true).is_ok());
    });
}

#[test]
fn cancellation_before_spawn() {
    let c = Controller::default();
    let (g, _) = c.reserve(None).unwrap();
    c.cancel();
    assert_eq!(
        c.own(g, Command::new("missing-worker")).unwrap_err(),
        "Cancelled"
    );
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn direct_child_reaped_on_cancel_error_and_stop() {
    use std::{io::Write, os::unix::net::UnixStream};
    for frame in [b"".as_slice(), b"bad", b"ready\n"] {
        let c = Controller::default();
        let (g, _) = c.reserve(None).unwrap();
        // Our own test harness, blocked until its stdin closes.
        let child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "ani::fake_worker"])
            .env("ANI_TEST_WORKER", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let pid = child.id();
        let (r, mut w) = UnixStream::pair().unwrap();
        r.set_read_timeout(Some(Duration::from_millis(25))).unwrap();
        if frame.is_empty() {
            c.cancel();
        } else {
            w.write_all(frame).unwrap();
        }
        std::thread::scope(|scope| {
            let run = scope.spawn(|| {
                let result = c.manage(g, child, r);
                c.finish(g, result.clone().err());
                result
            });
            if frame == b"ready\n" {
                c.wait(g, false).unwrap();
                let barrier = std::sync::Barrier::new(2);
                std::thread::scope(|s| {
                    let stop = || {
                        barrier.wait();
                        let generation = c.cancel();
                        c.wait(generation, true).unwrap()
                    };
                    s.spawn(stop);
                    stop();
                });
            }
            assert_eq!(run.join().unwrap().is_ok(), frame == b"ready\n");
        });
        assert!(!Path::new(&format!("/proc/{pid}")).exists());
    }
}
#[cfg(all(test, target_os = "linux"))]
#[test]
fn fake_worker() {
    if std::env::var_os("ANI_TEST_WORKER").is_some() {
        let _ = std::io::stdin().read(&mut [0]);
    }
}

#[cfg(all(test, unix))]
#[test]
fn slow_compatible_peer() {
    use std::{io::Write, os::unix::net::UnixStream};
    let (r, mut w) = UnixStream::pair().unwrap();
    r.set_read_timeout(Some(Duration::from_millis(25))).unwrap();
    std::thread::scope(|scope| {
        let end = Instant::now() + Duration::from_secs(22);
        let reader = scope.spawn(move || readiness(r, || false, end));
        w.write_all(b"re").unwrap();
        // Deliberate slow workload, independent of thread ordering.
        std::thread::sleep(Duration::from_millis(5200));
        w.write_all(b"ady\n").unwrap();
        reader.join().unwrap().unwrap();
    });
}

#[test]
fn save_direct_validates_without_starting() {
    let dir = tempfile::tempdir().unwrap();
    let c = Arc::new(Controller::default());
    let config = json!({"socks5":"127.0.0.1:10809","system_dns":false,"hosts":{"localhost":["127.0.0.1"]},"split_hello":true});
    let call = |action, data| control(dir.path(), &c, action, data, None, None);
    let result = call("aniSave", config).unwrap();
    assert_eq!(result["generation"], 0);
    assert_eq!(result["running"], false);
    let file = dir.path().join("ani.json");
    let before = std::fs::read(&file).unwrap();
    assert!(call("aniSave", json!({"socks5":"0.0.0.0:90"})).is_err());
    assert_eq!(std::fs::read(file).unwrap(), before);
    assert_eq!(
        call("ani", Value::Null).unwrap()["config"]["direct"]["split_hello"],
        true
    );
}

#[test]
fn direct_logs_are_bounded_and_newest_first() {
    let c = Controller::default();
    let input = format!("{}{}\nlast", "old\n".repeat(130), "x".repeat(2000));
    capture(c.logs.clone(), input.as_bytes());
    let snapshot = c.snapshot();
    let lines: Vec<_> = snapshot["logs"].as_str().unwrap().lines().collect();
    assert_eq!(lines.len(), 120);
    assert_eq!(lines[0], "last");
    assert_eq!(lines[1].len(), 1024);
}

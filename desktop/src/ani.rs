#[path = "../../src/ani/settings.rs"]
mod settings;
use super::{Reply, err, write_json};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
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

pub fn control(dir: &Path, worker: &mut Option<Child>, action: &str, data: Value) -> Reply {
    if let Some(child) = worker {
        if action == "aniStop" {
            stop(child)?
        }
        if child.try_wait().map_err(err)?.is_some() {
            *worker = None
        }
    }
    if action == "aniStop" {
        return Ok(json!({"running":false}));
    }
    let mut config = match settings::read(dir).map_err(err)? {
        Some(s) => json!(s),
        None => json!({"version":1,"recovery":false}),
    };
    match action {
        "aniRecoveryUrgent" => {
            config["recovery_urgent"] = json!(data.as_bool().ok_or("Expected urgent switch")?)
        }
        "aniRecovery" => {
            config["recovery"] = json!(data.as_bool().ok_or("Expected recovery switch")?)
        }
        "aniStart" => {
            if worker.is_some() {
                return Err("Direct Access is already running".into());
            }
            if !data.is_object() {
                return Err("Expected Direct Access settings".into());
            }
            config["direct"] = data;
        }
        "ani" => {}
        _ => return Err("Unknown ANI action".into()),
    }
    if action != "ani" {
        settings::parse(&serde_json::to_vec_pretty(&config).map_err(err)?).map_err(err)?;
        write_json(&dir.join("ani.json"), &config)?;
    }
    if action == "aniStart" {
        let exe = std::env::current_exe()
            .map_err(err)?
            .with_file_name(format!("native-dialer{}", std::env::consts::EXE_SUFFIX));
        let mut cmd = Command::new(exe);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd
            .args(["direct", "--desktop"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(err)?;
        let mut line = String::new();
        let reply = BufReader::new(child.stdout.take().unwrap()).read_line(&mut line);
        if reply.is_err() || line.trim() != "ready" {
            stop(&mut child)?;
            return Err(
                "Direct Access failed to start. Check listener ports and CLI version.".into(),
            );
        }
        *worker = Some(child);
    }
    Ok(json!({"config":config,"running":worker.is_some()}))
}

#[test]
fn recovery_preserves_direct_and_refuses_bad_input() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("ani.json");
    let sample: Value =
        serde_json::from_str(include_str!("../../docs/adaptive-network/ani.example.json")).unwrap();
    write_json(&file, &sample).unwrap();
    for enabled in [true, false] {
        control(dir.path(), &mut None, "aniRecovery", json!(enabled)).unwrap();
        let saved = control(dir.path(), &mut None, "ani", Value::Null).unwrap();
        assert_eq!(saved["config"]["recovery"], enabled);
        assert_eq!(saved["config"]["direct"], sample["direct"]);
        assert_eq!(saved["config"]["network"], sample["network"]);
    }
    std::fs::write(&file, b"{").unwrap();
    assert!(control(dir.path(), &mut None, "aniRecovery", json!(true)).is_err());
    assert_eq!(std::fs::read(file).unwrap(), b"{");
}

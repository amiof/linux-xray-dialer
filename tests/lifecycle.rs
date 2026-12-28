#![cfg(unix)]
use std::{fs, os::unix::fs::MetadataExt, process::Command};

#[test]
fn private_profile_and_supervision() {
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().simple().to_string());
    let binary = env!("CARGO_BIN_EXE_native-dialer");
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let link = dir.join("fixture");
    let run = |args: &[&str], ok: bool| {
        let result = Command::new(binary)
            .env("XDG_CONFIG_HOME", &dir)
            .env("DIALER_SOCKS", port.to_string())
            .args(args)
            .output()
            .unwrap();
        assert_eq!(
            result.status.success(),
            ok,
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        String::from_utf8(result.stdout).unwrap()
    };
    run(&["init"], true);
    let id = uuid::Uuid::new_v4().to_string();
    fs::write(
        &link,
        format!(
            "vless://{id}@192.0.2.1:443?security=tls&type=ws&host=example.org&path=%2Fa%3Fed%3D512"
        ),
    )
    .unwrap();
    let args = ["configure", "--browser-link", link.to_str().unwrap()];
    run(&args, true);
    let path = dir.join("native-dialer/profile.json");
    let original = fs::read(&path).unwrap();
    assert_eq!(path.metadata().unwrap().mode() & 0o777, 0o600);
    run(&args, false);
    assert_eq!(fs::read(&path).unwrap(), original);
    let profile: serde_json::Value = serde_json::from_slice(&original).unwrap();
    assert_eq!(profile["address"], "192.0.2.1");
    assert_eq!(profile["host"], "example.org");
    assert!(profile.get("password").is_none());
    assert_eq!(profile["early"], 512);
    assert_eq!(profile["path"], "/a");
    if std::env::var_os("XRAY").is_some() || std::path::Path::new("Xray-linux-64/xray").exists() {
        if std::path::Path::new("Xray-linux-64/xray").is_file() {
            let mut legacy = profile.clone();
            legacy["xray"] = "xray".into();
            fs::write(&path, legacy.to_string()).unwrap();
            assert!(
                Command::new(binary)
                    .current_dir(&dir)
                    .env("XDG_CONFIG_HOME", &dir)
                    .env_remove("XRAY")
                    .env("PATH", "/nonexistent")
                    .arg("validate")
                    .status()
                    .unwrap()
                    .success()
            );
            fs::write(&path, &original).unwrap();
        }
        run(&["validate"], true);
        let started = run(&["start"], true);
        let status = run(&["status"], true);
        run(&["start"], false);
        let restarted = run(&["restart"], true);
        run(&["stop"], true);
        assert!(
            started.contains("Running")
                && status.contains("Control ready")
                && restarted.contains("Running")
        );
        assert_eq!(run(&["status"], true), "Stopped\n");
        let logs = run(&["logs"], true);
        assert!(!logs.contains(&id));
    }
    fs::remove_dir_all(dir).unwrap();
}

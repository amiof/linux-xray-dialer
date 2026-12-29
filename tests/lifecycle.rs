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
        use std::io::{Read, Write};
        let mut socks = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        socks
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        socks.write_all(b"\x05\x01\x00").unwrap();
        let mut auth = [0; 2];
        socks.read_exact(&mut auth).unwrap();
        assert_eq!(auth, [5, 0]);
        socks
            .write_all(b"\x05\x01\x00\x03\x0ctest.invalid\x01\xbb")
            .unwrap();
        let visible = (0..40).any(|_| {
            let snapshot: serde_json::Value =
                serde_json::from_str(&run(&["dashboard"], true)).unwrap();
            if snapshot["requests"]
                .to_string()
                .contains("test.invalid:443")
            {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
            false
        });
        drop(socks);
        let private = !run(&["metrics"], true).contains("test.invalid");
        let restarted = run(&["restart"], true);
        let cleared = !run(&["dashboard"], true).contains("test.invalid");
        run(&["stop"], true);
        assert!(visible && private && cleared);
        assert!(
            started.contains("Running")
                && status.contains("Control ready")
                && restarted.contains("Running")
        );
        assert_eq!(run(&["status"], true), "Stopped\n");
        let logs = run(&["logs"], true);
        assert!(!logs.contains(&id) && !logs.contains("test.invalid"));
    }
    fs::remove_dir_all(dir).unwrap();
}

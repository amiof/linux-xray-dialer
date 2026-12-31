#![cfg(unix)]
use serde_json::Value;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Command, Output, Stdio},
};

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_native-dialer"))
        .args(args)
        .env("XDG_CONFIG_HOME", root)
        .env("XRAY", "/missing/no-xray")
        .env("PATH", "")
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn discovery_is_read_only_even_without_config_or_executables() {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let all = run(&root, &["ani-capabilities"]);
    assert!(all.status.success());
    let catalog: Value = serde_json::from_slice(&all.stdout).unwrap();
    let entries = catalog["backends"].as_array().unwrap();
    assert_eq!(entries.len(), 4);
    for entry in entries {
        let one = run(&root, &["ani-capabilities", entry["id"].as_str().unwrap()]);
        assert!(one.status.success());
        let value: Value = serde_json::from_slice(&one.stdout).unwrap();
        assert_eq!(&value["backends"][0], entry);
        assert!(entry.get("grant").is_none());
    }
    let unknown = run(&root, &["ani-capabilities", "secret-not-an-id"]);
    assert!(!unknown.status.success());
    assert!(unknown.stdout.is_empty());
    assert!(!String::from_utf8_lossy(&unknown.stderr).contains("secret-not-an-id"));
    assert!(!root.exists());
}

#[test]
fn direct_rejects_missing_or_invalid_v1_without_writing_state() {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let dir = root.join("native-dialer");
    let missing = run(&root, &["direct", "--desktop"]);
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("missing ani.json"));
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    let file = dir.join("ani.json");
    for bytes in [
        r#"{"version":1}"#,
        r#"{"version":2}"#,
        r#"{"version":1,"unexpected":true}"#,
    ] {
        fs::write(&file, bytes).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        let out = run(&root, &["direct", "--desktop"]);
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
        assert_eq!(fs::read_to_string(&file).unwrap(), bytes);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    }
    fs::remove_dir_all(root).unwrap();
}

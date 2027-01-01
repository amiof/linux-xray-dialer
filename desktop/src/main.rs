#![cfg_attr(windows, windows_subsystem = "windows")]
mod ani;
mod categories;
mod download;
#[cfg(windows)]
mod elevation;
#[path = "../../src/geodata.rs"]
mod geodata;
#[cfg(target_os = "linux")]
mod tun_access;
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
};
type Reply = Result<Value, String>;
struct App {
    dir: PathBuf,
    selected: Mutex<PathBuf>,
    resume: Mutex<Option<String>>,
    direct: std::sync::Arc<ani::Controller>,
}
fn cli(action: &str, file: Option<&Path>) -> Result<String, String> {
    cli_method(action, file, None)
}
fn cli_method(action: &str, file: Option<&Path>, method: Option<&str>) -> Result<String, String> {
    let mut cmd = worker_command(method)?;
    cmd.arg(action);
    if let Some(path) = file {
        cmd.arg("--config").arg(path);
    }
    worker_output(cmd, action)
}
fn worker_command(method: Option<&str>) -> Result<Command, String> {
    let exe = std::env::current_exe()
        .map_err(err)?
        .with_file_name(format!("native-dialer{}", std::env::consts::EXE_SUFFIX));
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    ani::apply_method(&mut cmd, method)?;
    Ok(cmd)
}
fn worker_output(mut cmd: Command, _action: &str) -> Result<String, String> {
    #[cfg(windows)]
    let o = if matches!(_action, "start" | "restart") {
        // A background supervisor can keep inherited pipes open after the CLI exits.
        use std::process::{Output, Stdio};
        let mut errors = tempfile::tempfile().map_err(err)?;
        let status = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(errors.try_clone().map_err(err)?)
            .status()
            .map_err(err)?;
        errors.rewind().map_err(err)?;
        let mut stderr = Vec::new();
        errors.take(65536).read_to_end(&mut stderr).map_err(err)?;
        Output {
            status,
            stdout: Vec::new(),
            stderr,
        }
    } else {
        cmd.output().map_err(err)?
    };
    #[cfg(not(windows))]
    let o = cmd.output().map_err(err)?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr)
            .lines()
            .filter(|l| !l.starts_with("Browser mode"))
            .collect::<Vec<_>>()
            .join("\n"));
    }
    Ok(String::from_utf8_lossy(&o.stdout).trim().to_owned())
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn tail(path: PathBuf) -> String {
    let Ok(mut f) = fs::File::open(path) else {
        return String::new();
    };
    let size = f.metadata().map(|m| m.len()).unwrap_or_default();
    let _ = f.seek(SeekFrom::Start(size.saturating_sub(32768)));
    let mut buf = Vec::new();
    let _ = f.take(32768).read_to_end(&mut buf);
    let text = String::from_utf8_lossy(&buf);
    text.lines().rev().take(120).collect::<Vec<_>>().join("\n")
}
#[tauri::command]
async fn snapshot(app: tauri::State<'_, App>) -> Reply {
    let dir = app.dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let metrics = match cli("dashboard", None).or_else(|_| cli("metrics", None)) {
            Ok(s) => serde_json::from_str::<Value>(&s).map_err(err)?,
            Err(e) => {
                let legacy = cli("status", None)?;
                if !legacy.starts_with("Running") {
                    return Err(e);
                }
                json!({"legacy":legacy})
            }
        };
        Ok(json!({"metrics":metrics,"logs":tail(dir.join("events.log"))}))
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn connection_probe() -> Reply {
    tauri::async_runtime::spawn_blocking(|| {
        let metrics: Value = serde_json::from_str(&cli("metrics", None)?).map_err(err)?;
        if metrics["state"] != "ready" {
            return Err("Connection is not ready".into());
        }
        let port = metrics["connection"]["socks"]
            .as_u64()
            .filter(|p| (1..=65535).contains(p))
            .ok_or("Missing SOCKS port")?;
        let output = download::tool("curl")
            .args([
                "-q",
                "--fail",
                "--silent",
                "--show-error",
                "--max-time",
                "10",
                "--max-filesize",
                "16384",
                "--noproxy",
                "",
                "--proxy",
                &format!("socks5h://127.0.0.1:{port}"),
                "--write-out",
                "\n%{time_total}",
                "https://ipwho.is/?fields=success,country_code",
            ])
            .output()
            .map_err(err)?;
        if !output.status.success() {
            return Err("Connection check failed".into());
        }
        parse_probe(&output.stdout)
    })
    .await
    .map_err(err)?
}
fn parse_probe(output: &[u8]) -> Reply {
    let text = std::str::from_utf8(output).map_err(err)?;
    let (body, time) = text.rsplit_once('\n').ok_or("Invalid check response")?;
    let response: Value = serde_json::from_str(body).map_err(err)?;
    let country = response["country_code"]
        .as_str()
        .filter(|s| s.len() == 2 && s.bytes().all(|b| b.is_ascii_uppercase()))
        .ok_or("Country unavailable")?;
    if response["success"] != true {
        return Err("Country unavailable".into());
    }
    let seconds: f64 = time.trim().parse().map_err(err)?;
    if !seconds.is_finite() || seconds < 0.0 {
        return Err("Invalid response time".into());
    }
    Ok(json!({"country": country, "ms": (seconds * 1000.0).round()}))
}
fn read_config(path: &Path) -> Reply {
    if path.symlink_metadata().map_err(err)?.len() >= 65536 {
        return Err("Config exceeds 64 KiB".into());
    }
    let v: Value = serde_json::from_slice(&fs::read(path).map_err(err)?).map_err(err)?;
    if !v["vless"].is_string() || !v["xray"].is_string() {
        return Err("Expected a native-dialer config.json".into());
    }
    Ok(v)
}
fn write_json(path: &Path, value: &Value) -> Result<(), String> {
    let mut f =
        tempfile::NamedTempFile::new_in(path.parent().ok_or("Invalid path")?).map_err(err)?;
    f.write_all(&serde_json::to_vec_pretty(value).map_err(err)?)
        .map_err(err)?;
    f.persist(path).map_err(err)?;
    Ok(())
}
fn remember(path: &Path, core: &str, exe: &Value) -> Result<(), String> {
    let field = match core {
        "sing-box" => "sing_box",
        "xray" => "xray",
        _ => return Err("Unknown core".into()),
    };
    let mut config = if path.exists() {
        read_config(path)?
    } else {
        json!({"xray":"","vless":"","socks":10808,"backend":"rustls"})
    };
    config[field] = exe.clone();
    write_json(path, &config)
}
#[tauri::command]
async fn control(
    app: tauri::State<'_, App>,
    action: String,
    data: Option<Value>,
    request_id: Option<u64>,
    method: Option<String>,
) -> Reply {
    let mut path = app.selected.lock().map_err(err)?.clone();
    match action.as_str() {
        "appDns" => return Ok(json!(ani::settings::app_dns(&app.dir).map_err(err)?)),
        "saveAppDns" => {
            let value: Option<ani::settings::AppDns> =
                serde_json::from_value(data.unwrap_or_default()).map_err(err)?;
            if let Some(d) = &value {
                d.validate().map_err(err)?;
            }
            write_json(&app.dir.join("app-dns.json"), &json!(value))?;
            return Ok(json!(value));
        }
        "directTest" => {
            let data = data.unwrap_or_default();
            let host = data["host"].as_str().ok_or("Missing domain")?;
            let mode = data["mode"].as_str().ok_or("Missing method")?;
            let mss: Option<u16> = serde_json::from_value(data["mss"].clone()).map_err(err)?;
            if mss.is_some_and(|n| !(88..=1460).contains(&n)) {
                return Err("Invalid MSS".into());
            }
            let early = data["early"].as_bool().unwrap_or(false);
            let manual = matches!(mode, "sni-write" | "sni-record").then_some(mode);
            let mut cmd = worker_command(manual)?;
            cmd.args(["direct-test", host, mode]);
            if let Some(mss) = mss {
                cmd.arg(mss.to_string());
            }
            if early {
                cmd.arg("early");
            }
            return tauri::async_runtime::spawn_blocking(move || {
                let output = worker_output(cmd, "direct-test")?;
                serde_json::from_str(&output).map_err(err)
            })
            .await
            .map_err(err)?;
        }
        "aniStatus" => return Ok(app.direct.snapshot()),
        "ani" | "aniSave" | "aniRecovery" | "aniRecoveryUrgent" | "aniRecoveryPrefix"
        | "aniStart" | "aniStop" => {
            let dir = app.dir.clone();
            let direct = app.direct.clone();
            return tauri::async_runtime::spawn_blocking(move || {
                ani::control(
                    &dir,
                    &direct,
                    &action,
                    data.unwrap_or_default(),
                    request_id,
                    method.as_deref(),
                )
            })
            .await
            .map_err(err)?;
        }
        #[cfg(target_os = "linux")]
        "dnsStatus" => {
            let custom = ani::settings::app_dns(&app.dir).map_err(err)?.is_some()
                || data.and_then(|v| v.as_bool()).unwrap_or(false);
            return tauri::async_runtime::spawn_blocking(move || {
                let mut issues = Vec::new();
                if !Path::new("/run/systemd/system").is_dir() {
                    return Ok(json!(["noSystemd"]));
                }
                if !Path::new("/usr/sbin/nft").exists() && !Path::new("/usr/bin/nft").exists() {
                    issues.push("noNft");
                }
                let check = |action: &str, unit: &str| {
                    Command::new("/usr/bin/systemctl")
                        .args([action, "--quiet", unit])
                        .status()
                        .is_ok_and(|s| s.success())
                };
                if !check("is-active", "systemd-resolved.service")
                    || !Path::new("/usr/bin/resolvectl").exists()
                {
                    issues.push("noResolved");
                }
                let unit = if custom {
                    "native-dialer-dns.service"
                } else {
                    "native-dialer-system-dns.service"
                };
                if !Path::new("/etc/systemd/system").join(unit).is_file()
                    || !check("is-enabled", unit)
                {
                    issues.push("noGuard");
                }
                if !issues.is_empty() && !Path::new("/usr/bin/pkexec").exists() {
                    issues.push("noPkexec");
                }
                Ok(json!(issues))
            })
            .await
            .map_err(err)?;
        }
        #[cfg(target_os = "linux")]
        "installDns" => {
            return tauri::async_runtime::spawn_blocking(|| {
                let out = tun_access::with_agent(
                    || {
                        Command::new("/usr/bin/pkexec")
                            .env("LC_ALL", "C")
                            .args([
                                "--disable-internal-agent",
                                "/bin/sh",
                                "-c",
                                include_str!("install-dns.sh"),
                            ])
                            .output()
                            .map_err(err)
                    },
                    "DNS",
                )?;
                if !out.status.success() {
                    return Err(format!(
                        "DNS setup failed or cancelled. {}",
                        String::from_utf8_lossy(&out.stderr)
                    ));
                }
                Ok(Value::Null)
            })
            .await
            .map_err(err)?;
        }
        #[cfg(target_os = "linux")]
        "setupTun" => {
            let dir = app.dir.clone();
            let data = data.ok_or("Missing TUN core")?;
            let core = data["core"].as_str().ok_or("Missing core")?.to_owned();
            let key = core.clone();
            let installed = tauri::async_runtime::spawn_blocking(move || {
                tun_access::setup(&dir, data["path"].as_str().unwrap_or_default(), &key)
            })
            .await
            .map_err(err)??;
            remember(&path, &core, &installed)?;
            write_json(&app.dir.join("last-file.json"), &json!(path))?;
            return Ok(installed);
        }
        "applications" => {
            return tauri::async_runtime::spawn_blocking(applications)
                .await
                .map_err(err)?;
        }
        "categories" => {
            let dir = app.dir.clone();
            let data = data.ok_or("Missing category source")?;
            return tauri::async_runtime::spawn_blocking(move || {
                let name = match data["kind"].as_str() {
                    Some("geoip") => "geoip.dat",
                    Some("geosite") => "geosite.dat",
                    _ => return Err("Unknown Geo type".into()),
                };
                let base = data["assets"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(PathBuf::from)
                    .or_else(|| geodata::installed(&dir).pop())
                    .or_else(|| {
                        Path::new(data["xray"].as_str()?)
                            .parent()
                            .map(Path::to_owned)
                    })
                    .filter(|p| p.is_absolute())
                    .ok_or("Missing Geo directory")?;
                Ok(json!(categories::read(&base.join(name))?))
            })
            .await
            .map_err(err)?;
        }
        "updateGeo" => {
            let dir = app.dir.clone();
            return tauri::async_runtime::spawn_blocking(move || download::update_geo(&dir))
                .await
                .map_err(err)?;
        }
        "download" => {
            let dir = app.dir.clone();
            let core = data
                .as_ref()
                .and_then(Value::as_str)
                .ok_or("Missing core")?
                .to_owned();
            let key = core.clone();
            let release =
                tauri::async_runtime::spawn_blocking(move || download::install(&dir, &key))
                    .await
                    .map_err(err)??;
            remember(&path, &core, &release["path"])?;
            write_json(&app.dir.join("last-file.json"), &json!(path))?;
            return Ok(release);
        }
        "browseAssets" => {
            return Ok(json!(
                rfd::AsyncFileDialog::new()
                    .pick_folder()
                    .await
                    .map(|p| p.path().to_owned())
            ));
        }
        "browseApp" => {
            let Some(file) = rfd::AsyncFileDialog::new().pick_file().await else {
                return Ok(Value::Null);
            };
            #[cfg(unix)]
            let path = file.path().canonicalize().map_err(err)?;
            #[cfg(windows)]
            let path = file.path();
            return Ok(json!(path.to_str().ok_or("Invalid application path")?));
        }
        "browse" => {
            return Ok(json!(
                rfd::AsyncFileDialog::new()
                    .pick_file()
                    .await
                    .map(|p| p.path().to_owned())
            ));
        }
        "changeLink" => {
            let input = data.ok_or("Missing link")?;
            let old = input["old"].as_str().ok_or("Missing original link")?;
            let new = input["link"].as_str().ok_or("Missing replacement")?;
            let _guard = app.selected.lock().map_err(err)?;
            let mut links = saved_links(&app.dir)?;
            let mut config = if path.exists() {
                read_config(&path)?
            } else {
                Value::Null
            };
            let current =
                !old.is_empty() && config["vless"].as_str().is_some_and(|s| s.trim() == old);
            if current && new.is_empty() {
                config["vless"] = json!("");
                write_json(&path, &config)?;
            }
            if let Some(i) = links.iter().position(|v| v == old) {
                links.remove(i);
                if !new.is_empty() && !links.iter().any(|v| v == new) {
                    links.insert(i, new.into());
                }
            } else if !new.is_empty() && !links.iter().any(|v| v == new) {
                links.push(new.into());
            }
            write_json(&app.dir.join("saved-links.json"), &json!(links))?;
            return Ok(json!(links));
        }
        "links" | "addLinks" => {
            let _guard = app.selected.lock().map_err(err)?;
            let mut links = saved_links(&app.dir)?;
            if action == "addLinks" {
                let additions: Vec<String> =
                    serde_json::from_value(data.ok_or("Missing links")?).map_err(err)?;
                for link in additions {
                    if !link.starts_with("vless://") || link.len() > 65535 {
                        return Err("Invalid VLESS link".into());
                    }
                    if !links.contains(&link) {
                        links.push(link);
                    }
                }
                write_json(&app.dir.join("saved-links.json"), &json!(links))?;
            }
            return Ok(json!(links));
        }
        "open" | "load" | "new" => {
            if action == "open" {
                let Some(f) = rfd::AsyncFileDialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file()
                    .await
                else {
                    return Ok(Value::Null);
                };
                path = f.path().to_owned();
            }
            if action == "new" {
                path = app.dir.join("config.json");
            }
            let config = if path.exists() {
                read_config(&path)?
            } else {
                json!({"xray":"","vless":"","socks":10808,"backend":"rustls"})
            };
            #[cfg(target_os = "linux")]
            let config = {
                let mut config = config;
                if config["sing_box"].as_str().is_none_or(str::is_empty) {
                    config["sing_box"] = json!(tun_access::existing("sing-box"));
                }
                config
            };
            if action == "open" {
                write_json(&app.dir.join("last-file.json"), &json!(path))?;
            }
            let resume = app.resume.lock().map_err(err)?.take();
            *app.selected.lock().map_err(err)? = path.clone();
            return Ok(
                json!({"path":path,"config":config,"windows":cfg!(windows),"resume":resume,"geo":geodata::installed(&app.dir).pop()}),
            );
        }
        "save" => {
            let v = data.ok_or("Missing config")?;
            let mut tmp = tempfile::Builder::new()
                .suffix(".json")
                .tempfile_in(path.parent().ok_or("Invalid path")?)
                .map_err(err)?;
            tmp.write_all(&serde_json::to_vec_pretty(&v).map_err(err)?)
                .map_err(err)?;
            tmp.flush().map_err(err)?;
            let candidate = tmp.path().to_owned();
            tauri::async_runtime::spawn_blocking(move || cli("validate", Some(&candidate)))
                .await
                .map_err(err)??;
            tmp.persist(&path).map_err(err)?;
            write_json(&app.dir.join("last-file.json"), &json!(path))?;
            return Ok(json!("saved"));
        }
        "stop" | "validate" | "start" | "restart" => (),
        _ => return Err("Unknown command".into()),
    }
    #[cfg(windows)]
    if matches!(action.as_str(), "start" | "restart")
        && !elevation::admin()
        && read_config(&path)?["mode"] == "tun"
    {
        elevation::relaunch(&path, &action)?;
        std::process::exit(0);
    }
    tauri::async_runtime::spawn_blocking(move || {
        cli_method(
            &action,
            (action != "stop").then_some(path.as_path()),
            method.as_deref(),
        )
        .map(Value::String)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
fn clipboard_text() -> Result<String, String> {
    #[cfg(target_os = "linux")]
    return gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD)
        .wait_for_text()
        .map(|s| s.to_string())
        .ok_or_else(|| "Empty clipboard".into());
    #[cfg(not(target_os = "linux"))]
    Err("Use WebView clipboard".into())
}

#[tauri::command]
fn copy_link(link: String) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let clipboard = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
        clipboard.set_text(&link);
        clipboard.store();
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    Err("Use WebView clipboard".into())
}

fn saved_links(dir: &Path) -> Result<Vec<String>, String> {
    match fs::read(dir.join("saved-links.json")) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(err),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(err(e)),
    }
}

fn main() {
    let dir =
        PathBuf::from(cli("init", None).expect("Place native-dialer beside native-dialer-ui"));
    let selected = std::env::current_dir()
        .unwrap_or_else(|_| dir.clone())
        .join("config.json");
    let selected = if selected.is_file() {
        selected
    } else {
        dir.join("config.json")
    };
    let selected = fs::read(dir.join("last-file.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<PathBuf>(&b).ok())
        .filter(|p| p.is_absolute() && p.is_file())
        .unwrap_or(selected);
    let resume: Option<String> = None;
    #[cfg(windows)]
    let (selected, resume) = {
        let args: Vec<_> = std::env::args().skip(1).collect();
        match args.as_slice() {
            [flag, action, path]
                if flag == "--resume-tun"
                    && elevation::admin()
                    && matches!(action.as_str(), "start" | "restart")
                    && Path::new(path).is_absolute() =>
            {
                (PathBuf::from(path), Some(action.clone()))
            }
            _ => (selected, resume),
        }
    };
    tauri::Builder::default()
        .manage(App {
            dir,
            direct: Default::default(),
            selected: Mutex::new(selected),
            resume: Mutex::new(resume),
        })
        .invoke_handler(tauri::generate_handler![
            clipboard_text,
            copy_link,
            snapshot,
            control,
            connection_probe
        ])
        .run(tauri::generate_context!())
        .expect("Cannot open Native Dialer");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn probe_response_validates_country_and_time() {
        assert_eq!(
            parse_probe(b"{\"success\":true,\"country_code\":\"DE\"}\n0.1234").unwrap(),
            json!({"country":"DE","ms":123.0})
        );
        assert!(parse_probe(b"{\"success\":false,\"country_code\":\"DE\"}\n0.1").is_err());
        assert!(parse_probe(b"{\"success\":true,\"country_code\":\"XX!\"}\n0.1").is_err());
        assert!(parse_probe(b"{\"success\":true,\"country_code\":\"DE\"}\nNaN").is_err());
    }
    #[test]
    fn downloaded_paths_survive_reopening_and_manual_changes() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("config.json");
        remember(&p, "xray", &json!("/first")).unwrap();
        let mut cfg = read_config(&p).unwrap();
        cfg["vless"] = json!("private-link");
        cfg["xray"] = json!("/manual");
        write_json(&p, &cfg).unwrap();
        remember(&p, "sing-box", &json!("/helper")).unwrap();
        assert_eq!(read_config(&p).unwrap()["xray"], "/manual");
        remember(&p, "xray", &json!("/updated")).unwrap();
        let saved = read_config(&p).unwrap();
        assert_eq!(saved["xray"], "/updated");
        assert_eq!(saved["sing_box"], "/helper");
        assert_eq!(saved["vless"], "private-link");
    }
}

fn applications() -> Reply {
    let mut paths = std::collections::BTreeSet::new();
    #[cfg(target_os = "linux")]
    {
        use gtk::gio::{AppInfo, prelude::AppInfoExt};
        for app in AppInfo::all().into_iter().filter(|app| app.should_show()) {
            if let Some(path) = gtk::glib::find_program_in_path(app.executable())
                .and_then(|p| p.canonicalize().ok())
            {
                if !matches!(
                    path.file_name().and_then(|n| n.to_str()),
                    Some("env" | "flatpak" | "snap" | "bash" | "sh" | "dash")
                ) {
                    paths.insert(path);
                }
            }
        }
        for entry in fs::read_dir("/proc").map_err(err)?.flatten() {
            if entry.file_name().to_string_lossy().parse::<u32>().is_ok() {
                if let Ok(path) = fs::read_link(entry.path().join("exe")) {
                    if path.is_file() {
                        paths.insert(path);
                    }
                }
            }
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let output = Command::new(PathBuf::from(std::env::var_os("SystemRoot").ok_or("Missing SystemRoot")?)
            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
            .creation_flags(0x08000000)
            .args(["-NoProfile", "-NonInteractive", "-Command", r#"[Console]::OutputEncoding=[Text.Encoding]::UTF8
$p = (Get-Process).Path
$s = New-Object -ComObject WScript.Shell
foreach ($dir in 'Programs','CommonPrograms') {
 Get-ChildItem ([Environment]::GetFolderPath($dir)) -Recurse -Filter *.lnk -ErrorAction SilentlyContinue | ForEach-Object { $s.CreateShortcut($_.FullName).TargetPath }
}
$p"#]).output().map_err(err)?;
        if !output.status.success() {
            return Err("Cannot list applications".into());
        }
        paths.extend(
            String::from_utf8(output.stdout)
                .map_err(err)?
                .lines()
                .filter(|s| s.to_ascii_lowercase().ends_with(".exe"))
                .map(PathBuf::from),
        );
    }
    Ok(json!(
        paths
            .iter()
            .filter_map(|p| p.to_str())
            .filter(|s| !s.chars().any(char::is_control))
            .collect::<Vec<_>>()
    ))
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn applications_include_current_executable() {
    assert!(
        applications()
            .unwrap()
            .as_array()
            .unwrap()
            .contains(&json!(std::env::current_exe().unwrap()))
    );
}

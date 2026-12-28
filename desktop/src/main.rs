#![cfg_attr(windows, windows_subsystem = "windows")]
mod download;
#[cfg(windows)]
mod elevation;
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
}
fn cli(action: &str, file: Option<&Path>) -> Result<String, String> {
    let exe = std::env::current_exe()
        .map_err(err)?
        .with_file_name(format!("native-dialer{}", std::env::consts::EXE_SUFFIX));
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.arg(action);
    if let Some(path) = file {
        cmd.arg("--config").arg(path);
    }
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
        let metrics = match cli("metrics", None) {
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
async fn control(app: tauri::State<'_, App>, action: String, data: Option<Value>) -> Reply {
    let mut path = app.selected.lock().map_err(err)?.clone();
    match action.as_str() {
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
        "browse" => {
            return Ok(json!(
                rfd::AsyncFileDialog::new()
                    .pick_file()
                    .await
                    .map(|p| p.path().to_owned())
            ));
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
                json!({"path":path,"config":config,"windows":cfg!(windows),"resume":resume}),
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
        cli(&action, (action != "stop").then_some(path.as_path())).map(Value::String)
    })
    .await
    .map_err(err)?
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
            selected: Mutex::new(selected),
            resume: Mutex::new(resume),
        })
        .invoke_handler(tauri::generate_handler![snapshot, control])
        .run(tauri::generate_context!())
        .expect("Cannot open Native Dialer");
}

#[cfg(test)]
mod tests {
    use super::*;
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

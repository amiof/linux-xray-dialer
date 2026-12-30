mod ani;
mod config;
mod dialer;
mod geodata;
mod manager;
mod tls;
use anyhow::{Context, Result, ensure};
use config::Profile;
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::{env, fs, path::PathBuf};
#[cfg(windows)]
fn directory() -> Result<PathBuf> {
    let dir = PathBuf::from(env::var_os("LOCALAPPDATA").context("missing LOCALAPPDATA")?)
        .join("native-dialer");
    ensure!(dir.is_absolute(), "expected absolute LOCALAPPDATA");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}
#[cfg(unix)]
fn directory() -> Result<PathBuf> {
    let root = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|x| PathBuf::from(x).join(".config")))
        .context("missing HOME")?;
    let dir = root.join("native-dialer");
    ensure!(dir.is_absolute(), "use absolute config directory");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    let meta = dir.symlink_metadata()?;
    ensure!(
        meta.is_dir()
            && meta.mode() & 0o077 == 0
            && meta.uid() == fs::metadata("/proc/self")?.uid(),
        "expected private config directory (0700)"
    );
    Ok(dir)
}
fn load(path: &std::path::Path, custom: bool) -> Result<Profile> {
    let meta = path.symlink_metadata().context("run configure first")?;
    ensure!(
        meta.is_file() && meta.len() < 65536,
        "expected regular config under 64 KiB"
    );
    #[cfg(unix)]
    ensure!(meta.mode() & 0o077 == 0, "expected private profile (0600)");
    if custom {
        return config::from_file(&fs::read(path)?);
    }
    let p: Profile = serde_json::from_slice(&fs::read(path)?)
        .map_err(|_| anyhow::anyhow!("invalid profile JSON"))?;
    p.validate()?;
    Ok(p)
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let cmd = args.next().unwrap_or_default();
    let dir = directory()?;
    let mut args = args.peekable();
    let custom = if args.peek().is_some_and(|a| a == "--config") {
        args.next();
        ensure!(
            matches!(
                cmd.as_str(),
                "start" | "restart" | "validate" | "serve" | "dial"
            ),
            "unsupported command for --config"
        );
        Some(PathBuf::from(
            args.next().context("expected --config FILE")?,
        ))
    } else {
        None
    };
    let path = custom.clone().unwrap_or_else(|| dir.join("profile.json"));
    let profile = || load(&path, custom.is_some());
    if custom.is_some() && matches!(cmd.as_str(), "start" | "restart") {
        manager::serve(&dir, profile()?, true).await?;
    }
    match cmd.as_str() {
        "direct" => {
            let desktop = args.next();
            ensure!(
                matches!(desktop.as_deref(), None | Some("--desktop")) && args.next().is_none(),
                "unexpected direct option"
            );
            ani::serve(desktop.is_some()).await?
        }
        "metrics" | "dashboard" => println!(
            "{}",
            manager::request(&dir, if cmd == "dashboard" { b'r' } else { b'm' })
                .await?
                .as_deref()
                .unwrap_or("null")
        ),
        "init" => println!("{}", dir.display()),
        "configure" => {
            let link = match args.next().as_deref() {
                None => None,
                Some("--browser-link") => Some(args.next().context("expected filename")?),
                _ => anyhow::bail!("expected --browser-link FILE"),
            };
            config::configure(&path, link)?;
        }
        "validate" | "serve" => manager::serve(&dir, profile()?, cmd == "validate").await?,
        "start" => manager::start(&dir, custom.as_deref()).await?,
        "stop" | "restart" | "status" => {
            let status = manager::query(&dir, cmd != "status").await?;
            print!("{}", status.as_deref().unwrap_or("Stopped\n"));
            if cmd == "restart" {
                manager::start(&dir, custom.as_deref()).await?;
            }
        }
        "logs" => print!("{}", fs::read_to_string(dir.join("events.log"))?),
        "dial" => {
            let port = args.next().context("expected control port")?.parse()?;
            dialer::run(
                port,
                profile()?,
                tokio::sync::watch::channel(("starting", 0)).0,
            )
            .await?;
        }
        #[cfg(windows)]
        "benchmark" => anyhow::bail!("benchmark requires Linux"),
        #[cfg(unix)]
        "benchmark" => {
            for backend in ["openssl", "rustls"] {
                ensure!(
                    std::process::Command::new("python3")
                        .args(["-I", "-c", include_str!("../tests/loopback.py")])
                        .env("DIALER", env::current_exe()?)
                        .env("BACKEND", backend)
                        .env_remove("INSPECT_HELLO")
                        .env_remove("UNTRUSTED")
                        .env_remove("HOLD_CONNECTIONS")
                        .status()?
                        .success(),
                    "benchmark failed for {backend}"
                );
            }
        }
        _ => println!(
            "native-dialer init | direct | configure [--browser-link FILE] | validate [--config FILE] | start [--config FILE] | stop | restart [--config FILE] | status | logs | dial PORT | benchmark"
        ),
    }
    Ok(())
}

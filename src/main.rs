mod config;
mod dialer;
mod manager;
mod tls;
use anyhow::{Context, Result, ensure};
use config::Profile;
use std::{
    env, fs,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::PathBuf,
};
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
fn load(path: &std::path::Path) -> Result<Profile> {
    let meta = path.symlink_metadata().context("run configure first")?;
    ensure!(
        meta.is_file() && meta.mode() & 0o077 == 0 && meta.len() < 65536,
        "expected private profile (0600)"
    );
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
    let path = dir.join("profile.json");
    match cmd.as_str() {
        "init" => println!("{}", dir.display()),
        "configure" => {
            let link = match args.next().as_deref() {
                None => None,
                Some("--browser-link") => Some(args.next().context("expected filename")?),
                _ => anyhow::bail!("expected --browser-link FILE"),
            };
            config::configure(&path, link)?;
        }
        "validate" | "serve" => manager::serve(&dir, load(&path)?, cmd == "validate").await?,
        "start" => manager::start(&dir).await?,
        "stop" | "restart" | "status" => {
            let status = manager::query(&dir, cmd != "status").await?;
            print!("{}", status.as_deref().unwrap_or("Stopped\n"));
            if cmd == "restart" {
                manager::start(&dir).await?;
            }
        }
        "logs" => print!("{}", fs::read_to_string(dir.join("events.log"))?),
        "dial" => {
            let port = args.next().context("expected control port")?.parse()?;
            dialer::run(
                port,
                load(&path)?,
                tokio::sync::watch::channel(("starting", 0)).0,
            )
            .await?;
        }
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
            "native-dialer init | configure [--browser-link FILE] | validate | start | stop | restart | status | logs | dial PORT | benchmark"
        ),
    }
    Ok(())
}

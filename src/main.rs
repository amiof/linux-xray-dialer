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
    if cmd == "ani-capabilities" {
        let id = args.next();
        ensure!(args.next().is_none(), "expected at most one backend ID");
        println!("{}", ani::backend::inventory(id.as_deref())?);
        return Ok(());
    }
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
    // Reject incompatible manual restarts before stopping the active agent.
    if matches!(cmd.as_str(), "start" | "restart" | "dial") && ani::manual::selected()?.is_some() {
        ani::manual::validate(&profile()?)?;
    }
    #[cfg(unix)]
    let launch = if matches!(cmd.as_str(), "start" | "restart") {
        Some(manager::handoff::Launch::reserve(&dir)?)
    } else {
        None
    };
    #[cfg(unix)]
    let _stop_guard = if cmd == "stop" {
        Some(manager::handoff::cancel(&dir).await?)
    } else {
        None
    };
    if custom.is_some() && matches!(cmd.as_str(), "start" | "restart") {
        manager::serve(
            &dir,
            profile()?,
            true,
            #[cfg(unix)]
            launch.as_ref(),
            #[cfg(unix)]
            false,
        )
        .await?;
    }
    match cmd.as_str() {
        "direct-test" => {
            let host = args.next().context("missing domain")?;
            let method = args.next().context("missing method")?;
            let mut mss = None;
            let mut early = false;
            for arg in args {
                match arg.as_str() {
                    "early" if !early => early = true,
                    _ if mss.is_none() => {
                        let value = arg.parse::<u16>().context("Invalid MSS")?;
                        ensure!(
                            cfg!(target_os = "linux") && (88..=1460).contains(&value),
                            "Invalid MSS"
                        );
                        mss = Some(value);
                    }
                    _ => anyhow::bail!("unexpected argument"),
                }
            }
            println!("{}", ani::probe(&dir, &host, &method, mss, early).await?);
        }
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
        "validate" | "serve" => {
            manager::serve(
                &dir,
                profile()?,
                cmd == "validate",
                #[cfg(unix)]
                None,
                #[cfg(unix)]
                matches!(args.next().as_deref(), Some("--handoff")),
            )
            .await?
        }
        "start" => {
            manager::start(
                &dir,
                custom.as_deref(),
                #[cfg(unix)]
                launch.as_ref().unwrap(),
            )
            .await?
        }
        "stop" | "restart" | "status" => {
            let status = manager::query(&dir, cmd != "status").await?;
            print!("{}", status.as_deref().unwrap_or("Stopped\n"));
            if cmd == "restart" {
                manager::start(
                    &dir,
                    custom.as_deref(),
                    #[cfg(unix)]
                    launch.as_ref().unwrap(),
                )
                .await?;
            }
        }
        "logs" => print!("{}", fs::read_to_string(dir.join("events.log"))?),
        "dial" => {
            let port = args.next().context("expected control port")?.parse()?;
            let mut p = profile()?;
            ani::app_dns::configure(&dir, &mut p, false).await?;
            dialer::run(port, p, tokio::sync::watch::channel(("starting", 0)).0).await?;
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

// Debug-only monotonic markers. Labels never contain peer or profile data.
fn lab_event(_label: &'static str) {
    #[cfg(all(debug_assertions, target_os = "linux"))]
    {
        static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *TRACE.get_or_init(|| std::env::var_os("NATIVE_LAB_TRACE").is_some()) {
            let mut t = libc::timespec {
                tv_sec: 0,
                tv_nsec: 0,
            };
            // SAFETY: clock_gettime writes a single initialized timespec.
            if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) } == 0 {
                eprintln!(
                    "lab-event {_label} {}",
                    t.tv_sec * 1000000 + t.tv_nsec / 1000
                );
            }
        }
    }
}

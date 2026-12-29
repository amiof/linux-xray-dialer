use crate::{Reply, download, err};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::Command,
};

fn available(path: &Path) -> bool {
    let Ok(meta) = path.symlink_metadata() else {
        return false;
    };
    meta.is_file()
        && meta.uid() == 0
        && meta.mode() & 0o022 == 0
        && fs::File::open(path).is_ok()
        && Command::new("getcap").arg(path).output().is_ok_and(|o| {
            o.status.success()
                && String::from_utf8_lossy(&o.stdout)
                    .trim()
                    .ends_with(" cap_net_admin=ep")
        })
}
pub fn existing(core: &str) -> Option<PathBuf> {
    let uid = fs::metadata("/proc/self").ok()?.uid();
    let base = Path::new("/usr/local/libexec/native-dialer");
    [base.join(format!("{core}-{uid}")), base.join(core)]
        .into_iter()
        .find(|p| available(p))
}

pub fn setup(dir: &Path, selected: &str, core: &str) -> Reply {
    if !matches!(core, "xray" | "sing-box") {
        return Err("Unknown TUN core".into());
    }
    if !selected.is_empty() && available(Path::new(selected)) {
        return Ok(json!(selected));
    }
    if let Some(path) = existing(core).filter(|p| selected.is_empty() || p == Path::new(selected)) {
        return Ok(json!(path));
    }
    // Never grant capabilities to a manually supplied executable.
    let tmp = tempfile::tempdir_in(dir).map_err(err)?;
    let release = download::install(tmp.path(), core)?;
    let source = Path::new(release["path"].as_str().ok_or("Missing release path")?);
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(source).map_err(err)?, &mut hash).map_err(err)?;
    let digest = format!("{:x}", hash.finalize());
    // A manually selected build must match the verified release before elevation.
    // The privileged installer checks the stream again before setting capabilities.
    let source = if selected.is_empty() {
        source
    } else {
        let path = Path::new(selected);
        if !path.is_absolute() || !path.is_file() {
            return Err(format!("Select an absolute path to the {core} executable"));
        }
        let mut manual = Sha256::new();
        io::copy(&mut fs::File::open(path).map_err(err)?, &mut manual).map_err(err)?;
        if format!("{:x}", manual.finalize()) != digest {
            return Err(format!(
                "Selected {core} differs from the latest verified release. Use Download latest or select a manually prepared executable with CAP_NET_ADMIN."
            ));
        }
        path
    };
    if let Some(path) = existing(core) {
        let mut installed = Sha256::new();
        io::copy(&mut fs::File::open(&path).map_err(err)?, &mut installed).map_err(err)?;
        if format!("{:x}", installed.finalize()) == digest {
            return Ok(json!(path));
        }
    }
    let authorize = || -> Result<std::process::Output, String> {
        Command::new("/usr/bin/pkexec")
            .env("LC_ALL", "C")
            .args([
                "--disable-internal-agent",
                "/bin/sh",
                "-c",
                include_str!("install-tun.sh"),
                "native-dialer-install-tun",
                &digest,
                core,
            ])
            .stdin(fs::File::open(source).map_err(err)?)
            .output()
            .map_err(|e| format!("pkexec: {e}"))
    };
    let result = with_agent(authorize, core)?;
    if !result.status.success() {
        return Err(format!(
            "TUN setup cancelled or failed. {}",
            String::from_utf8_lossy(&result.stderr).trim()
        ));
    }
    let path = PathBuf::from(String::from_utf8(result.stdout).map_err(err)?.trim());
    if !available(&path) {
        return Err("Could not verify CAP_NET_ADMIN".into());
    }
    Ok(json!(path))
}

fn missing_agent(output: &std::process::Output) -> bool {
    !output.status.success()
        && String::from_utf8_lossy(&output.stderr).contains("No authentication agent found")
}

pub fn with_agent(
    authorize: impl Fn() -> Result<std::process::Output, String>,
    core: &str,
) -> Result<std::process::Output, String> {
    let mut result = authorize()?;
    // Only retry a missing agent. A declined or cancelled prompt is final.
    if missing_agent(&result) {
        let started = Command::new("/usr/bin/systemctl")
            .args(["--user", "start", "plasma-polkit-agent.service"])
            .output()
            .is_ok_and(|o| o.status.success());
        if started {
            std::thread::sleep(std::time::Duration::from_millis(500));
            result = authorize()?;
        }
        if missing_agent(&result) {
            return Err(format!(
                "{core}: No authentication agent found. Start a graphical Polkit agent in your desktop session and retry. On Niri with polkit-kde-agent installed, run systemctl --user start plasma-polkit-agent.service"
            ));
        }
    }
    Ok(result)
}

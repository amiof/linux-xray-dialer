use crate::{Reply, err};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Write},
    path::Path,
    process::{Command, Stdio},
};

pub(crate) fn tool(name: &str) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new(
            Path::new(&std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()))
                .join("System32")
                .join(format!("{name}.exe")),
        );
        cmd.creation_flags(0x08000000);
        cmd
    }
    #[cfg(unix)]
    {
        Command::new(Path::new("/usr/bin").join(name))
    }
}

fn fetch(url: &str, dest: &Path, max: &str) -> Result<(), String> {
    let out = tool("curl")
        .args([
            "-q",
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--proto",
            "=https",
            "--connect-timeout",
            "15",
            "--max-time",
            "180",
            "--retry",
            "1",
            "--max-filesize",
            max,
            "-A",
            "Native-Dialer",
            "-o",
        ])
        .arg(dest)
        .arg(url)
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    Ok(())
}
fn download_asset(
    release: &Value,
    repo: &str,
    tag: &str,
    name: &str,
    folder: &Path,
) -> Result<std::path::PathBuf, String> {
    let asset = release["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["name"] == name))
        .ok_or_else(|| format!("Release does not contain {name}"))?;
    let digest = asset["digest"].as_str().ok_or("Missing SHA-256")?;
    let archive = folder.join(name);
    fetch(
        &format!("https://github.com/{repo}/releases/download/{tag}/{name}"),
        &archive,
        "134217728",
    )?;
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(&archive).map_err(err)?, &mut hash).map_err(err)?;
    if format!("sha256:{:x}", hash.finalize()) != digest {
        return Err("SHA-256 mismatch".into());
    }
    Ok(archive)
}

pub fn update_geo(dir: &Path) -> Reply {
    use crate::geodata;
    let root = dir.join("geodata");
    fs::create_dir_all(&root).map_err(err)?;
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join("update.lock"))
        .map_err(err)?;
    lock.try_lock()
        .map_err(|_| "Geo update already in progress")?;
    let tmp = tempfile::tempdir_in(&root).map_err(err)?;
    let repo = "Chocolate4U/Iran-v2ray-rules";
    let meta = tmp.path().join("release.json");
    fetch(
        &format!("https://api.github.com/repos/{repo}/releases/latest"),
        &meta,
        "4194304",
    )?;
    let release: Value = serde_json::from_slice(&fs::read(&meta).map_err(err)?).map_err(err)?;
    let tag = release["tag_name"].as_str().ok_or("Missing Geo version")?;
    if tag.len() != 12 || !tag.bytes().all(|c| c.is_ascii_digit()) {
        return Err("Invalid Geo release version".into());
    }
    let dest = root.join(tag);
    let mut versions = geodata::installed(dir);
    if let Some(current) = versions.last().filter(|path| **path >= dest) {
        return Ok(json!(current));
    }
    for name in geodata::FILES {
        download_asset(&release, repo, tag, name, tmp.path())?;
    }
    fs::remove_file(meta).map_err(err)?;
    // Publish both verified files together and retain the previous release.
    fs::rename(tmp.path(), &dest).map_err(err)?;
    versions.pop();
    for old in versions {
        for name in geodata::FILES {
            let _ = fs::remove_file(old.join(name));
        }
        let _ = fs::remove_dir(old);
    }
    Ok(json!(dest))
}

pub fn install(dir: &Path, core: &str) -> Reply {
    if !cfg!(target_arch = "x86_64") {
        return Err("Only x64 downloads are supported".into());
    }
    let repo = match core {
        "xray" => "XTLS/Xray-core",
        "sing-box" => "SagerNet/sing-box",
        _ => return Err("Unknown core".into()),
    };
    let tmp = tempfile::tempdir_in(dir).map_err(err)?;
    let meta = tmp.path().join("release.json");
    fetch(
        &format!("https://api.github.com/repos/{repo}/releases/latest"),
        &meta,
        "4194304",
    )?;
    let release: Value = serde_json::from_slice(&fs::read(meta).map_err(err)?).map_err(err)?;
    let tag = release["tag_name"]
        .as_str()
        .ok_or("Missing release version")?;
    let version = tag.strip_prefix('v').ok_or("Invalid version")?;
    if !version
        .split('.')
        .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        || release["prerelease"] != false
        || release["draft"] != false
    {
        return Err("Expected a stable release".into());
    }
    let os = std::env::consts::OS;
    let exe = format!("{core}{}", std::env::consts::EXE_SUFFIX);
    let (name, member) = if core == "xray" {
        (format!("Xray-{os}-64.zip"), exe.clone())
    } else {
        let base = format!("sing-box-{version}-{os}-amd64");
        (
            format!("{base}.{}", if cfg!(windows) { "zip" } else { "tar.gz" }),
            format!("{base}/{exe}"),
        )
    };
    let archive = download_asset(&release, repo, tag, &name, tmp.path())?;
    let folder = dir.join("cores").join(core).join(tag);
    fs::create_dir_all(&folder).map_err(err)?;
    #[cfg(windows)]
    if core == "xray" {
        extract(dir, &archive, "wintun.dll", &folder.join("wintun.dll"))?;
    }
    if core == "xray" {
        for name in ["geoip.dat", "geosite.dat"] {
            extract(dir, &archive, name, &folder.join(name))?;
        }
    }
    let path = folder.join(exe);
    extract(dir, &archive, &member, &path)?;
    Ok(json!({"path":path,"version":tag}))
}
fn extract(dir: &Path, archive: &Path, member: &str, path: &Path) -> Result<(), String> {
    let mut output = tempfile::NamedTempFile::new_in(dir).map_err(err)?;
    let mut cmd = if cfg!(unix) && archive.extension().is_some_and(|ext| ext == "zip") {
        let mut c = tool("unzip");
        c.arg("-p");
        c
    } else {
        let mut c = tool("tar");
        c.arg("-xOf");
        c
    };
    let result = cmd
        .arg(archive)
        .arg(member)
        .stdout(Stdio::from(output.reopen().map_err(err)?))
        .output()
        .map_err(|e| format!("Archive tool: {e}"))?;
    if !result.status.success() || output.as_file().metadata().map_err(err)?.len() == 0 {
        return Err(format!(
            "Extraction failed: {}",
            String::from_utf8_lossy(&result.stderr)
        ));
    }
    output.flush().map_err(err)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        output
            .as_file()
            .set_permissions(fs::Permissions::from_mode(0o700))
            .map_err(err)?;
    }

    if !path.exists() {
        output.persist_noclobber(path).map_err(err)?;
    } else {
        let mut old = Sha256::new();
        let mut new = Sha256::new();
        io::copy(&mut fs::File::open(path).map_err(err)?, &mut old).map_err(err)?;
        io::copy(&mut output.reopen().map_err(err)?, &mut new).map_err(err)?;
        if old.finalize() != new.finalize() {
            return Err("Existing executable differs from release".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "downloads both latest release archives from GitHub"]
    fn release_assets() {
        let dir = tempfile::tempdir().unwrap();
        for core in ["xray", "sing-box"] {
            let v = super::install(dir.path(), core).unwrap();
            let path = v["path"].as_str().unwrap();
            let out = std::process::Command::new(path)
                .arg("version")
                .output()
                .unwrap();
            assert!(out.status.success());
            println!(
                "{}",
                String::from_utf8_lossy(&out.stdout).lines().next().unwrap()
            );
        }
    }
}

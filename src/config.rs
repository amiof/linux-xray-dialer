use crate::tls;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
#[derive(Deserialize, Serialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Proxy,
    Tun,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct Profile {
    pub backend: tls::Backend,
    pub address: String,
    pub host: String,
    pub port: u16,
    pub path: String,
    pub id: String,
    pub encryption: String,
    pub early: u16,
    pub xray: PathBuf,
    pub socks: u16,
    #[serde(default)]
    pub mode: Mode,
    #[serde(default)]
    pub tun_engine: TunEngine,
    #[serde(default)]
    pub sing_box: Option<PathBuf>,
}
#[derive(Deserialize, Serialize, Clone, Copy, Debug, Default, PartialEq)]
pub enum TunEngine {
    #[default]
    #[serde(rename = "sing-box")]
    SingBox,
    #[serde(rename = "xray")]
    Xray,
}
impl Profile {
    pub fn url(&self) -> String {
        let port = if self.port == 443 {
            String::new()
        } else {
            format!(":{}", self.port)
        };
        format!("wss://{}{port}{}", self.host, self.path)
    }
    pub fn validate(&self) -> Result<()> {
        #[cfg(windows)]
        ensure!(
            matches!(self.backend, tls::Backend::Rustls),
            "use rustls on Windows"
        );
        for s in [&self.address, &self.host] {
            ensure!(
                !s.is_empty()
                    && s.len() <= 253
                    && s.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c)),
                "invalid host"
            );
        }
        ensure!(
            self.path.starts_with('/')
                && self.path.len() < 2048
                && self
                    .path
                    .bytes()
                    .all(|c| c.is_ascii_graphic() && !b"?#".contains(&c)),
            "expected plain WS path"
        );
        ensure!(
            self.port > 0
                && self.socks > 0
                && self.early <= 8192
                && uuid::Uuid::parse_str(&self.id).is_ok(),
            "invalid profile"
        );
        Ok(())
    }
}

use anyhow::Context;
use serde_json::json;
use std::{
    env, fs,
    io::{self, Write},
    path::Path,
};
pub fn private(path: &Path) -> Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    Ok(options.write(true).create_new(true).open(path)?)
}
fn ask(prompt: &str) -> Result<String> {
    eprint!("{prompt} ");
    io::stderr().flush()?;
    let mut s = String::new();
    io::stdin().read_line(&mut s)?;
    Ok(s.trim().to_owned())
}
// Profiles configured outside the project may only contain the PATH lookup name.
pub fn resolve_xray(saved: &Path) -> Result<PathBuf> {
    #[cfg(windows)]
    if saved == Path::new("xray") && env::var_os("XRAY").is_none() {
        return Ok("xray.exe".into());
    }
    if saved != Path::new("xray") {
        return Ok(saved.to_owned());
    }
    if let Some(path) = env::var_os("XRAY") {
        return fs::canonicalize(path).context("check XRAY executable path");
    }
    if env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(|dir| {
        dir.join(if cfg!(windows) { "xray.exe" } else { "xray" })
            .is_file()
    }) {
        return Ok(saved.to_owned());
    }
    let exe = env::current_exe()?;
    if let Some(dir) = exe.parent()
        && (dir.ends_with("target/release") || dir.ends_with("target/debug"))
    {
        let sibling = dir.join("../../Xray-linux-64/xray");
        if sibling.is_file() {
            return Ok(fs::canonicalize(sibling)?);
        }
    }
    anyhow::bail!("Xray not found. Set XRAY to the absolute path of the Xray executable")
}

pub fn configure(path: &Path, link: Option<String>) -> Result<()> {
    let xray = if let Some(x) = env::var_os("XRAY") {
        fs::canonicalize(x)?
    } else if cfg!(unix) && Path::new("Xray-linux-64/xray").is_file() {
        fs::canonicalize("Xray-linux-64/xray")?
    } else {
        PathBuf::from("xray")
    };
    let mut p = Profile {
        backend: match env::var("DIALER_TLS").as_deref() {
            Ok("openssl") => tls::Backend::Openssl,
            Ok("rustls") | Err(_) => tls::Backend::Rustls,
            _ => anyhow::bail!("choose openssl or rustls"),
        },
        address: String::new(),
        host: String::new(),
        port: 443,
        path: String::new(),
        id: String::new(),
        encryption: "none".into(),
        early: 0,
        xray,
        mode: Mode::Proxy,
        tun_engine: TunEngine::SingBox,
        sing_box: None,
        socks: env::var("DIALER_SOCKS").unwrap_or("10808".into()).parse()?,
    };
    if let Some(file) = link {
        let input = fs::read_to_string(file)?;
        apply_link(&mut p, &input)?;
    } else {
        p.host = ask("CDN hostname")?;
        p.address = p.host.clone();
        let port = ask("Server port [443]")?;
        if !port.is_empty() {
            p.port = port.parse()?;
        }
        p.id = ask("VLESS UUID")?;
        p.path = ask("WebSocket path [/], optionally ?ed=2048")?;
        if p.path.is_empty() {
            p.path = "/".into();
        }
    }
    finish(&mut p)?;
    serde_json::to_writer(private(path)?, &p)?;
    println!(
        "Profile created. SOCKS5 listening address: 127.0.0.1:{} (no authentication).",
        p.socks
    );
    Ok(())
}
impl Profile {
    pub fn generated(&self) -> serde_json::Value {
        let path = if self.early == 0 {
            self.path.clone()
        } else {
            format!("{}?ed={}", self.path, self.early)
        };
        json!({
            "log": {"loglevel": "none"},
            "inbounds": [{
                "listen": "127.0.0.1", "port": self.socks, "protocol": "socks",
                "settings": {
                    "auth": "noauth", "udp": self.mode == Mode::Tun
                }
            }],
            "outbounds": [{
                "protocol": "vless",
                "settings": {
                    "address": self.address, "port": self.port,
                    "id": self.id, "encryption": self.encryption
                },
                "streamSettings": {
                    "network": "ws", "security": "tls",
                    "tlsSettings": {"serverName": self.host, "alpn": ["http/1.1"]},
                    "wsSettings": {"host": self.host, "path": path}
                }
            }]
        })
    }
}

fn apply_link(p: &mut Profile, input: &str) -> Result<()> {
    let u = url::Url::parse(input.trim()).context("invalid link")?;
    let q: std::collections::HashMap<_, _> = u.query_pairs().collect();
    ensure!(
        u.scheme() == "vless"
            && u.password().is_none()
            && q.get("type").is_some_and(|x| x == "ws")
            && q.get("security").is_some_and(|x| x == "tls"),
        "expected VLESS WS TLS"
    );
    ensure!(
        q.get("flow").is_none_or(|v| v.is_empty()),
        "unsupported flow"
    );
    p.id = u.username().into();
    p.port = u.port().unwrap_or(443);
    p.host = q
        .get("host")
        .or(q.get("sni"))
        .map(|x| x.to_string())
        .unwrap_or_else(|| u.host_str().unwrap_or_default().into());
    p.address = u.host_str().context("missing server address")?.to_owned();
    p.path = q.get("path").map_or("/".into(), |x| x.to_string());
    if let Some(e) = q.get("encryption") {
        p.encryption = e.to_string();
    }
    eprintln!(
        "Browser mode connects to the link address and verifies the WS hostname using system trust. Separate SNI, pin, ECH, fingerprint and masks are not applied."
    );
    Ok(())
}

fn finish(p: &mut Profile) -> Result<()> {
    if let Some((path, n)) = p.path.split_once("?ed=") {
        p.early = n.parse()?;
        p.path = path.into();
    }
    p.validate()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileConfig {
    #[serde(default)]
    mode: Mode,
    #[serde(default)]
    tun_engine: TunEngine,
    #[serde(default)]
    sing_box: Option<PathBuf>,
    xray: PathBuf,
    vless: String,
    socks: u16,
    #[serde(default, rename = "password")]
    _legacy_password: Option<serde::de::IgnoredAny>,
    backend: tls::Backend,
}

pub fn from_file(data: &[u8]) -> Result<Profile> {
    let cfg: FileConfig = serde_json::from_slice(data)
        .map_err(|_| anyhow::anyhow!("invalid config JSON, check config.example.json"))?;
    ensure!(cfg.xray.is_absolute(), "expected absolute Xray path");
    let mut p = Profile {
        xray: cfg.xray,
        backend: cfg.backend,
        socks: cfg.socks,
        mode: cfg.mode,
        tun_engine: cfg.tun_engine,
        sing_box: cfg.sing_box,
        address: String::new(),
        host: String::new(),
        port: 443,
        path: String::new(),
        id: String::new(),
        encryption: "none".into(),
        early: 0,
    };
    apply_link(&mut p, &cfg.vless)?;
    finish(&mut p)?;
    Ok(p)
}

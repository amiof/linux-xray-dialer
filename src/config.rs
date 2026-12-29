#[path = "config_routing.rs"]
mod routing;
use crate::tls;
use anyhow::{Result, ensure};
use routing::Routing;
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
    #[serde(default)]
    pub routing: Routing,
    pub backend: tls::Backend,
    pub address: String,
    pub host: String,
    #[serde(default)]
    pub sni: Option<String>,
    pub port: u16,
    pub path: String,
    pub id: String,
    pub encryption: String,
    pub early: u16,
    pub xray: PathBuf,
    #[serde(default)]
    pub dns: Option<std::net::IpAddr>,
    #[serde(default)]
    pub ipv4_only: bool,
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
    pub fn tls_name(&self) -> &str {
        self.sni.as_deref().unwrap_or(&self.host)
    }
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
        for s in [self.address.as_str(), self.host.as_str(), self.tls_name()] {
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
        self.validate_routes()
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
        sni: None,
        port: 443,
        path: String::new(),
        id: String::new(),
        encryption: "none".into(),
        early: 0,
        xray,
        mode: Mode::Proxy,
        tun_engine: TunEngine::SingBox,
        sing_box: None,
        routing: Routing::default(),
        dns: None,
        ipv4_only: false,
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
        let mut config = json!({
            "log": {"loglevel": "error", "error": "none", "access": ""},
            "inbounds": [{
                "tag":"local-socks", "listen": "127.0.0.1", "port": self.socks, "protocol": "socks",
                "settings": {
                    "auth": "noauth", "udp": self.mode == Mode::Tun
                }
            }],
            "outbounds": [{
                "tag":"vpn", "protocol": "vless",
                "settings": {
                    "address": self.address, "port": self.port,
                    "id": self.id, "encryption": self.encryption
                },
                "streamSettings": {
                    "network": "ws", "security": "tls",
                    "tlsSettings": {"serverName": self.tls_name(), "alpn": ["http/1.1"]},
                    "wsSettings": {"host": self.host, "path": path}
                }
            }]
        });
        if let Some(ip) = self.dns.filter(|ip| {
            !ip.is_loopback() || (self.mode == Mode::Tun && self.tun_engine == TunEngine::Xray)
        }) {
            let resolver = std::net::SocketAddr::new(ip, 53);
            let scheme = if ip.is_loopback() { "tcp+local" } else { "tcp" };
            config["dns"] = json!({"servers":[format!("{scheme}://{resolver}")]});
            config["routing"] = json!({"rules":[
                {"type":"field","inboundTag":["local-socks","native-tun"],"port":53,"outboundTag":"dns-out"}
            ]});
            config["outbounds"].as_array_mut().unwrap().push(json!({
                "tag":"dns-out","protocol":"dns",
                "settings":{"network":"tcp","address":ip,"port":53},
                "streamSettings":{"sockopt":{"dialerProxy":"vpn"}}
            }));
            if ip.is_loopback() {
                config["outbounds"][1]
                    .as_object_mut()
                    .unwrap()
                    .remove("streamSettings");
            }
        }
        self.apply_routes(&mut config);
        config
    }
    pub fn interface(&self) -> &'static str {
        if cfg!(target_os = "linux") && self.dns.is_none() {
            "ndsys0"
        } else {
            "ndtun0"
        }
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
    if q.get("useSni").is_some_and(|v| v == "1") {
        p.sni = q
            .get("sni")
            .filter(|v| !v.is_empty())
            .map(|v| v.to_string());
    }
    p.id = u.username().into();
    p.port = u.port().unwrap_or(443);
    p.host = q
        .get("host")
        .or(q.get("sni").filter(|v| !v.is_empty()))
        .map(|x| x.to_string())
        .unwrap_or_else(|| u.host_str().unwrap_or_default().into());
    p.address = u.host_str().context("missing server address")?.to_owned();
    p.path = q.get("path").map_or("/".into(), |x| x.to_string());
    if let Some(e) = q.get("encryption") {
        p.encryption = e.to_string();
    }
    eprintln!(
        "Browser mode connects to the link address and verifies SNI or the WS hostname using system trust. Pin, ECH, fingerprint and masks are not applied."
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
    dns: Option<std::net::IpAddr>,
    #[serde(default)]
    ipv4_only: bool,
    vless: String,
    socks: u16,
    #[serde(default, rename = "password")]
    _legacy_password: Option<serde::de::IgnoredAny>,
    #[serde(default)]
    routing: Routing,
    backend: tls::Backend,
}

pub fn from_file(data: &[u8]) -> Result<Profile> {
    let cfg: FileConfig = serde_json::from_slice(data)
        .map_err(|_| anyhow::anyhow!("invalid config JSON, check config.example.json"))?;
    ensure!(cfg.xray.is_absolute(), "expected absolute Xray path");
    let mut p = Profile {
        xray: cfg.xray,
        backend: cfg.backend,
        dns: cfg.dns,
        ipv4_only: cfg.ipv4_only,
        socks: cfg.socks,
        mode: cfg.mode,
        tun_engine: cfg.tun_engine,
        sing_box: cfg.sing_box,
        routing: cfg.routing,
        address: String::new(),
        host: String::new(),
        sni: None,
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

#[test]
fn tunnel_dns_uses_default_or_selected_resolver() {
    let mut file: serde_json::Value =
        serde_json::from_str(include_str!("../config.example.json")).unwrap();
    file["xray"] = json!(std::env::current_exe().unwrap());
    file["mode"] = json!("tun");
    file.as_object_mut().unwrap().remove("dns");
    let load = |v: &serde_json::Value| from_file(&serde_json::to_vec(v).unwrap());
    assert!(load(&file).unwrap().generated().get("dns").is_none());
    file["dns"] = json!("127.0.2.1");
    assert!(load(&file).unwrap().generated().get("dns").is_none());
    file["dns"] = json!("9.9.9.9");
    let config = load(&file).unwrap().generated();
    assert_eq!(config["dns"]["servers"][0], "tcp://9.9.9.9:53");
    assert_eq!(
        config["outbounds"][1]["streamSettings"]["sockopt"]["dialerProxy"],
        "vpn"
    );
    file["dns"] = json!("invalid");
    assert!(load(&file).is_err());
}

#[test]
fn separate_sni_preserves_websocket_host() {
    let mut file: serde_json::Value =
        serde_json::from_str(include_str!("../config.example.json")).unwrap();
    file["xray"] = json!(std::env::current_exe().unwrap());
    file["vless"] = json!(format!(
        "{}&host=ws.example&sni=tls.example",
        file["vless"].as_str().unwrap()
    ));
    let p = from_file(&serde_json::to_vec(&file).unwrap()).unwrap();
    assert_eq!(p.tls_name(), "ws.example");
    file["vless"] = json!(format!("{}&useSni=1", file["vless"].as_str().unwrap()));
    let p = from_file(&serde_json::to_vec(&file).unwrap()).unwrap();
    assert_eq!(p.tls_name(), "tls.example");
    assert_eq!(p.url(), "wss://ws.example/ws");
}

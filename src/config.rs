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

#[derive(Deserialize, Serialize, Clone, Copy)]
#[serde(default, deny_unknown_fields)]
pub struct Fragment {
    pub enabled: bool,
    pub size: usize,
    pub interval_ms: u64,
}
impl Default for Fragment {
    fn default() -> Self {
        Self {
            enabled: false,
            size: 64,
            interval_ms: 2,
        }
    }
}

#[derive(Deserialize, Serialize, Clone, Copy)]
#[serde(default, deny_unknown_fields)]
pub struct Mux {
    pub enabled: bool,
    pub concurrency: u16,
    pub xudp_concurrency: u16,
}
impl Default for Mux {
    fn default() -> Self {
        Self {
            enabled: false,
            concurrency: 8,
            xudp_concurrency: 16,
        }
    }
}

#[derive(Deserialize, Serialize, Clone)]
pub struct Profile {
    #[serde(default)]
    pub xhttp: bool,
    #[serde(default)]
    pub ech: String,
    #[serde(default)]
    pub pcs: String,
    #[serde(default)]
    pub fingerprint: String,
    #[serde(skip)]
    pub tls_port: Option<u16>,
    #[serde(default, skip_serializing_if = "serde_json::Map::is_empty")]
    pub xhttp_extra: serde_json::Map<String, serde_json::Value>,
    #[serde(default)]
    pub fragment: Fragment,
    #[serde(default)]
    pub mux: Mux,
    #[serde(default)]
    pub performance: bool,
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
    pub allow_dns_leaks: bool,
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
    pub fn core_tls(&self) -> bool {
        self.xhttp && (!self.ech.is_empty() || !self.pcs.is_empty())
    }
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
        ensure!(
            (8..=16384).contains(&self.fragment.size) && self.fragment.interval_ms <= 50,
            "Fragment size must be 8–16384 bytes and interval 0–50 ms"
        );
        ensure!(
            (1..=128).contains(&self.mux.concurrency)
                && (1..=128).contains(&self.mux.xudp_concurrency),
            "Mux concurrency must be 1–128"
        );
        #[cfg(windows)]
        ensure!(
            matches!(self.backend, tls::Backend::Rustls),
            "use rustls on Windows"
        );
        ensure!(
            !self.xhttp
                || self.pcs.is_empty()
                || self
                    .pcs
                    .split(',')
                    .all(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit())),
            "pcs requires SHA-256 certificate hashes"
        );
        ensure!(
            !self.core_tls() || !self.fragment.enabled,
            "Disable Fragment to use Xray TLS with ECH or pcs"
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
                && self.path.bytes().all(|c| c.is_ascii_graphic() && c != b'#'),
            "transport path must start with / and contain no spaces or # (query parameters are allowed)"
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
        xhttp: false,
        ech: String::new(),
        pcs: String::new(),
        fingerprint: String::new(),
        tls_port: None,
        xhttp_extra: Default::default(),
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
        fragment: Fragment::default(),
        mux: Mux::default(),
        performance: false,
        allow_dns_leaks: false,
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
        if self.xhttp {
            config["outbounds"][0]["streamSettings"] = json!({
                "network":"xhttp","security":"tls",
                "tlsSettings":{"serverName":self.tls_name(),"alpn":["http/1.1"]},
                "xhttpSettings":{"host":self.host,"path":self.path,"mode":"packet-up"}
            });
        }
        if self.xhttp && !self.xhttp_extra.is_empty() {
            config["outbounds"][0]["streamSettings"]["xhttpSettings"]["extra"] =
                json!(self.xhttp_extra);
        }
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
        if self.mux.enabled {
            config["outbounds"][0]["mux"] = json!({
                "enabled": true, "concurrency": self.mux.concurrency,
                "xudpConcurrency": self.mux.xudp_concurrency
            });
        }
        self.apply_routes(&mut config);
        config
    }
    pub fn interface(&self) -> &'static str {
        if cfg!(target_os = "linux") && self.allow_dns_leaks {
            "ndplain0"
        } else if cfg!(target_os = "linux") && self.dns.is_none() {
            "ndsys0"
        } else {
            "ndtun0"
        }
    }
}

fn parse_extra(raw: &str) -> Result<serde_json::Map<String, serde_json::Value>> {
    let raw = raw.trim();
    if raw.is_empty() || raw == "null" {
        return Ok(Default::default());
    }
    // query_pairs already decoded the outer link. Some exporters encode JSON twice.
    let decoded;
    let input = if raw.to_ascii_lowercase().starts_with("%7b") {
        decoded = url::form_urlencoded::parse(raw.as_bytes())
            .next()
            .context("Empty XHTTP extra")?
            .0
            .into_owned();
        &decoded
    } else {
        raw
    };
    let mut extra: serde_json::Map<String, serde_json::Value> = serde_json::from_str(input)
        .map_err(|_| anyhow::anyhow!("XHTTP extra must be a JSON object"))?;
    extra.retain(|_, v| !v.is_null());
    for (key, value) in &extra {
        match key.to_ascii_lowercase().as_str() {
            "downloadsettings" => ensure!(
                value == &json!({}),
                "XHTTP downloadSettings requires a separate download endpoint, unsupported by this Dialer"
            ),
            "extra" => anyhow::bail!("Nested XHTTP extra is unsupported"),
            "headers" => {
                for (name, val) in value
                    .as_object()
                    .context("XHTTP headers must be an object")?
                {
                    ensure!(
                        allowed_header(name)
                            && hyper::header::HeaderName::from_bytes(name.as_bytes()).is_ok()
                            && val
                                .as_str()
                                .is_some_and(|s| hyper::header::HeaderValue::from_str(s).is_ok()),
                        "Invalid or reserved XHTTP header. Set Host in the link."
                    );
                }
            }
            "uplinkhttpmethod" => ensure!(
                matches!(value.as_str(), Some("" | "POST" | "PUT" | "PATCH" | "GET")),
                "Unsupported XHTTP upload method"
            ),
            _ => {}
        }
    }
    extra.retain(|k, _| !k.eq_ignore_ascii_case("downloadSettings"));
    Ok(extra)
}

pub fn allowed_header(name: &str) -> bool {
    !matches!(
        name.to_ascii_lowercase().as_str(),
        "host"
            | "connection"
            | "transfer-encoding"
            | "content-length"
            | "upgrade"
            | "expect"
            | "trailer"
            | "te"
            | "proxy-connection"
    )
}

fn apply_link(p: &mut Profile, input: &str) -> Result<()> {
    let u = url::Url::parse(input.trim()).context("invalid link")?;
    let q: std::collections::HashMap<_, _> = u.query_pairs().collect();
    ensure!(
        u.scheme() == "vless"
            && u.password().is_none()
            && q.get("type")
                .is_some_and(|x| matches!(x.as_ref(), "ws" | "xhttp" | "splithttp"))
            && q.get("security").is_some_and(|x| x == "tls"),
        "expected VLESS WS or XHTTP with TLS"
    );
    ensure!(
        q.get("flow").is_none_or(|v| v.is_empty()),
        "unsupported flow"
    );
    p.xhttp = q["type"] != "ws";
    if p.xhttp {
        ensure!(
            matches!(
                q.get("mode").map(|s| s.as_ref()),
                None | Some("" | "auto" | "packet-up")
            ),
            "XHTTP Browser Dialer supports auto or packet-up only"
        );
        p.xhttp_extra = parse_extra(q.get("extra").map_or("", |v| v.as_ref()))?;
    }
    p.ech = q
        .get("ech")
        .filter(|v| !v.is_empty())
        .or(q.get("echConfigList"))
        .map(|v| v.replace(' ', "+"))
        .unwrap_or_default();
    p.pcs = q
        .get("pcs")
        .map(|v| v.trim().to_owned())
        .unwrap_or_default();
    p.fingerprint = q.get("fp").map(|v| v.to_string()).unwrap_or_default();
    if q.get("useSni").map_or(p.xhttp, |v| v == "1") {
        p.sni = q
            .get("sni")
            .filter(|v| !v.is_empty())
            .map(|v| v.to_string());
    }
    p.id = u.username().into();
    p.port = u.port().unwrap_or(443);
    p.host = q
        .get("host")
        .filter(|s| !s.is_empty())
        .or(q.get("sni").filter(|v| !v.is_empty()))
        .map(|x| x.to_string())
        .unwrap_or_else(|| u.host_str().unwrap_or_default().into());
    p.address = u.host_str().context("missing server address")?.to_owned();
    p.path = q.get("path").map_or("/".into(), |x| x.to_string());
    if let Some(e) = q.get("encryption") {
        p.encryption = e.to_string();
    }
    eprintln!(
        "Browser mode connects to the link address and verifies SNI or the transport hostname using system trust. WS ignores ECH, pcs and fingerprint. XHTTP with ECH or pcs uses Xray TLS."
    );
    Ok(())
}

fn finish(p: &mut Profile) -> Result<()> {
    if !p.xhttp
        && let Some((path, n)) = p.path.split_once("?ed=")
    {
        p.early = n.parse()?;
        p.path = path.into();
    }
    p.validate()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileConfig {
    #[serde(default)]
    fragment: Fragment,
    #[serde(default)]
    mux: Mux,
    #[serde(default)]
    performance: bool,
    #[serde(default)]
    mode: Mode,
    #[serde(default)]
    allow_dns_leaks: bool,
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
        xhttp: false,
        ech: String::new(),
        pcs: String::new(),
        fingerprint: String::new(),
        tls_port: None,
        xhttp_extra: Default::default(),
        fragment: cfg.fragment,
        mux: cfg.mux,
        performance: cfg.performance,
        xray: cfg.xray,
        backend: cfg.backend,
        dns: cfg.dns,
        ipv4_only: cfg.ipv4_only,
        socks: cfg.socks,
        mode: cfg.mode,
        allow_dns_leaks: cfg.allow_dns_leaks,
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
    #[cfg(target_os = "linux")]
    {
        assert_eq!(load(&file).unwrap().interface(), "ndtun0");
        file["allow_dns_leaks"] = json!(true);
        assert_eq!(load(&file).unwrap().interface(), "ndplain0");
        file["dns"] = json!(null);
        assert_eq!(load(&file).unwrap().interface(), "ndplain0");
        file["allow_dns_leaks"] = json!(false);
        assert_eq!(load(&file).unwrap().interface(), "ndsys0");
    }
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

#[test]
fn advanced_profile_defaults_and_validation() {
    let mut file: serde_json::Value =
        serde_json::from_str(include_str!("../config.example.json")).unwrap();
    file["xray"] = json!(std::env::current_exe().unwrap());
    let load = |v: &serde_json::Value| from_file(&serde_json::to_vec(v).unwrap());
    let p = load(&file).unwrap();
    assert!(!p.fragment.enabled);
    assert!(!p.performance);
    file["performance"] = json!(true);
    assert!(p.generated()["outbounds"][0].get("mux").is_none());
    file["fragment"] = json!({"enabled":true});
    file["mux"] = json!({"enabled":true,"concurrency":4});
    let p = load(&file).unwrap();
    assert!(p.performance);
    assert_eq!(p.fragment.size, 64);
    assert_eq!(
        p.generated()["outbounds"][0]["mux"],
        json!({"enabled":true,"concurrency":4,"xudpConcurrency":16})
    );
    file["fragment"]["size"] = json!(0);
    assert!(load(&file).is_err());
}

#[test]
fn transport_path_accepts_query_parameters() {
    let mut file: serde_json::Value =
        serde_json::from_str(include_str!("../config.example.json")).unwrap();
    file["xray"] = json!(std::env::current_exe().unwrap());
    for kind in ["ws", "xhttp"] {
        let link = format!(
            "vless://11111111-1111-4111-8111-111111111111@example.com:443?type={kind}&security=tls&path=%2Fservice%3Fkey%3Dvalue"
        );
        file["vless"] = json!(link);
        let p = from_file(&serde_json::to_vec(&file).unwrap()).unwrap();
        assert_eq!(p.path, "/service?key=value");
        if kind == "xhttp" {
            assert_eq!(
                p.generated()["outbounds"][0]["streamSettings"]["xhttpSettings"]["path"],
                "/service?key=value"
            );
        } else {
            assert_eq!(p.url(), "wss://example.com/service?key=value");
        }
    }
}

#[test]
fn xhttp_extra_round_trip() {
    let mut file: serde_json::Value =
        serde_json::from_str(include_str!("../config.example.json")).unwrap();
    file["xray"] = json!(std::env::current_exe().unwrap());
    let extra = json!({"headers":{"X-Test":"a+b&c=d"},"xmux":{"maxConcurrency":"4-8"},"xPaddingBytes":"100-200","noGRPCHeader":true});
    let mut link = url::Url::parse(
        &file["vless"]
            .as_str()
            .unwrap()
            .replace("type=ws", "type=xhttp"),
    )
    .unwrap();
    link.query_pairs_mut()
        .append_pair("extra", &extra.to_string());
    file["vless"] = json!(link.as_str());
    let p = from_file(&serde_json::to_vec(&file).unwrap()).unwrap();
    assert_eq!(
        p.generated()["outbounds"][0]["streamSettings"]["xhttpSettings"]["extra"],
        extra
    );
    assert!(parse_extra("bad").is_err());
    assert!(parse_extra(r#"{"downloadSettings":{"address":"other.example"}}"#).is_err());
    assert!(parse_extra(r#"{"headers":{"HOST":"other.example"}}"#).is_err());
    assert_eq!(
        parse_extra("%7B%22noSSEHeader%22%3Atrue%7D").unwrap()["noSSEHeader"],
        true
    );
}

#[test]
fn xhttp_ech_pin_and_sni_choice() {
    let mut file: serde_json::Value =
        serde_json::from_str(include_str!("../config.example.json")).unwrap();
    file["xray"] = json!(std::env::current_exe().unwrap());
    let link=file["vless"].as_str().unwrap().replace("type=ws","type=xhttp&host=front.example&sni=tls.example&ech=example.com%2Budp%3A%2F%2F1.1.1.1&fp=firefox");
    for (choice, name) in [(0, "front.example"), (1, "tls.example")] {
        file["vless"] = json!(format!("{link}&useSni={choice}&pcs={}", "ab".repeat(32)));
        let p = from_file(&serde_json::to_vec(&file).unwrap()).unwrap();
        assert_eq!(p.tls_name(), name);
        assert!(p.core_tls());
        assert_eq!(p.ech, "example.com+udp://1.1.1.1");
        assert_eq!(p.fingerprint, "firefox");
    }
    file["vless"] = json!(format!("{link}&pcs=invalid"));
    assert!(from_file(&serde_json::to_vec(&file).unwrap()).is_err());
}

#[test]
fn ws_with_xhttp_tls_parameters_keeps_native_transport() {
    let mut file: serde_json::Value =
        serde_json::from_str(include_str!("../config.example.json")).unwrap();
    file["xray"] = json!(std::env::current_exe().unwrap());
    file["vless"] = json!(format!(
        "{}&host=front.example&sni=tls.example&ech=example.com%2Budp%3A%2F%2F1.1.1.1&pcs={}&fp=firefox",
        file["vless"].as_str().unwrap(),
        "ab".repeat(32)
    ));
    let p = from_file(&serde_json::to_vec(&file).unwrap()).unwrap();
    assert!(!p.core_tls());
    assert_eq!(p.tls_name(), "front.example");
    assert_eq!(
        p.generated()["outbounds"][0]["streamSettings"]["network"],
        "ws"
    );
}

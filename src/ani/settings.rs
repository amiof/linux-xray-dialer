use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io,
    net::{IpAddr, SocketAddr},
    path::Path,
};
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub version: u8,
    #[serde(default)]
    pub recovery: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub recovery_urgent: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery_split_prefix: Option<bool>,
    pub direct: Option<Direct>,
    #[serde(default)]
    pub network: String,
    #[serde(default)]
    pub recovery_dns_fallback: BTreeMap<String, Vec<IpAddr>>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EncryptedDns {
    pub protocol: String,
    pub name: String,
    pub addresses: Vec<IpAddr>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Direct {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp_mss: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encrypted_dns: Option<EncryptedDns>,
    pub socks5: Option<SocketAddr>,
    pub http_connect: Option<SocketAddr>,
    pub system_dns: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub all_domains: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub split_hello: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub multi_record: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record_size: Option<u16>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub urgent_sni: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub oob_split_prefix: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split_prefix: Option<bool>,
    pub hosts: BTreeMap<String, Vec<IpAddr>>,
}
pub fn valid(host: &str) -> bool {
    host.parse::<IpAddr>().is_ok()
        || (host.len() <= 253
            && host.split('.').all(|s| {
                (1..=63).contains(&s.len())
                    && !s.starts_with('-')
                    && !s.ends_with('-')
                    && s.bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            }))
}

pub fn read(dir: &Path) -> Result<Option<Settings>> {
    let file = dir.join("ani.json");
    let meta = match file.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        m => m?,
    };
    ensure!(meta.is_file() && meta.len() <= 65536, "invalid ani.json");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        ensure!(
            meta.permissions().mode() & 0o077 == 0,
            "ani.json requires mode 0600"
        );
    }

    let bytes = std::fs::read(file)?;
    Ok(Some(parse(&bytes)?))
}
pub fn parse(bytes: &[u8]) -> Result<Settings> {
    ensure!(bytes.len() <= 65536, "ANI settings exceed 64 KiB");
    let settings: Settings = serde_json::from_slice(bytes).context("invalid ani.json")?;
    ensure!(
        settings.version == 1 && settings.network.len() <= 64,
        "unsupported ANI version or network"
    );
    ensure!(
        settings
            .recovery_dns_fallback
            .iter()
            .all(|(host, ips)| valid(host) && (1..=8).contains(&ips.len())),
        "invalid recovery DNS fallback"
    );
    ensure!(
        !settings.recovery_urgent || cfg!(target_os = "linux"),
        "urgent recovery requires Linux"
    );
    if let Some(d) = &settings.direct {
        ensure!(
            !d.multi_record || d.split_hello,
            "multi_record requires split_hello"
        );
        if let Some(size) = d.record_size {
            ensure!(
                d.multi_record && (1..=4096).contains(&size),
                "record_size requires multi_record and 1–4096 bytes"
            );
        }
        if let Some(mss) = d.tcp_mss {
            ensure!(cfg!(target_os = "linux"), "Direct TCP MSS requires Linux");
            ensure!(
                (88..=1460).contains(&mss),
                "Direct TCP MSS must be 88–1460 bytes"
            );
        }
        ensure!(
            !d.urgent_sni || (cfg!(target_os = "linux") && !d.split_hello),
            "urgent SNI requires Linux and record splitting off"
        );
        ensure!(
            !d.oob_split_prefix || d.urgent_sni,
            "oob_split_prefix requires urgent_sni"
        );
        if let Some(dns) = &d.encrypted_dns {
            ensure!(
                !d.system_dns
                    && matches!(dns.protocol.as_str(), "doh" | "dot")
                    && valid(&dns.name)
                    && dns.name.parse::<IpAddr>().is_err()
                    && (1..=4).contains(&dns.addresses.len()),
                "invalid encrypted DNS settings"
            );
        }
        let resolves = d.system_dns || d.encrypted_dns.is_some();
        ensure!(
            d.socks5 != d.http_connect
                && [d.socks5, d.http_connect]
                    .into_iter()
                    .flatten()
                    .all(|a| a.ip().is_loopback() && a.port() >= 1024),
            "use distinct loopback ports >=1024"
        );
        ensure!(
            (if d.all_domains {
                resolves
            } else {
                !d.hosts.is_empty()
            }) && d.hosts.iter().all(|(h, ips)| valid(h)
                && ips.len() <= 8
                && (!ips.is_empty() || resolves || h.parse::<IpAddr>().is_ok())),
            "invalid direct hosts or DNS policy"
        );
    }
    Ok(settings)
}

// Stored separately so changing the resolver never rewrites a profile or ANI.
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AppDns {
    pub name: String,
    pub addresses: Vec<IpAddr>,
    pub path: String,
    pub split: bool,
}
impl AppDns {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            valid(&self.name) && self.name.contains('.') && self.name.parse::<IpAddr>().is_err(),
            "Expected a TLS hostname"
        );
        ensure!(
            (1..=4).contains(&self.addresses.len())
                && self
                    .addresses
                    .iter()
                    .all(|ip| !ip.is_unspecified() && !ip.is_multicast()),
            "Expected 1–4 DNS server IPs"
        );
        ensure!(
            self.path.starts_with('/')
                && !self.path.starts_with("//")
                && self.path.len() <= 256
                && self
                    .path
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"/_.-~".contains(&b)),
            "Expected an HTTPS path such as /dns-query"
        );
        Ok(())
    }
}
pub fn app_dns(dir: &Path) -> Result<Option<AppDns>> {
    let file = dir.join("app-dns.json");
    let meta = match file.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        r => r?,
    };
    ensure!(meta.is_file() && meta.len() <= 4096, "invalid app DNS file");
    let dns: Option<AppDns> = serde_json::from_slice(&std::fs::read(file)?)?;
    if let Some(d) = &dns {
        d.validate()?
    }
    Ok(dns)
}

#[cfg(test)]
#[test]
fn direct_mss_is_optional_and_bounded() {
    let base = serde_json::json!({"version":1,"direct":{"system_dns":false,"hosts":{"localhost":["127.0.0.1"]},"socks5":"127.0.0.1:10809"}});
    let old = parse(base.to_string().as_bytes()).unwrap();
    assert!(
        serde_json::to_value(old).unwrap()["direct"]
            .get("tcp_mss")
            .is_none()
    );
    for n in [0, 87, 88, 96, 1460, 1461] {
        let mut value = base.clone();
        value["direct"]["tcp_mss"] = serde_json::json!(n);
        assert_eq!(
            parse(value.to_string().as_bytes()).is_ok(),
            cfg!(target_os = "linux") && (88..=1460).contains(&n)
        );
    }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn oob_prefix_is_opt_in_and_requires_urgent() {
    let mut config = serde_json::json!({"version":1,"direct":{"system_dns":true,"hosts":{},"all_domains":true,"urgent_sni":true,"socks5":"127.0.0.1:10809"}});
    let read = |v: &serde_json::Value| parse(v.to_string().as_bytes());
    assert!(!read(&config).unwrap().direct.unwrap().oob_split_prefix);
    config["direct"]["oob_split_prefix"] = true.into();
    assert!(read(&config).unwrap().direct.unwrap().oob_split_prefix);
    config["direct"]["urgent_sni"] = false.into();
    assert!(read(&config).is_err());
}

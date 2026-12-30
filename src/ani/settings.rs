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
    pub encrypted_dns: Option<EncryptedDns>,
    pub socks5: Option<SocketAddr>,
    pub http_connect: Option<SocketAddr>,
    pub system_dns: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub all_domains: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub split_hello: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub urgent_sni: bool,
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
            !d.urgent_sni || (cfg!(target_os = "linux") && !d.split_hello),
            "urgent SNI requires Linux and record splitting off"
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

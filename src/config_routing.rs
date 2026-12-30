use super::{Mode, Profile, TunEngine};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{net::IpAddr, path::PathBuf};

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Routing {
    pub assets: Option<PathBuf>,
    pub interface: String,
    rules: Vec<Rule>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    kind: String,
    action: String,
    values: Vec<String>,
}

fn valid_network(value: &str) -> bool {
    let (addr, prefix) = value
        .split_once('/')
        .map_or((value, None), |(a, p)| (a, Some(p)));
    addr.parse::<IpAddr>().is_ok_and(|ip| {
        prefix.is_none_or(|p| {
            p.parse::<u8>()
                .is_ok_and(|n| n <= if ip.is_ipv4() { 32 } else { 128 })
        })
    })
}

#[cfg(unix)]
fn default_interface() -> Option<String> {
    let ip = ["/usr/bin/ip", "/usr/sbin/ip", "/sbin/ip"]
        .into_iter()
        .find(|p| std::path::Path::new(p).is_file())?;
    ["-4", "-6"].into_iter().find_map(|family| {
        let out = std::process::Command::new(ip)
            .args(["-j", family, "route", "show", "default"])
            .output()
            .ok()?;
        let routes: Vec<Value> = serde_json::from_slice(&out.stdout).ok()?;
        routes
            .iter()
            .filter(|r| {
                r["dev"]
                    .as_str()
                    .is_some_and(|s| !matches!(s, "lo" | "ndtun0" | "ndsys0" | "ndplain0"))
                    && !r["flags"]
                        .as_array()
                        .is_some_and(|flags| flags.iter().any(|f| f == "linkdown"))
            })
            .min_by_key(|r| r["metric"].as_u64().unwrap_or(0))?["dev"]
            .as_str()
            .map(str::to_owned)
    })
}

#[cfg(windows)]
fn default_interface() -> Option<String> {
    use std::os::windows::process::CommandExt;
    let exe = PathBuf::from(std::env::var_os("SystemRoot")?)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let out = std::process::Command::new(exe).creation_flags(0x08000000)
        .args(["-NoProfile", "-NonInteractive", "-Command", r#"[Console]::OutputEncoding=[Text.Encoding]::UTF8; Get-NetRoute -DestinationPrefix '0.0.0.0/0','::/0' -PolicyStore ActiveStore | Where-Object { $_.InterfaceAlias -notin 'ndtun0','ndsys0' -and $_.State -eq 'Alive' } | Sort-Object @{Expression={ $_.AddressFamily -ne 'IPv4' }},@{Expression={ $_.RouteMetric + $_.InterfaceMetric }} | Select-Object -First 1 -ExpandProperty InterfaceAlias"#]).output().ok()?;
    let name = String::from_utf8(out.stdout).ok()?;
    (out.status.success() && !name.trim().is_empty()).then(|| name.trim().to_owned())
}

impl Profile {
    pub(super) fn validate_routes(&self) -> Result<()> {
        let routes = &self.routing;
        if let Some(dir) = &routes.assets {
            ensure!(
                dir.is_absolute() && dir.is_dir(),
                "Expected an absolute Geo data directory"
            );
        }
        for (index, rule) in routes.rules.iter().enumerate() {
            if rule.kind == "process" {
                ensure!(
                    self.mode != Mode::Tun || self.tun_engine == TunEngine::Xray,
                    "Application rules require the Xray engine in TUN mode"
                );
                ensure!(
                    rule.action != "block",
                    "Choose VPN or Direct for applications"
                );
            }
            ensure!(
                matches!(rule.action.as_str(), "direct" | "block" | "vpn")
                    && !rule.values.is_empty()
                    && rule.values.iter().all(|v| {
                        !v.is_empty()
                            && match rule.kind.as_str() {
                                "ip" => valid_network(v),
                                "process" => {
                                    !v.trim().is_empty()
                                        && !v.ends_with(['/', '\\'])
                                        && !v.chars().any(char::is_control)
                                }
                                "domain" => {
                                    v.len() <= 253
                                        && v.split('.').all(|label| {
                                            !label.is_empty()
                                                && label.len() <= 63
                                                && label.bytes().all(|c| {
                                                    c.is_ascii_alphanumeric() || b"-_".contains(&c)
                                                })
                                        })
                                }
                                "geosite" | "geoip" => v
                                    .bytes()
                                    .all(|c| c.is_ascii_alphanumeric() || b"-_@!".contains(&c)),
                                _ => false,
                            }
                    }),
                "Invalid routing rule {}",
                index + 1
            );
        }
        Ok(())
    }

    pub fn select_uplink(&mut self) -> Result<()> {
        if self.mode == Mode::Tun && self.routing.rules.iter().any(|r| r.action == "direct") {
            self.routing.interface = default_interface().ok_or_else(|| {
                anyhow::anyhow!("No active default network interface for direct TUN traffic")
            })?;
        }
        Ok(())
    }

    pub(super) fn apply_routes(&self, config: &mut Value) {
        let routes = &self.routing;
        if routes.rules.is_empty() {
            return;
        }
        let mut direct = json!({"tag":"direct","protocol":"freedom"});
        if self.mode == Mode::Tun && routes.rules.iter().any(|r| r.action == "direct") {
            direct["streamSettings"] = json!({"sockopt":{"interface":routes.interface}});
        }
        config["outbounds"]
            .as_array_mut()
            .unwrap()
            .extend([direct, json!({"tag":"block","protocol":"blackhole"})]);
        // Keep the existing DNS interception rule ahead of user rules.
        if config["routing"].is_null() {
            config["routing"] = json!({"rules":[]});
        }
        let rules = config["routing"]["rules"].as_array_mut().unwrap();
        for rule in &routes.rules {
            let field = match rule.kind.as_str() {
                "process" => "process",
                "ip" | "geoip" => "ip",
                _ => "domain",
            };
            let values: Vec<_> = rule
                .values
                .iter()
                .map(|v| {
                    if matches!(rule.kind.as_str(), "ip" | "process") {
                        v.clone()
                    } else {
                        format!("{}:{v}", rule.kind)
                    }
                })
                .collect();
            rules.push(json!({"type":"field","outboundTag":rule.action,(field):values}));
        }
        if routes
            .rules
            .iter()
            .any(|r| matches!(r.kind.as_str(), "ip" | "geoip"))
        {
            config["routing"]["domainStrategy"] = json!("IPOnDemand");
        }
        for inbound in config["inbounds"].as_array_mut().unwrap() {
            inbound["sniffing"] =
                json!({"enabled":true,"destOverride":["http","tls","quic"],"routeOnly":true});
        }
    }
}

#[test]
fn routes_follow_dns_and_preserve_priority() {
    let mut file: Value = serde_json::from_str(include_str!("../config.example.json")).unwrap();
    file["xray"] = json!(std::env::current_exe().unwrap());
    file["dns"] = json!("9.9.9.9");
    file["routing"] = json!({"rules":[
        {"kind":"domain","values":["example.org"],"action":"block"},
        {"kind":"geosite","values":["google"],"action":"direct"},
        {"kind":"geoip","values":["ir"],"action":"vpn"},
        {"kind":"ip","values":["10.0.0.0/8"],"action":"direct"}
    ]});
    let load = |v: &Value| super::from_file(&serde_json::to_vec(v).unwrap());
    let cfg = load(&file).unwrap().generated();
    let rules = &cfg["routing"]["rules"];
    assert_eq!(cfg["outbounds"][0]["tag"], "vpn");
    assert_eq!(rules[0]["outboundTag"], "dns-out");
    assert_eq!(rules[1]["domain"][0], "domain:example.org");
    assert_eq!(rules[1]["outboundTag"], "block");
    assert_eq!(rules[2]["domain"][0], "geosite:google");
    assert_eq!(rules[3]["ip"][0], "geoip:ir");
    assert_eq!(rules[4]["ip"][0], "10.0.0.0/8");
    file["routing"]["rules"][3]["values"][0] = json!("10.0.0.0/33");
    assert!(load(&file).is_err());
}

#[test]
fn application_routes_preserve_paths_and_require_original_process() {
    let mut file: Value = serde_json::from_str(include_str!("../config.example.json")).unwrap();
    file["xray"] = json!(std::env::current_exe().unwrap());
    file["routing"] = json!({"rules":[
        {"kind":"process","values":["/opt/My App/app"],"action":"direct"},
        {"kind":"process","values":["firefox"],"action":"vpn"}
    ]});
    let load = |v: &Value| super::from_file(&serde_json::to_vec(v).unwrap());
    let cfg = load(&file).unwrap().generated();
    let rules = &cfg["routing"]["rules"];
    assert_eq!(rules[0]["process"][0], "/opt/My App/app");
    assert_eq!(rules[0]["outboundTag"], "direct");
    assert_eq!(rules[1]["process"][0], "firefox");
    assert_eq!(rules[1]["outboundTag"], "vpn");
    file["mode"] = json!("tun");
    assert!(load(&file).is_err());
    file["tun_engine"] = json!("xray");
    assert!(load(&file).is_ok());
    file["routing"]["rules"][0]["values"][0] = json!("self/");
    assert!(load(&file).is_err());
}

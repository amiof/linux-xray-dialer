use super::{Remove, process};
use crate::{
    Profile,
    config::{self, Mode, TunEngine},
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Child,
    time::timeout,
};

pub struct Plan {
    exe: PathBuf,
    file: Remove,
}
pub struct Tunnel {
    child: Child,
    reader: Option<tokio::task::JoinHandle<()>>,
    #[cfg(windows)]
    _job: std::os::windows::io::OwnedHandle,
}

#[cfg(unix)]
pub fn dns_service(p: &Profile) -> &'static str {
    if p.interface() == "ndsys0" {
        "native-dialer-system-dns.service"
    } else {
        "native-dialer-dns.service"
    }
}

pub async fn prepare(
    p: &mut Profile,
    dir: &Path,
    generated: &mut serde_json::Value,
    check: bool,
    probe: &mut super::Probe,
) -> Result<Option<Plan>> {
    if p.mode == Mode::Proxy {
        return Ok(None);
    }
    #[cfg(unix)]
    if !check && !p.allow_dns_leaks {
        ensure!(
            Path::new("/etc/systemd/system")
                .join(dns_service(p))
                .is_file(),
            "Install Linux TUN DNS protection in Settings first"
        );
    }
    let native = p.tun_engine == TunEngine::Xray;
    let exe = if native {
        p.xray.clone()
    } else {
        p.sing_box
            .as_ref()
            .filter(|x| x.is_absolute() && x.is_file())
            .context("TUN requires an absolute sing_box executable path")?
            .clone()
    };
    #[cfg(unix)]
    check_network_access(&exe)?;
    #[cfg(windows)]
    if !check {
        #[link(name = "shell32")]
        unsafe extern "system" {
            fn IsUserAnAdmin() -> i32;
        }
        ensure!(
            unsafe { IsUserAnAdmin() } != 0,
            "TUN requires Run as administrator"
        );
    }
    // Pin the transport to the same IP excluded from routing, even after DNS changes.
    let endpoint = timeout(
        Duration::from_secs(5),
        tokio::net::lookup_host((p.address.as_str(), p.port)),
    )
    .await??
    .next()
    .context("Cannot resolve VLESS endpoint")?
    .ip();
    p.address = endpoint.to_string();
    generated["outbounds"][0]["settings"]["address"] = json!(endpoint);
    if native {
        #[cfg(windows)]
        ensure!(
            exe.with_file_name("wintun.dll").is_file(),
            "Place wintun.dll beside xray.exe or download Xray again"
        );
        let mut settings = json!({"name":p.interface(),"mtu":1500,
            "gateway":["172.29.254.1/30","fdfe:dcba:9876::1/126"],
            "autoSystemRoutingTable":routes(endpoint)});
        if cfg!(windows) && p.dns.is_some() {
            settings["dns"] = json!([p.dns]);
        }
        let mut inbound = json!({"protocol":"tun","tag":"native-tun","settings":settings});
        if let Some(sniffing) = generated["inbounds"][0].get("sniffing") {
            inbound["sniffing"] = sniffing.clone();
        }
        generated["inbounds"]
            .as_array_mut()
            .context("missing inbounds")?
            .push(inbound);
        return Ok(None);
    }
    let version = timeout(
        Duration::from_secs(3),
        probe.output(process(&exe).arg("version")),
    )
    .await??;
    let version = String::from_utf8_lossy(&version.stdout);
    let minor = version
        .strip_prefix("sing-box version 1.")
        .and_then(|v| v.split('.').next()?.parse::<u32>().ok())
        .context("Expected sing-box 1.x")?;
    ensure!(minor >= 11, "Use sing-box 1.11 or newer");
    let bypass = format!("{endpoint}/{}", if endpoint.is_ipv4() { 32 } else { 128 });
    let mut cfg = json!({
    "log":{"level":"info","timestamp":false},
    "inbounds":[{"type":"tun","interface_name":p.interface(),"address":["172.29.254.1/30","fdfe:dcba:9876::1/126"],
    "auto_route":true,"strict_route":true,"stack":"gvisor","route_exclude_address":[bypass]}],
    "outbounds":[{"type":"socks","tag":"proxy","server":"127.0.0.1","server_port":p.socks,"version":"5"}],
    "route":{"final":"proxy"}
    });
    if let Some(ip) = p.dns {
        let mut server = if minor == 11 {
            json!({"address":format!("tcp://{}",std::net::SocketAddr::new(ip,53))})
        } else {
            json!({"type":"tcp","server":ip})
        };
        if !ip.is_loopback() {
            server["detour"] = json!("proxy");
        } else if minor == 11 {
            cfg["outbounds"]
                .as_array_mut()
                .unwrap()
                .push(json!({"type":"direct","tag":"local"}));
            server["detour"] = json!("local");
        }
        cfg["dns"] = json!({"servers":[server]});
        cfg["route"]["rules"] = json!([{"port":53,"action":"hijack-dns"}]);
        if p.ipv4_only {
            cfg["dns"]["strategy"] = json!("ipv4_only");
        }
    }
    if p.ipv4_only && p.dns.is_none() {
        // System DNS can return AAAA records. Reject IPv6 promptly so clients retry IPv4.
        cfg["route"]["rules"] = json!([{"ip_version":6,"action":"reject"}]);
    }
    if minor >= 14 && (cfg!(target_os = "linux") || p.dns.is_none()) {
        cfg["inbounds"][0]["dns_mode"] = json!("disabled");
    }
    let path = dir.join(format!("tun-{}.json", uuid::Uuid::new_v4()));
    let out = config::private(&path)?;
    let file = Remove::owned(path)?;
    serde_json::to_writer(out, &cfg)?;
    let result = timeout(
        Duration::from_secs(4),
        probe.output(process(&exe).arg("check").arg("-c").arg(&file.0)),
    )
    .await??;
    ensure!(
        result.status.success(),
        "sing-box check failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    Ok(Some(Plan { exe, file }))
}
impl Plan {
    pub async fn start(self, slot: &mut Option<Tunnel>) -> Result<()> {
        Self::launch(
            process(&self.exe).args(["run", "-c"]).arg(&self.file.0),
            slot,
        )
        .await
    }
    async fn launch(
        command: &mut tokio::process::Command,
        slot: &mut Option<Tunnel>,
    ) -> Result<()> {
        let child = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        #[cfg(windows)]
        let _job = super::windows::supervise(&child)?;
        let tunnel = slot.insert(Tunnel {
            child,
            reader: None,
            #[cfg(windows)]
            _job,
        });
        let mut lines =
            BufReader::new(tunnel.child.stderr.take().context("Missing TUN log")?).lines();
        timeout(Duration::from_secs(8), async {
            while let Some(line) = lines.next_line().await? {
                if line.contains("sing-box started") {
                    return Ok(());
                }
                if line.contains("FATAL") {
                    bail!("{line}")
                }
            }
            bail!("TUN failed to start. Check network privileges and sing-box logs")
        })
        .await
        .context("TUN startup timeout")??;
        tunnel.reader = Some(tokio::spawn(async move {
            while let Ok(Some(_)) = lines.next_line().await {}
        }));
        Ok(())
    }
}
pub async fn wait(t: &mut Option<Tunnel>) {
    if let Some(t) = t {
        let _ = t.child.wait().await;
    } else {
        std::future::pending::<()>().await
    }
}
impl Tunnel {
    pub async fn stop(mut self) -> Result<()> {
        super::reap(&mut self.child, Duration::from_secs(1)).await;
        if let Some(reader) = self.reader.take() {
            reader.abort();
            if let Err(e) = reader.await
                && !e.is_cancelled()
            {
                return Err(e.into());
            }
        }
        Ok(())
    }
}

#[cfg(unix)]
fn check_network_access(exe: &Path) -> Result<()> {
    use std::os::unix::ffi::OsStrExt;
    // For non-root launches the helper needs the effective file capability.
    if unsafe { libc::geteuid() } == 0 {
        return Ok(());
    }
    let path = std::ffi::CString::new(exe.as_os_str().as_bytes())?;
    let mut data = [0u8; 24];
    let size = unsafe {
        libc::getxattr(
            path.as_ptr(),
            c"security.capability".as_ptr(),
            data.as_mut_ptr().cast(),
            data.len(),
        )
    };
    ensure!(
        size >= 12 && data[0] & 1 != 0 && data[5] & 16 != 0,
        "TUN requires the selected TUN executable with CAP_NET_ADMIN (see README)"
    );
    Ok(())
}

// Each sibling prefix on the path to the endpoint covers all addresses
// diverging at that bit. The dialer itself runs outside Xray.
fn routes(endpoint: std::net::IpAddr) -> Vec<String> {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    let (bits, addr, other) = match endpoint {
        IpAddr::V4(a) => (32, u32::from(a) as u128, "::/0"),
        IpAddr::V6(a) => (128, u128::from(a), "0.0.0.0/0"),
    };
    let mut list = vec![other.to_string()];
    for prefix in 1..=bits {
        let shift = bits - prefix;
        let net = ((addr >> shift) ^ 1) << shift;
        let ip = if bits == 32 {
            IpAddr::V4(Ipv4Addr::from(net as u32))
        } else {
            IpAddr::V6(Ipv6Addr::from(net))
        };
        list.push(format!("{ip}/{prefix}"));
    }
    list
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    fn fake_helper() {
        if let Ok(mode) = std::env::var("DIALER_UNIT_HELPER") {
            eprintln!("{mode}");
            std::thread::park();
        }
    }
    #[tokio::test]
    async fn fake_tunnel_success_and_failure_reap() {
        for (mode, ok) in [("FATAL", false), ("sing-box started", true)] {
            let mut slot = None;
            let mut command = process(&std::env::current_exe().unwrap());
            command
                .args(["--exact", "manager::tun::tests::fake_helper", "--nocapture"])
                .env("DIALER_UNIT_HELPER", mode);
            assert_eq!(Plan::launch(&mut command, &mut slot).await.is_ok(), ok);
            let tunnel = slot.unwrap();
            let pid = tunnel.child.id().unwrap();
            tunnel.stop().await.unwrap();
            assert!(!Path::new(&format!("/proc/{pid}")).exists());
        }
    }
}

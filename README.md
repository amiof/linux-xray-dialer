# Native Dialer for Linux and Windows

Rust CLI for VLESS over WebSocket or XHTTP with TLS through a CDN on Linux and Windows. No browser is required. The generated Xray configuration uses the newer flat VLESS outbound format. Configuration validation and local startup were checked with Xray 26.12.22. WebSocket is deprecated by Xray, so test your Xray version before upgrading.

XHTTP links use the same local Xray Browser Dialer channel. Use `type=xhttp&security=tls&mode=packet-up`. Omitted mode and `auto` select packet-up. The dialer connects to the link address, verifies the explicit SNI (falling back to Host), and streams GET downloads and separate POST uploads over HTTP/1.1. Each request opens a fresh TLS connection. URL-encoded JSON in `extra` is forwarded to Xray, including padding, headers, packet sizing and XMUX options. The installed core determines which options it recognizes. XMUX does not pool the dialer’s HTTP/1.1 connections. Separate download endpoints, stream modes and REALITY are unsupported.

## Adaptive Network Intelligence on Linux

On Linux, enable **Automatic Xray recovery** in Settings → ANI and select **Use OOB for Xray** in the Xray method list (`recovery_urgent` in ani.json). Reconnect Xray to apply changes. With Fragment off, a TLS reset or timeout triggers one retry using TCP urgent data at SNI, subject to ANI cooldown. The first attempt stays unchanged. Direct has a separate method list.

See the [phase two audit and measurements](docs/adaptive-network/phase-two.md). In Settings → ANI, Linux users can select **Linux TCP urgent data at SNI (OOB)** instead of TLS record splitting. Stop Direct before changing modes and start it again. The file option is `direct.urgent_sni`. It defaults off and requires `split_hello` false. It can fail with peers that deliver urgent data inline. Disable it if a site regresses. The Direct proxy remains TCP-only.

ANI is optional. Build with current stable Rust and the existing OpenSSL development prerequisites. The only new direct dependency is httparse, already in the lockfile through Hyper. It parses bounded CONNECT headers without consuming tunnel data.

```sh
cargo build --locked --release
bin=target/release/native-dialer
dir="$("$bin" init)"
```

**Multi-record TLS (native Xray on Linux).** Enable Automatic Xray recovery, choose Multi-record TLS in the Xray list and set 1–4096 bytes (default 32). Restart Xray to apply. This manual choice lasts for the desktop session and is independent of Direct. CLI example: `ANI_METHOD=multi-record:16 native-dialer start --config /path/to/config.json`. Requires native TLS proxy mode with Fragment and recovery OOB off. A missing complete ClientHello in the initial 8 KiB write fails explicitly.

**Multi-record TLS (Direct).** Select Multi-record TLS in Settings → ANI, save and start Direct. For CLI set `"split_hello": true, "multi_record": true` in `direct` and leave `ANI_METHOD` unset. The proxy reframes a complete single-record ClientHello within its 8 KiB buffer into TLS records with a configurable payload size. Set the UI field or use `"record_size": 8` inside `direct`. The accepted range is 1–4096 whole bytes, default 32. Larger values than the handshake leave it in a single record. Small records add overhead. It preserves the handshake and subsequent records. TCP packet boundaries are not guaranteed. Remove `record_size` and `multi_record` to restore the original split or before using older builds.

**Standalone ECH check.** Run `python3 tests/ech_probe.py --http-port 8080 www.youtube.com web.whatsapp.com` with a local HTTP CONNECT proxy. Omit the port for a direct test. This diagnostic sends HTTPS DNS queries to Cloudflare via curl and uses an ECH-capable OpenSSL s_client for advertised configurations. Only ECH_VERIFIED confirms acceptance with certificate verification. NO_ECH_IN_ANSWER describes this DNS response only. This does not enable ECH for browsers or Xray.

**Experimental Linux Direct TCP MSS.** In Settings → ANI enter 96 in TCP MSS, choose ANI default to test it alone or select a Direct method to combine, save and start Direct. Leave the field blank to restore the system default. For CLI use, set `"tcp_mss": 96` inside `direct` in ani.json before running `native-dialer direct`. Remove the key before using an older build. Accepted range 88–1460 bytes. This affects outgoing Direct TCP connections only, including non-TLS connections. Small values can slow transfers. Actual segment sizes depend on the network and kernel.

**Desktop controls.** Open Settings → ANI. Automatic Xray recovery saves immediately for all profiles. Restart an active connection to apply the change. To use Direct Access, enter one trusted host per line followed by optional space-separated IPs. Enable system DNS for unpinned names. Choose one Direct method and click **Save** to validate the settings without launching a proxy. Use **Start Direct** and **Stop Direct** next to the Xray controls on the main screen. No VLESS link is required. The header identifies active services. **Logs → Direct** shows the latest 120 worker output lines and lifecycle messages in memory. Closing the application stops the proxy it launched and leaves its settings saved.

### Manual DPI methods

On Linux, Settings → ANI provides separate method selectors for Direct and Xray. The manual SNI selection lasts until the desktop application closes and takes effect when the corresponding connection starts or restarts. The default leaves existing ANI behavior in place. `sni-record` splits the first TLS record inside the SNI hostname. `sni-write` keeps the original bytes and separates writes at that point.

**First six bytes.** Each ANI selector has an independent checkbox for sending the first six bytes separately and pausing 5 ms. Direct uses Save. Xray saves the switch immediately. Restart the corresponding connection. The choice applies across methods in that selector. For CLI use, set `direct.split_prefix` and top-level `recovery_split_prefix` in `ani.json` to `true` or `false`. Omit the keys for legacy defaults (on for SNI methods, Direct Split TLS and Xray OOB retries, off otherwise). Older `direct.oob_split_prefix` remains readable.

Direct supports default, Multi-record, Split TLS, OOB and both SNI methods. Split TLS always creates a six-byte first record. With the switch enabled it pauses after that record and again after the first six bytes of the continuation. SNI methods retain their separate pause at SNI. TCP packet boundaries are not guaranteed.

Native Xray recovery supports default attempts, Multi-record, both SNI methods and eligible OOB retries. The switch does not override explicit Fragment, the automatic FirstWrite fragmentation retry, managed TLS or DoH.

The same methods can be selected for a terminal invocation:

```sh
# Start Direct with either method. Stop with Ctrl-C.
ANI_METHOD=sni-record "$bin" direct
ANI_METHOD=sni-write "$bin" direct

# Start an existing Xray profile in proxy mode.
ANI_METHOD=sni-record "$bin" start --config /path/to/config.json
"$bin" stop
ANI_METHOD=sni-write "$bin" start --config /path/to/config.json
"$bin" stop
```

For Direct, disable both `direct.split_hello` and `direct.urgent_sni` when choosing a manual method. For Xray, enable `recovery` in `ani.json`, disable `recovery_urgent` and Fragment, and use proxy mode with native TLS. Managed Xray TLS and TUN do not support these manual methods. To use the existing behavior, omit `ANI_METHOD`. Restart a running connection to change methods. Invalid or incompatible choices produce an error.

### Encrypted DNS for the application

Settings → DNS selects DNS over HTTPS (DoH) for Direct and Xray profiles. The desktop offers Cloudflare, Google, Quad9 and a custom HTTPS endpoint. A custom entry requires the TLS hostname, an HTTPS path on port 443 and one to four bootstrap IP addresses. The optional TLS record split applies to Direct DNS lookups and resolution of the Xray server address. Xray handles its own application DNS traffic. Existing explicit Direct host-to-IP mappings take priority. Restart active connections after saving.

The DNS tab also contains the per-profile DNS address and the Linux TUN protection setting. The profile address is disabled while an encrypted app-wide provider is selected. Choose the individual settings option to edit it again. Save the app-wide provider with its own button and save the profile settings with the main settings button. The TUN protection switch is independent of the Direct ClientHello splitting option. Allowing TUN without protection can permit DNS traffic to leave the tunnel.

For terminal use, `app-dns.json` in the directory printed by `"$bin" init` uses the same settings. The following creates a Cloudflare configuration only when the file does not already exist:

```sh
if [ ! -e "$dir/app-dns.json" ]; then
  ( umask 077; cat > "$dir/app-dns.json" <<'EOF'
{
  "name": "cloudflare-dns.com",
  "addresses": ["1.1.1.1", "1.0.0.1"],
  "path": "/dns-query",
  "split": true
}
EOF
  )
fi
ANI_METHOD=sni-record "$bin" direct
```

Other built-in choices use `dns.google` with `8.8.8.8` and `8.8.4.4`, or `dns.quad9.net` with `9.9.9.9` and `149.112.112.112`. Both use `/dns-query`. For a custom service, replace `name`, `addresses` and `path` with its DoH endpoint and bootstrap IPs. Set `split` to `false` to use a regular TLS connection to the resolver. The application validates the resolver certificate and does not fall back to system DNS when the app-wide resolver fails.

To return to the individual profile and Direct DNS settings, choose the default in Settings → DNS. For CLI use, back up `app-dns.json` and write JSON `null` to it, then restart the connection. This setting does not change the operating system DNS. TUN behavior has not been validated in the reported tests. The observed Cloudflare test opened the YouTube page, while Google and Quad9 timed out on that connection. Availability may differ by network.

**Recovery only via CLI.** Create a private file named `ani.json` in the printed configuration directory, normally `~/.config/native-dialer`. Set mode 0600. The minimal content is `{"version":1,"recovery":true}`. Restart the existing agent or reconnect from the desktop. This also applies to profiles selected with `--config`. Native WS and XHTTP try the existing settings first. A transient failure can trigger one retry before application data. Xray-managed ECH or pinned TLS stays under Xray control. Optional `recovery_dns_fallback` maps an exact server name to a list of trusted IPs used only after system resolution fails. TLS verification stays enabled.

**Standalone Direct Access.** No VLESS profile, Xray executable, TUN or root privilege is needed. The [example](docs/adaptive-network/ani.example.json) allows only echo.test mapped to loopback. Install it in a fresh directory or merge its direct object into an existing sidecar.

```sh
if [ ! -e "$dir/ani.json" ]; then
  install -m 600 docs/adaptive-network/ani.example.json "$dir/ani.json"
fi
"$bin" direct
```

Use SOCKS5 with remote hostname resolution on 127.0.0.1 port 1080 or HTTP CONNECT on port 8080. Omit either listener to disable it. Listeners must be distinct loopback endpoints on ports 1024 or higher. Each lowercase hosts key permits all TCP ports on that host. Replace the sample with destinations you trust. Nonempty lists pin up to eight IPv4 or IPv6 addresses. With system_dns true, an empty list selects the system resolver. With false, use literal IPs or explicit mappings. No implicit public resolver is contacted. Applications doing their own lookups can still expose names. Other local users can access the unauthenticated listeners. Avoid sensitive internal destinations on shared machines.

In Settings → ANI, enable **Allow all public domains** to use system DNS for unlisted names. Explicit mappings still take priority. Unlisted IP literals and local or private DNS answers stay blocked. Use SOCKS5 remote DNS or HTTP CONNECT with hostnames. The optional **Split the TLS ClientHello** setting reframes a complete initial handshake record within the first 8 KiB into two records before forwarding. It adds two 5 ms pauses and leaves TLS validation with the client. This applies on the first attempt and does not guarantee TCP segmentation. Stop and start Direct after changes. Both options default off in existing files and use direct.all_domains and direct.split_hello.

Direct relays bytes without decrypting TLS. It provides no remote exit node and cannot guarantee access to a blocked site. Stop with Ctrl-C or SIGTERM. Remove direct to disable the command, set recovery to false to disable retries, or move ani.json aside and restart both processes. Unknown settings or versions fail startup. Check stderr or agent logs for stage, status and suggested checks. If startup fails, check permissions, port conflicts and JSON syntax. State and troubleshooting details are in the [architecture and test report](docs/adaptive-network/architecture.md) and [research audit](docs/adaptive-network/research.md).

## Quick start with the desktop app

1. Extract the x64 archive for your OS. Keep the CLI and the UI together, including WebView2Loader.dll on Windows. Launch `native-dialer-ui` or `native-dialer-ui.exe`.
2. Open **Settings**, choose **Download latest** next to Xray or browse to a trusted executable. Set the local SOCKS5 port. Windows uses Rustls.
3. Choose **Proxy** or **TUN**. For TUN select the engine first. On Linux click **Install and enable TUN** for the selected engine, then approve the desktop prompt. On Windows approve UAC when starting TUN.
4. Open **Configs** and choose **Add manually** or **Import from clipboard**. Choose **Select** on a saved VLESS link to save the settings and connect. If the link is already selected, choose **Connect**. For Proxy, configure your client to use SOCKS5 with remote DNS at `127.0.0.1:10808` without credentials, or use your chosen port. For TUN, no per-app proxy setup is required.
5. Check the active engine, sessions and traffic in the dashboard. **Ready** confirms local startup. Use **Stop** to disconnect before exiting if you do not want the background service to continue.

| Mode | Required executables | Linux executable that needs CAP_NET_ADMIN |
| --- | --- | --- |
| Proxy | Xray | None |
| TUN with Xray | Xray | Xray |
| TUN with sing-box | Xray and sing-box | sing-box |

## Desktop dashboard (Tauri 2)

Install the prerequisites for your platform, then build both binaries into the same directory from the project root.

**Linux (Ubuntu/Debian):** Install [stable Rust and Cargo](https://rustup.rs/), then install the compiler and development libraries for the CLI and desktop UI:

```sh
sudo apt update
sudo apt install build-essential pkg-config libssl-dev libglib2.0-dev libgtk-3-dev libwebkit2gtk-4.1-dev ca-certificates
```

On other Linux distributions, install the equivalent OpenSSL, GLib, GTK 3 and WebKitGTK 4.1 development packages, along with a C compiler and pkg-config.

**Windows:** Install [stable Rust](https://rustup.rs/) with the MSVC toolchain, [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the Desktop development with C++ workload and a Windows SDK, and the [WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/). Open a new PowerShell window after installation. No separate OpenSSL installation is needed for the Windows build.

```sh
cargo build --release --locked
cargo build --manifest-path desktop/Cargo.toml --target-dir target --release --locked
```

Run `./target/release/native-dialer-ui` on Linux or `.\target\release\native-dialer-ui.exe` in PowerShell. Keep the matching CLI next to the UI. Xray is still a separate executable. Use only trusted configuration files because validation runs the Xray path they specify.

Use the English / فارسی button in the header or settings dialog to switch languages. The dashboard remembers the selection on this device.

The dashboard reopens the last selected file when available. Otherwise it opens config.json in the working directory if present, otherwise config.json in the per-user Native Dialer directory. You can open a different JSON file, choose Xray, edit the VLESS link, port and TLS backend, validate, start, stop and restart. Saving validates before replacing the selected file. Restart to apply changes to an active connection. Closing the window leaves the supervisor running.

The connection panel shows the running server separately from the selected file. The graph samples forwarded WS or XHTTP payload bytes each second, excluding TLS overhead, control frames and handshake data. Totals reset on restart. The log shows up to 120 recent lines from the last 32 KiB. Switch to Requests to see the last 120 Xray access entries for SOCKS and TUN, refreshed every second. These show connection destinations, not individual HTTP requests. The supervisor keeps them in memory until it stops. Restart an existing connection after upgrading. Use `native-dialer metrics` for JSON counters. A supervisor started with an older CLI needs one restart for metrics.

When a connection is ready, the dashboard uses system curl through its local SOCKS proxy to query ipwho.is for the VPN exit country and displays the request time as latency. The service sees the VPN exit IP. Use **Check again** to repeat the measurement; it is an HTTPS request time, not ICMP ping. A working curl installation is required.

### Download cores from Settings

Use **Download latest** beside Xray or, in TUN mode, sing-box. **Browse** and manual paths remain available. On x64 the dashboard checks the latest stable GitHub release from [XTLS/Xray-core](https://github.com/XTLS/Xray-core/releases/latest) or [SagerNet/sing-box](https://github.com/SagerNet/sing-box/releases/latest), verifies the archive against the published SHA-256 digest and extracts the executable (plus wintun.dll for Windows Xray) into the user configuration directory under `cores/<name>/<version>`. A successful download immediately updates just that core path in the selected file. If no file exists, it creates a draft. Save other edits before restarting the running connection. Manual paths take precedence when saved. The download does not grant system privileges. For Linux TUN, select the protected installation described below.

Downloads use system curl and tar, plus unzip on Linux. On Windows these tools must be available in System32.

For sing-box TUN exits without IPv6 connectivity, set `"ipv4_only": true` to return only IPv4 addresses for intercepted DNS queries. With system DNS, sing-box rejects IPv6 connections so dual-stack clients can retry IPv4.

### Manage saved configs

Open **Settings → Configs**. **Add manually** accepts one VLESS link. **Import from clipboard** accepts one link per line. Each entry displays the name after `#`, falling back to the server hostname.

| Action | What it does |
| --- | --- |
| **Select** | Saves the link with the current settings and starts or restarts the connection. |
| **Copy config** | Copies the full VLESS link, including credentials. |
| **Edit fields** | Opens the structured editor directly. Change the server, port, UUID, HTTP Host, path, SNI, network, security, ALPN, certificate pins, ECH, fingerprint, encryption or other parameters present in the link. Save from this form. |
| **Edit text** | Opens the complete link for editing or replacement. Inside this editor, **Edit fields → Apply to link** updates the draft. Save the draft to keep the changes. |
| **Delete** | Removes the entry after confirmation. Deleting the selected entry also clears the link from the current file and stops a running connection. |

Saving changes to the selected link while connected restarts the connection. Editing another entry leaves the current connection running. Imported and previously selected links are stored in plaintext in `saved-links.json` in the private application directory. See [VLESS link behavior](#import-a-vless-link) for which TLS fields take effect.

### Advanced settings

Open **Settings → Advanced** and save your changes. The following optional top-level profile fields show the defaults.

```json
{
  "performance": false,
  "fragment": { "enabled": false, "size": 64, "interval_ms": 2 },
  "mux": { "enabled": false, "concurrency": 8, "xudp_concurrency": 16 }
}
```

- **Performance (WS)** uses a larger receive buffer and groups small WebSocket download frames that are already available. It uses more memory and can slow transfers. It has no effect on XHTTP. See [benchmark instructions](BENCHMARK.md#websocket-download-experiment).
- **Fragment** splits the first TLS write into chunks of 8–16384 bytes with a delay of 0–50 ms between chunks. Longer delays can slow setup. Disable it for XHTTP links using Xray TLS with ECH or `pcs`.
- **Mux** shares a VLESS connection across streams. TCP and XUDP concurrency each accept 1–128. Server support is required. This setting is separate from XHTTP XMUX.

### Routing

Open Settings → Routing, add rules in priority order, save and restart the connection. Enter one value per line. Domain matches include subdomains. For GeoSite and GeoIP, open **Choose categories** to search and toggle multiple names from the installed files, or enter names without prefixes. For Iranian destinations, select GeoSite or GeoIP and enter `ir`.

For per-app routing, add an **Application** rule and choose an executable or enter one executable name per line. Use separate rules for **Via VPN** and **Direct (no VPN)**. Place them above broader rules. Use Xray TUN for system-wide routing. Proxy mode only sees applications using the local proxy. The sing-box TUN relay hides the originating process, so application rules require Xray TUN instead. If Xray cannot identify a process, later rules and the default VPN route still apply.

The desktop app checks [Chocolate4U releases](https://github.com/Chocolate4U/Iran-v2ray-rules/releases) on launch and every 24 hours while open. Use **Update now** in the Routing tab for a manual check. It verifies both SHA-256 digests before publishing the pair under `geodata/<version>` in the app configuration directory. The previous version is retained. Changes take effect on the next connection. Leave the custom folder blank for automatic selection. An explicit folder overrides managed releases. Before the first successful download Xray uses its own asset search path.

The optional JSON field below shows the rule format. DNS interception takes precedence, then the first matching rule wins. Unmatched traffic uses the VPN. For direct TUN rules the app selects the default network interface before starting the tunnel. Reconnect after changing networks. Domain rules depend on a visible hostname, which may be unavailable for encrypted or IP-only traffic. IP and GeoIP rules can trigger DNS lookups through Xray or the system resolver before routing.

```json
{
  "routing": {
    "rules": [
      {"kind":"domain","values":["blocked.example"],"action":"block"},
      {"kind":"geosite","values":["google"],"action":"direct"},
      {"kind":"geoip","values":["private"],"action":"direct"},
      {"kind":"ip","values":["192.0.2.0/24"],"action":"vpn"}
    ]
  }
}
```

### DNS

The optional `dns` field accepts one IPv4 or IPv6 address. Leave it blank in Settings (omit it or use `null` in JSON) to keep the system resolver and omit Xray DNS settings. For a local DNSCrypt listener such as `127.0.2.1`, use the system setting or enter its loopback IP for local TUN resolution. Xray forwards intercepted DNS queries via VLESS. In Proxy mode, a custom resolver applies to port 53 queries sent through SOCKS. Ordinary SOCKS domain requests use the remote server's resolver. The initial VPN endpoint lookup uses system DNS before the tunnel starts.

## Proxy and TUN

**Proxy** is the default for existing files. Only applications configured to use the local SOCKS5 port are proxied. **TUN** offers two engines. Choose **Xray** for an integrated TUN inbound in the same Xray process as the SOCKS listener, or **sing-box** to forward system traffic to Xray through local SOCKS5. Both use Native Dialer for outbound WS or XHTTP connections. Save and restart when changing engines. If the mode changes while running, Save and restart disconnects existing sessions. Otherwise use Start. Stop tears down the tunnel. Closing the dashboard alone leaves it running.

For CLI use set `"mode": "tun"` and `"tun_engine": "xray"` for [Xray TUN](https://xtls.github.io/en/config/inbounds/tun.html) with automatic routes (tested with Xray 26.12.22 on Linux). This needs no sing-box. For the original TUN setup use `"tun_engine": "sing-box"` and `"sing_box": "/absolute/path/to/sing-box"` with a gVisor-enabled build. Omitting tun_engine keeps sing-box as the default. Use `"mode": "proxy"` to disable TUN.

- Linux requires /dev/net/tun and CAP_NET_ADMIN. In Settings choose TUN and **Install and enable TUN**, approve the Linux authentication prompt and save. This reuses a prepared installation or downloads and verifies the official release, then uses pkexec to install a root-owned copy under /usr/local/libexec/native-dialer with an ACL for the invoking user. Only that copy receives CAP_NET_ADMIN. The dashboard needs a polkit agent, pkexec, setfacl and libcap tools. Manual paths are still supported. The selected TUN engine needs the capability. Use a protected installation even for Xray.
- On Windows, starting or restarting TUN from the dashboard requests UAC consent and reopens the dashboard as administrator with the selected file. Use trusted configurations and executables. For the CLI use an elevated terminal. If supplying your own Xray, keep a matching wintun.dll beside xray.exe.

The server address is resolved before routing starts. Its selected IP is excluded to avoid a routing loop, including other connections to that IP. Loopback and OS routing exceptions still apply. Linux TUN defaults to DNS protection. Settings checks systemd-resolved, nftables and the selected service. Setup can install missing packages via apt-get, dnf or pacman (nftables only on pacman) and enable systemd-resolved, which may change system DNS. Choose **Install Linux TUN DNS protection** in Settings once with administrator approval. For CLI-only setup run `sudo sh desktop/src/install-dns.sh`. With system DNS the ndsys0 unit keeps the existing resolver. With a custom resolver the ndtun0 unit sets the DNS route to ~. and directs queries to the tunnel gateway. Reinstall protection once when upgrading from the single-unit version. Both engines intercept port 53 for the selected resolver. While active, nftables rejects TCP and UDP ports 53 and 853 outside loopback and the active tunnel, including local network DNS. Protected TUN startup requires the service to be active. To explicitly accept possible DNS leaks, select the unprotected TUN option in Settings or set `"allow_dns_leaks": true` in the Linux profile. This uses ndplain0 without the firewall or system DNS override. Custom DNS may not apply to all applications. This affects the whole system and may prevent local name resolution. Stop the tunnel before uninstalling with `sudo systemctl disable --now native-dialer-dns.service native-dialer-system-dns.service`. Proxy mode does not change system firewall rules. Native Xray sets the selected DNS on the Windows adapter. Encrypted DNS over HTTPS follows normal web routing. UDP requires server support. This is not a kill switch. Traffic can go directly when the tunnel stops.

Windows TUN uses a dynamic Windows Filtering Platform session for both engines. Once the ndtun0 adapter is available, the supervisor blocks outbound TCP and UDP to ports 53 and 853 on other interfaces, except loopback. Startup fails if the filters cannot be installed. Closing the supervisor releases them. This covers conventional DNS, DoT and DoQ on those ports. HTTPS DNS uses ordinary web routing. An off-tunnel LAN resolver may become unreachable. The guard does not cover the initial server lookup or traffic after shutdown.

To exercise the Windows filters from an elevated terminal with no active VPN, set `ND_TEST_DNS` to a reachable external IPv4 DNS server and run `cargo test --locked --bin native-dialer temporary_dns_filters -- --ignored`. This briefly blocks external DNS on all adapters and checks loopback, blocked ports and cleanup.

## Windows x64

Use native-dialer.exe with a separate trusted Windows x64 xray.exe. The Windows build uses Rustls and the Windows certificate store. It needs no separate OpenSSL installation. The local lifecycle was tested under Wine with Xray 26.12.22.

Copy config.example.json to config.json on first use. Set `"xray": "C:/Tools/Xray/xray.exe"`, replace the sample VLESS link and keep `"backend": "rustls"`. Save as UTF-8 without BOM in a private folder. Run these commands in PowerShell from the executable directory.

```powershell
.\native-dialer.exe validate --config config.json
.\native-dialer.exe start --config config.json
.\native-dialer.exe status
```

Connect to SOCKS5 at `127.0.0.1:10808` without credentials. After edits run `.\native-dialer.exe restart --config config.json`. Use `.\native-dialer.exe stop` to stop. Logs and supervisor state live under `%LOCALAPPDATA%\native-dialer`. The benchmark and Unix permissions below apply to Linux only.

To build on Windows, install stable Rust and the MSVC C++ build tools with a Windows SDK, then run `cargo build --release --locked`. The output is `target/release/native-dialer.exe`.

## Linux build and run

Use current stable Rust with Cargo, pkg-config, OpenSSL development headers, system CA certificates and a trusted Xray executable. The benchmark additionally needs Python 3 and the openssl command. The CLI expects an existing Xray executable.

```sh
cargo build --release --locked
export PATH="$PWD/target/release:$PATH"
install -m 600 config.example.json config.json
# Edit config.json and set the Xray path and VLESS link.
native-dialer validate --config config.json
native-dialer start --config config.json
native-dialer status
native-dialer logs
native-dialer restart --config config.json
native-dialer stop
```

### Run directly from one JSON file

Set `xray` to the absolute path of a trusted Xray executable and `vless` to your VLESS WS/TLS or XHTTP/TLS link. The `socks` field sets the local port and `backend` selects `rustls` or `openssl`. The sample link is a placeholder. Keep this file private because it contains your connection credentials. `config.json` is ignored by Git. The browser-link limitations below apply.

```sh
native-dialer validate --config config.json
native-dialer start --config config.json
native-dialer restart --config config.json
native-dialer stop
```

Pass the file again on restart to reload edits. Without `--config` the original profile.json workflow applies. Both modes share the same supervisor per config directory. Connect applications to SOCKS5 at `127.0.0.1:10808` (or your configured port) without a username or password. Any local process can use this port.

### Interactive configuration

Set XRAY before configuring. Otherwise configure checks Xray-linux-64/xray in the current directory and then uses xray on PATH. For profiles storing just xray, startup checks XRAY, then PATH, then the project copy relative to target/release or target/debug. Work in a trusted directory. Use DIALER_SOCKS=10809 or DIALER_TLS=openssl when configuring to change the default port or TLS backend. Interactive configuration accepts a CDN hostname, port, UUID and path, for example /ws?ed=2048. It assumes VLESS encryption none. UUID input echoes in the terminal.

### Import a VLESS link

Use this **instead of interactive configure** only if you accept browser-mode semantics. Supply a private file containing one link. The import preserves the VLESS encryption string for Xray. TCP connects to the server address in the link. TLS uses the WebSocket host by default. Enable **Use separate SNI** in the editor (link parameter `useSni=1`) to verify the explicit SNI instead. HTTP Host uses the WebSocket host, falling back to SNI and then the server. The editor preserves other link parameters, but the dialer runs WS and XHTTP over TLS with HTTP/1.1. WS uses system trust and ignores ECH, certificate pins and fingerprint. For XHTTP with ech, echConfigList or pcs, the managed dialer uses a loopback-only Xray raw TLS relay fixed to the profile endpoint. Xray handles ECH, certificate pins and the supplied fingerprint. Use a recent Xray core supporting pinnedPeerCertSha256. Fragment is unavailable on this path. Otherwise TLS uses system trust and ignores fingerprint. XHTTP uses the supplied SNI unless useSni=0. Custom ALPN, masks and insecure flags are not applied. Avoid this mode if those additional protections are required.

```sh
native-dialer configure --browser-link config-v2ray.txt
native-dialer validate
native-dialer start
```

Configure refuses to replace an existing profile. Use a separate absolute XDG_CONFIG_HOME for another profile and keep it set for all commands. The private directory is under XDG_CONFIG_HOME or ~/.config, named native-dialer. The profile.json file is plaintext mode 0600. Keep it private. After stopping, a user can back it up and move it before configuring again.

Configure the client application for SOCKS5 with remote DNS, 127.0.0.1 port 10808, with authentication disabled. UDP is disabled in Proxy mode and enabled in TUN mode. Start checks local readiness. It never requests an external URL. Status reports the supervisor's control state. For foreground operation use native-dialer serve. For an independently managed Xray with XRAY_BROWSER_DIALER=127.0.0.1:8080 use native-dialer dial 8080 with a matching saved profile.

## Checks

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
native-dialer benchmark
```

The benchmark uses XRAY or the bundled-directory path and ephemeral loopback ports. No real profile is read. See [measurements](BENCHMARK.md), [source research](RESEARCH.md), [architecture](ARCHITECTURE.md) and [stages](IMPLEMENTATION_PLAN.md).

## Linux TUN authentication

**No authentication agent found** means pkexec could not display a desktop authorization prompt. It can happen with either TUN engine, particularly in a minimal Wayland session such as Niri. A running polkitd service alone is insufficient.

The dashboard tries to start the installed KDE Polkit user service and retries once when the agent is missing. Cancelling a prompt does not trigger a retry. If the error persists, start a graphical Polkit agent in the same login session as the dashboard. For example, on Manjaro or Arch with `polkit-kde-agent` installed, run the following as your desktop user.

```sh
systemctl --user start plasma-polkit-agent.service
systemctl --user status plasma-polkit-agent.service
```

A manually selected Xray path works in Proxy mode without extra privileges. For native TUN, **Install and enable TUN** reuses a protected, already authorized executable or compares the selected binary with the latest verified release before installing a protected copy. It leaves the original file untouched and saves the protected path on success. For a different version or custom build, select a copy already prepared by an administrator.

Retry **Install and enable TUN**. For Xray, the installer normally writes `/usr/local/libexec/native-dialer/xray-<uid>`. For sing-box it writes `sing-box-<uid>` in the same directory. Check the actual path shown in Settings with `getcap`. The expected capability is `cap_net_admin=ep`. A prepared sing-box copy cannot grant Xray permission. Re-run setup after downloading a replacement engine if the new copy lacks privileges.

## Troubleshooting and boundaries

* Startup failure. Check executable permissions, run validate, inspect logs, check the SOCKS port and ensure Linux /proc/net/tcp and child file descriptors are readable. Use a short config path for the Unix socket. A port collision can require another start.
* Setup failure. Check the exact hostname, trusted CA, port and path. Paths must start with `/` and contain no spaces or `#`. Query parameters are allowed. Encode the entire path value in the VLESS link, for example `path=%2Fws%3Fed%3D2048`. For XHTTP, use `type=xhttp` or `type=splithttp` with TLS and `mode=packet-up` or `auto`. Nonempty `flow` and IPv6 server literals are unsupported.
* An unclean_close event means a peer disconnected without completing the WS close handshake. This was observed after successful transfers, including on the local Xray side. Verify application-level completeness. No active data is replayed.
* Xray's token page is accessible locally. Other local clients may compete for tasks. Use an isolated network namespace on untrusted multi-user systems. Any local process can use the SOCKS port without credentials.
* Stop terminates active sessions. An unexpected Xray exit ends the supervisor. Restart manually. The event log is append-only. Monitor disk use and rotate it while stopped. Forced termination during validation can leave a private generated JSON file in the profile directory.

### Concurrent sessions

The status command shows active sessions including handshakes, for example `Sessions 12/256`. At capacity an incoming task waits up to three seconds for a slot. If none opens, the dialer sends fail without evicting an existing session. Xray may retry. Allow file descriptors for at least two sockets per active session in both processes plus overhead. Run the loopback capacity and recovery check after building release with

```sh
HOLD_CONNECTIONS=256 BACKEND=rustls DIALER=target/release/native-dialer python3 tests/loopback.py
```

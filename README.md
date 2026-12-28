# Native Dialer for Linux

Rust CLI for VLESS over WebSocket and TLS through a CDN on Linux. No browser is required. The generated Xray configuration uses the newer flat VLESS outbound format. Configuration validation and local startup were checked with Xray 26.12.22. WebSocket is deprecated by Xray, so test your Xray version before upgrading.

## Build and run

Use current stable Rust with Cargo, pkg-config, OpenSSL development headers, system CA certificates and a trusted Xray executable. The benchmark additionally needs Python 3 and the openssl command. No Xray downloader is included.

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

Set `xray` to the absolute path of a trusted Xray executable and `vless` to your VLESS WebSocket/TLS link. The `socks` field sets the local port and `backend` selects `rustls` or `openssl`. The sample link is a placeholder. Keep this file private because it contains your connection credentials. `config.json` is ignored by Git. The browser-link limitations below apply.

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

Use this **instead of interactive configure** only if you accept browser-mode semantics. Supply a private file containing one link. The import preserves the VLESS encryption string for Xray. TCP connects to the server address in the link. The TLS name and HTTP Host use WS host, falling back to SNI and then the original host. It does not apply separate SNI overrides, certificate pins, ECH, fingerprint, masks, or insecure flags. System certificate and hostname verification remain mandatory. Avoid this mode if those additional protections are required.

```sh
native-dialer configure --browser-link config-v2ray.txt
native-dialer validate
native-dialer start
```

Configure refuses to replace an existing profile. Use a separate absolute XDG_CONFIG_HOME for another profile and keep it set for all commands. The private directory is under XDG_CONFIG_HOME or ~/.config, named native-dialer. The profile.json file is plaintext mode 0600. Keep it private. After stopping, a user can back it up and move it before configuring again.

Configure the client application for SOCKS5 with remote DNS, 127.0.0.1 port 10808, with authentication disabled. UDP is disabled. Start checks local readiness. It never requests an external URL. Status reports the supervisor's control state. For foreground operation use native-dialer serve. For an independently managed Xray with XRAY_BROWSER_DIALER=127.0.0.1:8080 use native-dialer dial 8080 with a matching saved profile.

## Checks

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
native-dialer benchmark
```

The benchmark uses XRAY or the bundled-directory path and ephemeral loopback ports. No real profile is read. See [measurements](BENCHMARK.md), [source research](RESEARCH.md), [architecture](ARCHITECTURE.md) and [stages](IMPLEMENTATION_PLAN.md).

## Troubleshooting and boundaries

* Startup failure. Check executable permissions, run validate, inspect logs, check the SOCKS port and ensure Linux /proc/net/tcp and child file descriptors are readable. Use a short config path for the Unix socket. A port collision can require another start.
* Setup failure. Check the exact hostname, trusted CA, port and path. Only plain paths and the optional ed query are accepted. Flow, arbitrary headers, IPv6 literals and XHTTP are outside this release.
* An unclean_close event means a peer disconnected without completing the WS close handshake. This was observed after successful transfers, including on the local Xray side. Verify application-level completeness. No active data is replayed.
* Xray's token page is accessible locally. Other local clients may compete for tasks. Use an isolated network namespace on untrusted multi-user systems. Any local process can use the SOCKS port without credentials.
* Stop terminates active sessions. An unexpected Xray exit ends the supervisor. Restart manually. The event log is append-only. Monitor disk use and rotate it while stopped. Forced termination during validation can leave a private generated JSON file in the profile directory.

### Concurrent sessions

The status command shows active sessions including handshakes, for example `Sessions 12/256`. At capacity an incoming task waits up to three seconds for a slot. If none opens, the dialer sends fail without evicting an existing session. Xray may retry. Allow file descriptors for at least two sockets per active session in both processes plus overhead. Run the loopback capacity and recovery check after building release with

```sh
HOLD_CONNECTIONS=256 BACKEND=rustls DIALER=target/release/native-dialer python3 tests/loopback.py
```

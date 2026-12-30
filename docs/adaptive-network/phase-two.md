# ANI phase two, Linux, 2026-12-30

This report supersedes the first audit where behavior changed. Reference revision f23ffb7 of [NullDPI](https://github.com/FossilizedProgrammer/nulldpi). Its Go tests passed and the proxy was rebuilt from local Go source. The matrix covers the application techniques identified in that revision. The vendored C/Lua engine, Windows behavior and all combinations of its strategy language have not undergone a line-by-line or runtime audit. No NullDPI code or binaries were imported.

## Why YouTube stopped

The saved NullDPI strategy and its learned www.youtube.com override were both oob:+sni. Its Go parser maps the name's handshake offset back to a wire offset across records. The Unix socket sends an urgent byte at that boundary. ANI previously tried only a TLS record split. A positive CONNECT response proves TCP setup. A TLS handshake and HTTP 200 can still precede a stalled body.

A local GET comparison pinned the same address for all three attempts, retained www.youtube.com as the verified TLS name and used no authentication cookies. The old split returned 200 and timed out at 26,309 bytes after 16 seconds. ANI urgent mode completed 909,669 bytes. The local Go reference completed 908,701 bytes with curl --connect-to targeting the same IP. The reference returned 502 twice with unpinned DNS. This difference is unresolved. A separate ANI socks5h GET using the saved settings and system DNS completed 912,391 decoded bytes with ytInitialData and closing HTML. These observations cover the homepage, one network and one time window. They cannot establish censor identity, playback, browser QUIC behavior or universal reliability.

To repeat manually, use one resolved public address for the duration of a comparison. Pin the hostname in Direct hosts, restart between modes, and run curl with --noproxy '' --max-time 30 --fail --show-error --output /dev/null --write-out '%{http_code} %{size_download}' --proxy http://127.0.0.1:8080 https://www.youtube.com/. Require curl success. Remove the pin after testing. Avoid using HEAD as a success criterion.

## Source inventory

|Reference source and behavior|ANI decision and boundary|
|---|---|
|main.go, config.go, daemon.go, platform_unix.go, platform_windows.go. CLI normalization, daemon PID, stop/status, logs, privilege checks|Replaced by existing supervisor and independent foreground or desktop-owned Direct worker. No new system service. Windows urgent mode rejected.|
|proxy.go CONNECT hijack and socks.go IPv4/IPv6/name CONNECT|Implemented with separate loopback listeners and buffered Tokio streams. Preserves pipelined bytes and half-close. No UDP ASSOCIATE or BIND.|
|socks.go optional username/password|Excluded for now. No-auth only, incompatible methods rejected. Loopback does not isolate local users.|
|proxy.go absolute-form HTTP forwarding, dcsmix, header removal|Excluded. Only tunnel requests supported. CONNECT body framing and userinfo rejected.|
|proxy.go readFirstPayload, desync.go helloReady|Partial. 8 KiB and 200 ms after first byte. Unsupported and incomplete input forwarded unchanged. No analysis of subsequent payloads.|
|desync.go parseHello, absOf, host and SNI offsets|Implemented for SNI start across TLS records. HTTP Host offsets, arbitrary expressions, midpoint, end, absolute positions and chained DSL excluded.|
|first-byte, chunk, split, sni-split and pacing|Partial. Existing native FirstWrite and Direct record pacing control writes only. No TCP packet placement guarantee.|
|tlsrec / reframe|Partial. Direct split_hello splits one complete initial handshake record at a fixed point. No arbitrary cut list.|
|tlsminor|Excluded to preserve negotiated compatibility.|
|oob, sendUrgentByte|Implemented as Linux urgent_sni for a recognizable initial ClientHello. Original TLS bytes preserved locally. TCP urgent handling varies by peer. Inline urgent delivery may break the handshake. No retry after forwarding application data.|
|disorder, setConnTTL and retransmission assumptions|Excluded due to route dependence, latency and sender socket state changes.|
|rawfake.go decoy generation, randomization, SNI substitution, optional MD5, checksums and raw IPv4|Excluded. Requires packet privileges and a different trust boundary.|
|packet.go nftables, NFQUEUE, staged Lua, external nfq2, fake-split, multisplit, overlap and QUIC handling|Excluded. No system interception, firewall modification, privileged setup or UDP processing. Vendored engine internals remain unaudited.|
|doh.go JSON HTTPS, endpoint iteration, IPv4 preference, IP filtering, cache, sequential dialing and NSS fallback|Replaced by Direct opt-in Hickory DoH/DoT or explicit NSS, fixed addresses, TTL limits, public answer checks for wildcard and ranked TCP candidates. No implicit downgrade.|
|learn.go normalized host memory, candidate ladder, first success and forget|Partial. Network and endpoint scoped counters, expiry, failure history, cold-trial serialization and cooldown. No automated OOB selection, GUI forget command or active experiment ladder.|
|probe.go direct/proxied tests, redirects, first 32 KiB and packet tuning|Replaced in testing by complete transfers and local fault injection. No active external probes during normal use. Body bytes alone can include block pages.|

## Recovery and persistence audit

Only native WS and XHTTP setup retries. The first attempt uses original settings. The six-second per-stage deadlines and eight-address limit can change behavior compared to disabled mode. TLS validation stays in the existing connector. Managed ECH and pinning remain opaque. HTTP status, certificate and generic handshake failures never trigger fallback. Retry at most once before sending requests. Cancellation drops network futures. NSS and committed blocking work can outlive a caller.

A global nonblocking trial permit formerly rejected concurrent callers. One mutex per recovery worker now queues cold trials and rechecks the profile. Successful baseline observations dispatch sync and rename to the blocking pool with a permit held through commit. Pending writes exert backpressure. Failed attempts, alternative success and Direct scoring still wait for durable updates. An abrupt kill may lose the newest queued observation, while the previous atomic snapshot remains intact. Expiry gates reuse rather than deleting history. A changed network label invalidates reuse. The Linux route and resolver fingerprint cannot detect every network change. TTL and TCP counters do not prove application quality.

## DNS and security

Hickory Resolver 0.26.4 uses Tokio, ring and WebPKI roots. Its wire parser, TTL cache and endpoint selection avoid a custom DNS implementation. For Direct set system_dns false and add this object inside direct in ani.json. Replace the sample with a provider you trust.

```json
"encrypted_dns": {"protocol":"doh","name":"cloudflare-dns.com","addresses":["1.1.1.1","1.0.0.1"]}
```

Use dot for DNS over TLS. Up to four bootstrap IPs for one verified identity. No NSS fallback. Both address families, 256 response cache, positive cap 300 seconds, negative cap 30 seconds, two attempts, two-second resolver timeout under six seconds overall. Resolver health uses Hickory's passive server selection. No periodic probes. Encrypted DNS is file-configured and preserved by the UI. Native recovery retains NSS plus explicitly pinned fallback. Successful encrypted resolution against a real provider and sustained failover have not been qualified.

Direct binds unprivileged loopback only. Public-domain mode permits local software to use the proxy. Explicit host rules can reach private addresses. No proxy credentials stored. Profiles contain plaintext destination metadata under a private directory. Limit 256 sessions, 8 KiB HTTP headers, 64 fields, 16-second setup, 300-second idle, two-second drain. Deployment on shared machines requires further isolation. No leak soak or crash-injection qualification.

Compared lockfiles to [RustSec](https://github.com/RustSec/advisory-db) snapshot 55fbfd2 using a local version-range screen, not cargo-audit. Updated CLI Tokio, rand, serde_json and url. Desktop review flags glib RUSTSEC-2024-0429, proc-macro-error RUSTSEC-2024-0370 and tao RUSTSEC-2026-0717. These transitive issues require upstream compatibility review. The screen is not a security certification.

## Release measurements

Run cargo build --locked --release then python3 tests/ani_bench.py. Three independent runs per case by default. Local Xray 26.11.9, OpenSSL, Rust process CPU and Linux high-water RSS. 16 echo transfers per normal case. Throughput counts bytes once although both directions carry the same payload. Reset rows time setup through first echo. No claim of isolated one-way link capacity.

|Case|Median first echo ms|MiB/s|CPU s|Peak KiB|
|---|---:|---:|---:|---:|
|Disabled, four clients|8.700|89.195|0.10|15308|
|Enabled healthy, four clients|11.308|110.675|0.05|15428|
|Enabled, sixteen clients|14.168|183.450|0.04|15456|
|Enabled, four clients, 4 MiB each direction per transfer|5.775|281.205|0.20|15352|
|TLS reset cold profile|323.674|—|—|—|
|TLS reset warm profile|166.531|—|—|—|

Healthy median increased 2.608 ms. Throughput variance and short CPU samples preclude a speedup claim. The earlier debug measurements used a different binary. The warm trial avoids the 150 ms delay. These runs preceded the final Direct urgent addition. The final mixed Direct fixture passed 16 clients. Rust tests passed 26 CLI unit, one lifecycle and six desktop tests. The external desktop release download test was skipped. Clippy passed for CLI. XHTTP reset and echo passed. Cancellation tests cover pending stage futures, not every kernel or TLS race.

Assessment: suitable for controlled Linux testing. Outstanding release gates include authenticated local access for shared machines, dependency remediation, encrypted DNS success/failover fixtures, long-duration resource and power-loss tests, browser playback and cross-platform validation.

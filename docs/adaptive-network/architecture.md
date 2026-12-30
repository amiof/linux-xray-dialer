# ANI design

See [phase two](phase-two.md) for updated DNS, urgent data, persistence and benchmark findings.

    private ani.json v1 -> validated policy -> shared diagnostics and outcome store
                                              ^                     ^
    Go task -> WS / XHTTP -> native TCP + TLS --+                     |
                          -> managed TLS (opaque)                    |
    loopback -> CONNECT / SOCKS -> exact policy -> DNS -> TCP --------+

1. Load a separate optional versioned file, keeping existing readers, writers and desktop profile serialization unchanged. No file means no ANI. Reject unknown versions. Roll back by removing the sidecar and restarting. Older binaries ignore it.
2. Share typed stage, failure, strategy and outcome records. Store bounded per-endpoint counters, timestamps and last failure in a private versioned JSON snapshot. Existing private directory and serde suffice for small state. Serialize transactions with a separate stable file lock, sync temporary data, rename then sync directory. Run disk work outside the executor. Fail closed on incompatible data. SQLite becomes attractive if whole snapshot writes dominate.
3. Recovery owns only native setup. Try baseline first. Permit a bounded alternative only on transient evidence before application bytes. Never replay WS early data or XHTTP bodies. Record HTTP errors separately. Cancellation drops pending futures and sockets.
4. Direct owns listeners and relays. Validate destination before lookup. Resolve using explicit policy, connect under deadline, acknowledge only after success, then relay opaque bytes. Bound clients, setup and idle time. Drain or cancel on shutdown.
5. Verify classification, storage transitions, retries and cancellation with local fixtures. Measure local throughput and record limitations separately from Internet effectiveness.

A successful TCP connection proves reachability, TLS success proves handshake completion, and neither proves application delivery. Raw errors stay local to the operation. Persist categories without URLs, secrets or request bodies.

## Runtime contract

    dialer::run -> session -> transport -> Engine::open -> verified TLS
                      |           |                 |
                      |           |                 + failure -> classify -> at most one retry
                      |           + managed socket -> Go
                      + WS upgrade / XHTTP request -> existing relay

    direct::serve -> accept -> bounded handshake -> exact host -> ranked addresses
                           |                                  -> TCP -> acknowledge -> relay
                           + signal -> stop accepting -> drain 2 s -> abort remaining tasks

Engine holds validated settings and a semaphore for storage. The enum and selection match in recovery.rs are the closed set of recovery strategies. Adding an alternative requires changing both and testing eligibility and execution. Direct selection uses address candidates and the same Stats, socket, resolver and Failure types. No runtime plug-ins. All entries use ordinary unprivileged sockets.

|ID|Scope and condition|Execution, cost and limitation|
|---|---|---|
|Original|Native WS or XHTTP, always first|Original endpoint, SNI, trust and user fragment options. One setup, up to eight resolved addresses.|
|StaticDns|Native DNS failed and exact address has recovery_dns_fallback|One attempt using the configured IP list, original TLS name. Stale IPs can fail. The initial system query already happened.|
|Reconnect|Native TCP timeout/reset|Repeat normal setup once. Does not resolve a persistent outage.|
|FirstWrite|Native TLS reset/timeout, fragmentation currently off|New connection using existing 64-byte first-write chunks and 2 ms delay. Costs timers and another handshake. No TLS record or packet control.|
|Direct address|SOCKS5 or HTTP CONNECT|Pinned addresses or NSS answers, up to eight. Rank fresh successes by failure fraction then mean setup time. Deprioritize recent failures. One TCP attempt per candidate within the outer budget.|

A cold recovery experiment takes one process-wide permit and waits 150 ms. A concurrent cold trial fails back to the original error. A verified previous success removes that wait for an hour. A failed alternative cools down for five minutes. Refusal, offline, unknown errors, TLS alerts, certificate errors and HTTP rejection do not activate write changes. There is no second attempt after an application request. Profiles describe TCP or TLS setup only. A 403 after a good handshake remains a successful TLS measurement and a separate HTTP diagnostic.

DNS, TCP and TLS stages each have a six-second ceiling under the existing 30-second recovery setup budget. Direct setup has 16 seconds total. Relay inactivity in both directions for 300 seconds closes Direct streams. Half-close propagates. Each Direct session has two 8 KiB copy buffers plus buffered input. Up to 256 sessions and 32 outstanding blocking NSS calls. Cancellation drops network futures. NSS and a disk transaction already running can finish later and delay runtime exit.

Failure stores the original error, stage, category, Unix time, retry eligibility, confidence and next check. Logs omit the original text to avoid leaking headers or URLs. A status code is included for HTTP rejections. Confidence applies to the observation. No attribution to DPI. Managed TLS failures behind the Xray relay have no native certificate visibility. Existing WS and XHTTP relay logging remains separate.

## Persistence and migration

ani-state.json v1 holds up to 512 entries or 2 MiB. Keys include network scope and mode, plus endpoint, host, TLS options and strategy for recovery, or answer set and address for Direct. On Linux the scope includes a change detector over the first 64 KiB of the IPv4 route table and resolv.conf. This misses changes such as moving between identical gateways. Change the network label in that case. State contains destination names and IPs. Protect it like the main profile. Per entry, ok and failed are counts, total_ms is cumulative setup time, last_ok and last_failure are Unix seconds and the last eight errors are retained. The least recent entry is evicted at capacity.

No earlier ANI schema shipped in the audited checkout. Existing profile.json and custom profiles are never rewritten. An absent history field defaults to empty and is included on the next write. Unknown snapshot versions or malformed JSON block updates and recovery experiments. Ordinary setup and Direct dialing remain available. A lock conflict has a bounded wait. Atomic replacement leaves the previous snapshot readable on pre-rename interruption. Stop both processes and back up state before moving a damaged file aside. A future breaking schema should use a separate filename until old writers are retired.

## Verification and limits

Local Linux debug binary, Xray 26.11.9, one sample per case. CPU and peak RSS are for the Rust process only. Rates count payload once for a round trip. Xray used OpenSSL WS, four workers and sixteen 1 MiB bulk exchanges. Direct used sixteen simultaneous mixed clients with 32 round trips of 32 KiB each. Direct throughput is not directly comparable with the bulk workload.

|Case|Median setup and first echo ms|MiB/s|CPU seconds|Peak KiB|
|---|---:|---:|---:|---:|
|Xray ANI absent|4.87|70.80|0.11|17888|
|Xray recovery enabled|7.14|61.38|0.14|18276|
|Direct|27.32|11.45|0.15|13052|

The measured enabled delta was +2.27 ms, +388 KiB and +0.03 CPU seconds. File synchronization is on the setup path. These samples do not isolate causality or establish peak capacity. Disabled startup checks for the sidecar once. No pre-change binary comparison was run.

Run from the repository root with stock Xray at Xray-linux-64/xray or set XRAY to its absolute path.

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
python3 tests/ani_direct.py
BULK=1 python3 tests/loopback.py
ANI_RECOVERY=1 BULK=1 python3 tests/loopback.py
for backend in openssl rustls; do
  BACKEND="$backend" ANI_RESET=1 python3 tests/loopback.py
  BACKEND="$backend" ANI_RECOVERY=1 UNTRUSTED=1 python3 tests/loopback.py
done
ANI_XHTTP=1 ANI_RESET=1 BULK=1 python3 tests/loopback.py
```

The reset fixture closes a local socket after the first TLS byte. Success proves bounded retry and authenticated transport to the echo server. The second connection would also be accepted without fragmentation. No filter effectiveness follows from this fixture.

Future work includes testing power loss and saturation, batching metrics away from setup, validated encrypted DNS with explicit bootstrap and TTL policy, and end-to-end application health feedback. Separate privileged TUN routing would require independent consent and teardown tests.

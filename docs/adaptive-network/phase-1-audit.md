# DPI engine • Phase 1 repository audit

## Phase Summary

2026-12-30 • Linux x86_64 • HEAD 7a1972ad6323ba2ed2f4b47542142206462d3b0f plus working changes. The governing document is [DPI_ENGINE_SPEC.md](../../DPI_ENGINE_SPEC.md), sections 3–5 and 8–10. The existing [phase-two.md](phase-two.md) records earlier ANI work. Its name does not signify approval of Phase 2 under this specification.

**Main result.** ANI already owns two distinct paths. Direct proxies client bytes. Xray recovery operates during native upstream setup. Their success counters measure different milestones, neither of which proves complete transfer. Preserve the owners and distinguish these observations before using them for automatic selection.

Inventory covered all 56 tracked paths, including both manifests and locks, platform modules, scripts, tests, UI assets and docs. Review focused on source and runtime boundaries. Binary assets were inventoried only. Ignored private configuration, generated schemas, build caches and third-party binary internals were outside source review. The supplied local Xray executable was used for loopback tests. No external project audit, system changes or implementation.

Reproduce the tracked working snapshot from the repository root with `git ls-files -z | xargs -0 sha256sum | sha256sum`. Result before reporting was `7e908da0d49eee4c1a111a1c78d15ff425f8dc7c04d674c1817169758f7587b9`. History anchors are 35be11b (XHTTP), 99ad35d (WS performance), 9365321 (application routes), 05df6d0 (dashboard) and 7a1972a (ANI). Source takes precedence over older ARCHITECTURE, RESEARCH, BENCHMARK, IMPLEMENTATION_PLAN and adaptive-network reports. WINDOWS_TEST_PLAN remains a handoff.

## Verified Findings

### Current architecture

All source paths below are relative to the repository root. Diagrams describe current ownership. Arrows show calls or data flow.

```mermaid
flowchart TD
  UI[HTML CSS JS] --> IPC[Tauri control and snapshot]
  IPC --> CLI[Sibling native-dialer CLI]
  IPC --> D[Direct child]
  CLI --> M[Agent and private control IPC]
  M --> X[Xray VLESS routing and SOCKS]
  M --> B[Optional sing-box TUN]
  B --> X
  N[Native TUN] --> X
  X <-->|browser dialer tasks| W[WS or XHTTP session]
  W --> T[Transport]
  T --> R[Optional ANI recovery]
  R --> L[Native TCP and TLS]
  T --> L
  T -->|managed TLS| X
  D --> P[Policy DNS TCP and relay]
  P --> H[ClientHello handling]
  R --> H
  R --> S[ANI settings and outcome store]
  P --> S
  IPC --> A[Platform setup and downloads]
```

### Connection flow • Xray

```mermaid
sequenceDiagram
  participant U as Dashboard
  participant C as Tauri and CLI
  participant M as Agent
  participant X as Xray
  participant D as Rust dialer
  participant R as Remote
  U->>C: control start with selected configuration
  C->>M: Load validated profile and start
  M->>M: Select uplink, prepare TUN if requested, generate private JSON
  M->>X: Validate configuration and launch under supervision
  M->>M: Check listeners and ownership
  M->>D: Load ANI policy and TLS connector
  D->>X: Fetch local token and upgrade control WS
  M->>M: Finish optional tunnel and DNS checks, bind IPC
  U->>C: Poll snapshot
  C->>M: Dashboard or metrics
  X->>D: Assign WS or XHTTP task for inbound traffic
  alt XHTTP with ECH or pins
    D->>X: Local TLS bridge
    X->>R: Managed TLS
  else Native transport
    D->>R: TCP and verified TLS
    opt Eligible setup failure and recovery enabled
      D->>R: At most one policy retry subject to cooldown
    end
  end
  D->>D: WS upgrade and relay or Hyper HTTP exchange
  U->>C: Stop
  C->>M: Private stop request
  M->>M: End worker and clean up tunnel and child
```

Source anchors: src/main.rs:58, manager.rs:124–390 and 422–455, dialer.rs:158–290, dialer/xhttp.rs:82–174, config.rs:106. The CLI can also attach a dialer to an existing port. Agent readiness is local. XHTTP sends task acceptance before obtaining an upload and opening its upstream. The separate dashboard probe uses curl via SOCKS (desktop/src/main.rs:107–161).

### Connection flow • Direct

```mermaid
sequenceDiagram
  participant U as ANI panel
  participant T as Tauri
  participant D as Direct child
  participant C as Proxy client
  participant R as Destination
  U->>T: aniStart with listener and policy settings
  T->>T: Validate and persist ani.json
  T->>D: Spawn direct --desktop with pipes
  D->>D: Load policy, create resolver, bind configured listeners
  D-->>T: ready
  C->>D: SOCKS5 CONNECT or HTTP CONNECT
  D->>D: Authorize host, resolve or use pins, filter and rank addresses
  D->>R: TCP connect and record outcome
  D-->>C: Proxy reply
  C->>D: Application bytes
  D->>R: Optional initial TLS handling then relay
  R-->>C: Return bytes via proxy
  U->>T: aniStop
  T->>D: Close stdin and wait, kill if overdue
```

Denied destinations receive a failure reply. Desktop pipe EOF also signals shutdown. CLI Direct uses signals. Source anchors: desktop/src/ani.rs:12–92, src/ani/direct.rs:95–213 and 262–424. The client owns TLS verification.

### Module dependency map

|Owner|Dependencies, contract and constraints|
|---|---|
|desktop/ui/index.html, style.css, app.js:227–247, 438, 831–905, 1381|Static bilingual DOM, local state and Tauri invoke. One-second snapshot polling, separate ANI refresh on tab entry. No shared backend event stream. SVG and icons are presentation assets.|
|desktop/src/main.rs:26–106, 162–210, 519–566|Sibling CLI, selected file mutex, Direct child mutex, clipboard, snapshot, control and connection_probe commands. Config changes use temporary files and persist. ANI shares settings source with CLI.|
|desktop/src/download.rs, categories.rs, src/geodata.rs|GitHub release metadata and asset SHA-256 checks, local geo category reader and complete release discovery. Manual executable selection has a separate trust boundary.|
|src/main.rs, config.rs:120–181, 290–358, 437–577, config_routing.rs:74–185|Private directory, saved profile or converted JSON/VLESS input, validation, generated Xray settings. Ordered rules, DNS precedence, assets, application constraints, direct uplink and sniffing. Xray direct routing differs from standalone ANI Direct.|
|src/manager.rs, manager/tun.rs|Instance lock, temporary configuration guard, child supervision, listener checks, watch state and control IPC. Proxy exposes SOCKS. TUN uses native Xray routes or sing-box gVisor to SOCKS. Endpoint exclusion prevents self-routing for the selected IP.|
|src/dialer.rs, dialer/xhttp.rs, tls.rs|Tokio, Tungstenite, Hyper HTTP/1, bounded tasks, XHTTP driver abort guard, Rustls/native roots or Unix OpenSSL, optional initial-write fragmentation. Xray owns VLESS.|
|src/ani/mod.rs:30–196, settings.rs:76–131|Optional versioned sidecar, 64 KiB limit, typed stage/kind, six-second stage deadlines. Loading validates the whole policy before filtering recovery.|
|src/ani/direct.rs, dns.rs, hello.rs|Loopback TCP listeners, explicit host mappings or public-domain policy, system lookup or Hickory DoH/DoT with bootstrap addresses. No implicit encrypted-to-system fallback. ClientHello parsing shared with recovery.|
|src/ani/recovery.rs:13–135, store.rs:1–181|Strategy policy, serialized cold trial, per-process disk semaphore, cross-process file lock, sync and rename. Maximum 512 entries and 2 MiB, five-minute cooldown, one-hour success freshness.|
|desktop/src/tun_access.rs, install-tun.sh, install-dns.sh|Linux pkexec path, digest check, per-user ACL and CAP_NET_ADMIN on installed core. DNS setup can install packages, enable resolved and install systemd/nftables rules. These are persistent administrative changes.|
|desktop/src/elevation.rs, src/manager/windows.rs and windows/dns.rs|Windows elevated relaunch, Job Object, listener ownership, named pipe and dynamic WFP DNS guard. Native runtime untested.|

Build evidence: separate Rust 2024 packages and lockfiles. Tokio 1.55.1, Hyper 1.13.1, Rustls 0.23.49, Tauri 2.11.6. desktop/build.rs invokes tauri-build. desktop/tauri.conf.json serves local UI with CSP and bundling disabled. README builds both with a common target directory for sibling lookup. Linux desktop depends on GTK/WebKit, Windows on WebView2. No tracked CI workflow or installer bundle. LICENSE contains GPLv3 text. Third-party redistribution review remains pending.

### Existing capability matrix

“Present” denotes source evidence. Runtime scope is limited to the tests below.

|Capability|Direct|Xray|Evidence or missing boundary|
|---|---|---|---|
|Rootless proxy|SOCKS5 and HTTP CONNECT, TCP only|SOCKS with WS or XHTTP|Separate listeners and processes. No global system proxy ownership shown.|
|TUN|No dedicated TUN|Xray or sing-box|Privileged setup, untested here|
|Normal operation|Plain relay available|ANI absent or recovery off|Profile Fragment remains independent|
|TLS handling|Record split or Linux urgent mode on eligible initial bytes|Native first-write fragmentation or Linux urgent retry|Managed XHTTP TLS bypasses native recovery|
|Recovery|Rank TCP candidates|TCP reset/timeout reconnect, configured DNS fallback, eligible TLS retry|No application stream replay. Fragment enabled suppresses TLS retry.|
|Name resolution|Pins, system, DoH or DoT|Agent endpoint lookup and optional static fallback, separate tunnel/client DNS|Direct encrypted resolver does not govern Xray|
|Learning|Address ranking|Strategy counters and cooldown|No general backend registry, version-aware selection, reset UI or full-transfer scoring|
|Diagnostics|Setup results and relay logs|Stage errors, metrics, requests and optional probe|No unified diagnosis of partial bodies, upload or routing interference|
|NullDPI|Native related techniques|Native related techniques|Prior research cites f23ffb7. No linked Go library, subprocess integration or imported tuning database found. No upstream verification in this phase.|
|Windows|Portable code paths, OOB rejected|Rustls and platform supervision|UNTESTED on native Windows|

## Architectural Decisions

Retain the approved hybrid direction, Linux first, rootless default and independent connection and selection modes. No new design or backend was adopted. Recommended review points for later approval:

1. Preserve manager ownership of processes, route exclusions and shutdown. Reuse existing Direct child management, while measuring where the two lifecycles differ.
2. Keep native setup at dialer::transport and Engine::open. Keep client-owned TLS in Direct and Xray-owned TLS opaque. Do not duplicate VLESS, DNS policy, parsers or the existing store.
3. Observe outcomes at Direct relay, WS relay and XHTTP body completion separately from setup. Keep existing v1 files readable. Evaluate selection only after those observations can distinguish failures.
4. Reuse Tauri control and snapshot boundaries. Expose actual readiness and capability limits before treating saved preferences as active behavior.

## Modified Files

Created only docs/adaptive-network/phase-1-audit.md and docs/adaptive-network/progress.md. No files removed. Pre-existing working edits in README.md, desktop/src/ani.rs, desktop/ui/app.js, tests/ani_direct.py, tests/hello.py and tests/loopback.py were preserved. DPI_ENGINE_SPEC.md was already untracked. No commits or dependency changes.

## Test Results

**Local laboratory only.** Linux x86_64, rustc 1.101.0, debug build, local Xray 26.12.22 cb0b20e. Existing fixtures only.

|Command|Observed result|
|---|---|
|`cargo build --offline --locked -q`|PASS|
|`cargo test --locked --offline -q`|PASS 26 unit and 1 Unix lifecycle test|
|`cargo test --locked --offline -q --manifest-path desktop/Cargo.toml`|PASS 6, ignored 1 GitHub release download test|
|`node --check desktop/ui/app.js`|PASS syntax only|
|`ANI_OOB=1 python3 tests/ani_direct.py`|PASS exit 0, urgent byte and intact hello, 16 echo clients. Shutdown deadline message reproduced twice with a deliberately stalled client.|
|`ANI_RESET=1 ANI_OOB=1 python3 tests/loopback.py`|PASS observed TLS Reset, urgent retry and successful echo|
|`ANI_XHTTP=1 ANI_RECOVERY=1 python3 tests/loopback.py`|PASS upload and download assertions. Also emitted a WS setup session-ended event. Cause INCONCLUSIVE.|

tests/hello.py supports observation and reset injection. tests/ani_bench.py is a release benchmark harness, not run. No performance conclusions. **Real networks: UNTESTED.** No ISP, external endpoint, GUI interaction, elevated setup, firewall, TUN, native Windows or long-run leak tests. Earlier documents describe separate runs.

## Risks and Limitations

|Priority|Source evidence and consequence|Uncertainty or later check|
|---|---|---|
|High|direct.rs:111–145 records TCP before relay. recovery.rs:28–85 records success before WS upgrade or HTTP response. A stalled transfer can leave positive history.|Confirmed measurement gap. Quantify with controlled partial transfers.|
|High|manager/tun.rs:80–89 resolves and replaces the endpoint before ANI. A failed initial lookup exits before hostname fallback. dialer.rs:163–170 also bypasses Engine::open for managed TLS.|Confirmed control flow. Determine what UI should advertise for each profile.|
|High|desktop/src/ani.rs:60–89 persists policy before bind and waits on blocking read_line under the mutex in main.rs:201–205. A silent child can block stop and leave saved settings differing from runtime.|Source risk. No hung-child experiment.|
|High|install-dns.sh:6–71 makes persistent host changes. manager.rs:286–320 checks startup. Service teardown does not undo package installation or prior resolver changes.|Rollback after partial setup and coexistence with another VPN remain unverified.|
|Medium|Direct and managed Xray can coexist. Direct sockets use ordinary routing. TUN excludes the selected server, not every Direct destination. Direct and Xray can also request the same port.|Possible recapture or bind conflict. No live route experiment.|
|Medium|store.rs:123–181 uses route and resolver file hashes plus the network label. Scope is recomputed per transaction. IPv6-only changes may be missed. Keys include readable hosts and IPs.|Possible split history during transitions and sensitive local metadata. Review retention.|
|Medium|store.rs rewrites and syncs a complete snapshot under lock. Success writes can outlive the caller. Settings writes use per-UI locking, separate from state locking.|Contention, final-write loss on forced exit or two UI instances overwriting policy are hypotheses.|
|Medium|ani/mod.rs:30–46 validates Direct even when recovery is off. A malformed sidecar can prevent a normal dialer start. app.js:851–905 refreshes Direct status on actions, independently of dashboard polling.|Check invalid-file recovery and stale state after unexpected child exit.|
|Medium|manager.rs:218–255 checks ports before child bind. Ownership checks reduce exposure but cannot reserve the port across processes. Direct loopback has no user authentication.|Shared-host access risk. No demonstrated port takeover.|
|Medium|manager.rs:327–353 retains recent access lines. app.js polls snapshots. dialer.rs:291–304 logs coarse categories. An isolated WS event accompanied the XHTTP pass.|Destination privacy and limited attribution. No causal conclusion from one log line.|

The Direct shutdown deadline bounds draining. It does not establish a process or descriptor leak. Forced termination, orphan handling, rollback and resource trends require separate tests.

## Blockers

No blocker to the audit. Open decisions for later phases include whether Direct should follow an active TUN, how managed TLS limitations should appear, and what evidence qualifies as successful transfer for opaque streams. Native Windows and authorized network environments were not exercised. Existing evidence cannot settle those questions.

## Acceptance Criteria

- PASS for repository inventory, architecture and flow diagrams, module map, capability matrix, technical findings, integration points, risks and test disclosure.
- PASS for Phase 1 scope control. No production edits, new backend, external research or privileged operation.
- PARTIAL for existing diagnostics and adaptive behavior against final project goals. Automatic hybrid selection, complete-transfer validation and transactional rollback remain open.
- UNTESTED for real-network compatibility, privileged recovery and native Windows. Final project acceptance remains pending.

## Proposed Next Phase

After approval only, Phase 2 would compare candidate source revisions, platform support, mechanisms, existing tuning and persistence, licenses, dependencies, tests and suitability. Deliver a cited comparison and disposition for each candidate. No integration in that phase.

## Approval Required

Stopped after Phase 1. Explicit owner approval is required before Phase 2.

# Phase 2 — Existing DPI solutions compared with ANI

## Phase Summary

2026-12-30 · [Specification](../../DPI_ENGINE_SPEC.md) · [Approved Phase 1 baseline](phase-1-audit.md) · [Progress](progress.md)

**Decision for review.** Keep ANI as the baseline. The highest-value comparison is whether independent transfer evidence changes which strategy would win. None of the inspected selection paths establishes both complete delivery and upload integrity for an arbitrary application. Adding another proxy alone would leave that gap open.

Reviewed nine upstream source snapshots in temporary checkouts outside this repository. The eight requested projects are included. Zapret2 was added because Zapret 1 declares end of life and the successor moves policy into Lua. Existing NullDPI packet support also overlaps that lineage. No upstream code was imported, built or executed. No backend has been selected for new integration.

## Verified Findings

**Evidence key.** S = inspected source, D = upstream documentation or metadata, H = engineering hypothesis, U = untested. Capability tables describe S unless marked D. Every proposed connection path, benefit and resource impact is H and runtime compatibility is U. “Absent” means absent from the reviewed path. The evidence register below identifies revisions, source lines, release metadata and issue samples by project. Release tags and default branch snapshots can differ.

### Mechanism matrix against the approved baseline

Direct means the standalone ANI TCP proxy. Xray means the Rust browser dialer path unless explicitly identified as managed TLS. Proxy protocol compatibility alone does not route the dialer's sockets through that proxy.

|Mechanism|ANI coverage and evidence|Equivalent work and real differences|Direct / Xray applicability|Platform and privilege boundary|
|---|---|---|---|---|
|Initial TCP writes|Partial. src/tls.rs:110–157 limits initial writes, with no guarantee about packet boundaries|AutoDPI, NullDPI, GreenTunnel, ByeDPI, SpoofDPI, tpws, Freedom and sing-box vary position, timing or scope. These are one family.|Direct's record split differs from write splitting. Native Xray already has Fragment.|Ordinary stream I/O, rootless. Socket-specific options need separate checks.|
|TLS record reframing|Present in Direct, src/ani/direct.rs:289–311. No equivalent native Xray retry established.|GreenTunnel and sing-box separate record framing from stream segmentation. NullDPI and ByeDPI also handle records. Record boundaries change while handshake bytes can remain identical.|Direct already owns this. Managed Xray TLS is opaque to Rust.|Portable in principle. Initial data size, partial records and peer compatibility constrain it.|
|TCP urgent data|Present on Linux. src/ani/hello.rs:95–201, recovery.rs:13–55. Direct first eligible write versus retry after native TLS reset/timeout with Fragment off.|NullDPI and ByeDPI implement the same urgent-data primitive. Different parsers and trigger policies do not constitute new engines.|Both native paths, no managed TLS hook.|Rootless Linux in ANI. Windows rejected by settings. Inline delivery and absent SNI remain limits.|
|HTTP message handling|Partial. CONNECT negotiation and XHTTP task validation exist. No general plaintext forward proxy rewriting.|GreenTunnel parses repeated requests and body framing. ByeDPI and tpws can modify HTTP fields. This differs from TLS handling.|Possible Direct plaintext scope only. Changing Xray protocol requests risks violating task semantics.|Rootless, depends on syntax and framing rather than OS.|
|Packet-level intervention|Absent as an ANI engine. TUN currently routes traffic.|Zapret and Zapret2 handle intercepted flows. NullDPI packet mode delegates to an external engine. Selected SpoofDPI features use capture and injection. These share packet access but differ in policy and lifecycle.|Could affect both modes and unrelated traffic. Not a plug-in for an AsyncWrite wrapper.|Linux packet privileges and sometimes firewall ownership. Windows driver paths differ. Excluded from rootless evaluation.|
|UDP / QUIC|Absent in Direct. Xray can carry application datagrams without ANI inspecting QUIC.|ByeDPI SOCKS UDP relay differs from SpoofDPI QUIC-aware processing and from packet interception. Blocking QUIC to induce TCP fallback is not QUIC support.|Requires a UDP-capable path. WS/XHTTP native TLS recovery cannot observe a client's QUIC handshake.|UDP sockets can be rootless. Capture, TUN and injection have separate requirements.|
|DNS and address policy|Present. src/ani/dns.rs and direct.rs:95–150 support pins, system or encrypted resolution, filtering and address ranking. Recovery has separate static fallback.|NullDPI DoH and GreenTunnel DNS overlap. sing-box and Xray also own routing-aware DNS. More resolvers introduce ambiguity.|Direct controls its lookups. Xray endpoint bootstrap precedes some ANI logic.|Rootless client lookup differs from system resolver or firewall changes. IPv4 and IPv6 require separate observations.|
|Adaptive choice|Partial. One bounded retry, address ranking, cooldown and freshness. No backend registry.|NullDPI learns per host and tunes globally. ByeDPI caches parameter groups by destination. Zapret learns host policy. Zapret2 rotates strategies. SpoofDPI learns path properties. AutoDPI ranks probes. These optimize different variables.|Both modes can share evidence definitions. Results must retain their mode and observation point.|Rootless for ordinary probes. Passive packet observations may require privilege.|
|Validation and persistence|Partial. src/ani/store.rs:1–181 stores setup events with network scope. No transfer verdict, backend version or user-facing reset workflow.|NullDPI samples a body. AutoDPI checks a response prefix. Xray observes GET response and sing-box tests HEAD. None is interchangeable with a verified transfer.|Direct cannot inspect opaque application bodies. Xray transport completion need not equal application completion.|Application-owned test endpoints can give evidence without elevated capture.|
|Supervision and rollback|Partial. Existing agent and Direct child have distinct owners.|Another daemon adds readiness, port and cleanup obligations. SpoofDPI's bounded drain is a useful comparison. System proxy and packet installers introduce persistent state.|Preserve separate owners. Do not allow a second process to silently acquire routing or DNS ownership.|Rootless subprocess control first. Administrative changes require independent authorization.|

### Candidate fit, incremental value and disposition

All runtime combinations below are **UNTESTED** in this phase. D indicates advertised platform or packaging support. Costs are qualitative workload hypotheses, not measured results. License column refers to the exact files in the register and the distribution review below.

|Candidate|Interfaces, protocols and address families|Platform, privilege, dependencies and cost hypothesis|Direct and Xray fit, value beyond ANI and disposition|License|
|---|---|---|---|---|
|NullDPI|Go HTTP/CONNECT and SOCKS5 CONNECT, TCP, HTTP/TLS, IPv4/IPv6 addressing. No SOCKS UDP. Separate packet mode.|Linux rootless proxy, raw features elevated, Windows CLI unverified. Moderate configuration. Parallel candidate probes create transient listeners and traffic.|Direct comparator for host learning. Xray needs explicit proxy support in its socket owner. Measure false positives and retained good hosts against ANI. **Research reference only** pending clear license.|Top-level grant unresolved|
|Zapret 1|C tpws SOCKS4/5 and transparent TCP HTTP/TLS. nfqws packet TCP/UDP including QUIC. IPv4/6.|Linux explicit proxy potentially rootless. Queue path requires privileges and firewall coordination. Windows packet variant D. High rule and connection tracking overhead potential.|Direct overlaps existing proxy. Xray packet interception would broaden scope. Host-list learning is useful history. **Rejected for new integration** because upstream declares EOL and successor exists.|MIT core|
|ByeDPI|C SOCKS4/5 and HTTP proxy, TCP TLS/HTTP, SOCKS5 UDP, IPv4/6 subject to bind policy.|Linux and Windows build paths, ordinary proxy rootless. Socket behavior varies by OS. Medium to high parameter complexity. Event loop, caches and reconnects consume resources.|Direct comparator for destination cache and fallback. Xray requires explicit routing of the actual upstream socket. Measure retries, stale decisions and concurrent FD use. **Further evaluation required** after issue and version review.|MIT|
|SpoofDPI|Go HTTP and SOCKS5, TCP/TLS, UDP association and QUIC-specific processing, IPv4/6 address handling. TUN distinct.|Linux D, no advertised native Windows build in inspected guide. Rootless basic proxy, packet features privileged. Linux build can omit libpcap. High policy complexity, goroutines and hop cache.|Direct comparator for shutdown and UDP semantics. Xray cannot gain QUIC inspection through a TCP proxy. Measure drain time and UDP relay fidelity. **Further evaluation required** for rootless subset.|Apache-2.0|
|GreenTunnel|TypeScript HTTP forward proxy and CONNECT, TCP HTTP/TLS, IPv4/6 family preferences D. No UDP relay identified.|Linux and Windows packages D. Node ≥24 for CLI, optional desktop runtime. Rootless explicit proxy, OS proxy mutations separate. Medium configuration, runtime heap and buffering costs.|Direct reference for persistent HTTP framing. Limited Xray value because the task contract owns request bytes. Compare keep-alive correctness and memory. **Research reference only** because TLS overlap is substantial.|MIT|
|AutoDPI|Rust fixed TCP listeners to configured upstreams, TLS-oriented probes, no general HTTP/SOCKS or UDP frontend. IPv4, bracket-sensitive IPv6 address formatting U.|Rootless standard sockets. Linux target plausible, native Windows U. Low policy complexity, threads per connection and copy direction.|Useful negative control for probe confidence. Direct loses arbitrary destination selection. Xray fixed forwarding would complicate endpoint identity. **Research reference only** because its success criterion is weaker than ANI TLS verification.|MIT|
|Xray-core|Go SOCKS/HTTP, VLESS, WS/XHTTP, TCP/UDP, IPv4/6, Freedom stream and datagram processing.|Existing Linux/Windows core D. Proxy rootless, native TUN elevated. Complex generated config, mux and transport buffers.|Keep **external executable integration** already present. No Direct dependency. Verify managed versus native TLS ownership and outbound health semantics. A Freedom option does not automatically affect Rust sockets.|MPL-2.0|
|sing-box|Go SOCKS/HTTP, TUN, TCP/UDP, IPv4/6, TLS stream and record options, outbound URL testing.|Linux/Windows D. Explicit proxy rootless, TUN privileged. Build tags and version affect availability. High routing complexity, userspace stack and DNS state costs.|Keep **external executable integration** for current optional TUN. Compare explicit proxy only if it separates framing behavior. Xray over existing SOCKS does not hand sing-box the remote TLS socket. Measure route ownership and startup overhead.|GPL-3.0-or-later plus naming condition|
|Zapret2|C packet engine and Lua policy, HTTP/TLS and UDP/QUIC, IPv4/6. No equivalent standalone CONNECT listener identified.|Linux NFQUEUE or Windows driver path D, privileged. Lua runtime, per-flow state and interception rules create high operational complexity.|Distinct comparison for policy rotation and failure thresholds. Both modes risk unintended capture. **Further evaluation required**, deferred until isolation and authorization. No packet changes proposed here.|MIT core, verify bundled components|

### NullDPI verification

The clean local checkout at `~/nulldpi` matched the fetched default branch at 019f403bdec0f42bac71d27be68cec2d17d43361. The earlier project report cites f23ffb7. The findings here use the newer snapshot.

- **S, learning.** internal/cli/learn.go normalizes host keys, checks available privilege before using learned choices, offers reset and persists the first passing candidate per target. Trials disable prior learned overrides. A failed search continues without writing a new winner, so an old entry may remain. No network fingerprint, version or TTL was found in that memory lookup.
- **S, automatic mode.** probe.go:263–318 invokes host learning, sets the global strategy to neutral and saves configuration. It can restart an existing daemon. That side effect matters for ownership. This is a command-driven sweep, not proof of continuous online optimization.
- **S, tuning.** tune.go:152–310 runs candidate jobs with configurable parallelism (default three), supports cancellation and reports a control site. Ranking favors targets reached, then lower latency. The control is diagnostic, not a required win. Saving the global winner defaults on. Host overrides can still affect subsequent requests.
- **S, evidence quality.** probe.go:103–138 measures time before reading the body, reads at most 32 KiB, rejects read errors and 5xx, allows nonempty 4xx and empty 3xx. A late stall or wrong content can pass. A 32 KiB sample does not prove download completion. No corresponding upload confirmation is required.
- **S, persistence.** config.go and learn.go use separate JSON writes with requested creation mode 0644, subject to umask and parent permissions. ANI's locked, bounded private snapshot already has useful safeguards. Do not import host lists, credentials or global settings. Socket authentication in socks.go illustrates why the exact revision matters.
- **H.** A useful comparison records how often first-pass learning and global tuning disagree with a full-transfer oracle. Do not duplicate its sweep or let two selectors retry the same failure independently.

### Phase 1 limitations revisited

|Confirmed source boundary|Why candidate substitution is insufficient|Proposed observation for later approval, H|
|---|---|---|
|direct.rs:133–145 commits on TCP connect. recovery.rs:28–85 commits before upgrade or body. dialer/xhttp.rs:82–133 accepts a task ahead of remote response.|AutoDPI probe.rs:85–99 accepts a TLS-looking first byte. Xray observer.go:168–176 closes the body. sing-box common/urltest/urltest.go:138 uses HEAD. NullDPI samples a prefix.|Compare setup verdict to exact length, content digest and server-confirmed upload. Include clean EOF, truncation, late stall and error pages. Opaque production sessions without evidence stay unknown.|
|config.rs:106–109 and dialer.rs:158–175 route XHTTP ECH or pin profiles through the local managed bridge. manager.rs:132–172 binds that path to Xray.|A local TCP success does not expose the remote certificate or handshake. Adding an ordinary proxy does not change the TLS owner.|Separate native and managed fixtures. Record which process observed each failure. Preserve verification and never replay a submitted upload.|
|desktop/src/main.rs:195–207 holds the Direct mutex across desktop/src/ani.rs:58–90 including blocking readiness read. Settings persist before bind. UI refresh is action-driven.|A second daemon compounds stale state. SpoofDPI internal/proxy/serve_tcp.go bounds connection drain, which does not solve a blocked startup read.|Measure silent child, port collision, stop during startup, lost parent and unexpected exit. Check saved versus running state, orphan count, FD baseline and stop latency.|
|manager/tun.rs:80–128 resolves and pins one endpoint before recovery. Direct uses normal sockets. config_routing.rs:137–183 binds Xray direct rules separately.|Neither Xray routing rules nor sing-box endpoint exclusion automatically exempt standalone Direct. Bootstrap DNS can fail before ANI fallback.|Map socket owner, route and resolver before and after simulated transitions for each family. Record collisions, double traversal and bypass. No host route experiments authorized.|
|store.rs:34–181 scopes each transaction using a user label and Linux route/resolver file hashes. Address order enters Direct keys. Keys expose endpoint metadata. State limits are 512 entries and 2 MiB.|ByeDPI address cache may conflate shared endpoints. NullDPI hostname memory spans networks. Route snapshots can change mid-attempt or miss IPv6-only transitions.|Test same host/different network, same IP/different host, changed DNS order, backend version change, lock contention and forced exit. Compare stale-hit rate and state size without storing personal identifiers.|
|manager.rs:325–390 and manager/tun.rs:208–234 attempt orderly shutdown. install-dns.sh:6–71 can install packages and enable services. install-tun.sh installs a capability-bearing binary.|Killing a child cannot recover previous package, service or resolver state. Another system proxy or queue installer creates competing owners.|Use simulated failures at each ownership transition first. Compare pre/post state and preservation of unrelated resources. Privileged rollback tests require a separate isolated environment and approval.|

### Maintenance, tests and licensing

D: GitHub metadata marked all nine repositories unarchived at inspection. This is a snapshot, not a maintenance guarantee. Dates below are commit dates, not release dates. Zapret's explicit EOL takes precedence over recent commits. Issue links are test leads, not reproduced defects. Closed issues do not prove any particular binary is fixed.

|Project|Maintenance signal and inspected test infrastructure|
|---|---|
|NullDPI|December snapshot. Go probe, tuning, desync and raw-feature tests. No candidate tests run.|
|Zapret / Zapret2|Legacy EOL versus successor with current commits. blockcheck scripts are active network experiments, not hermetic unit tests. Successor also includes Lua tests.|
|ByeDPI|December snapshot. Build workflows and platform sources. No dedicated unit suite identified in sampled tree. Check closed report #435 against the intended artifact before evaluation.|
|SpoofDPI|December snapshot. Documented separation of ordinary Go, privileged and end-to-end tests. UDP association and TLS tests present.|
|GreenTunnel|October snapshot. Vitest suites for HTTP rewriting and TLS fragments. Windows packaging cleanup remains a review item.|
|AutoDPI|May snapshot. Inline ClientHello tests in src/clienthello.rs. No complete transfer oracle identified in tuner.|
|Xray-core|December snapshot. Go unit and scenario suites under testing/scenarios. Verify exact binary against source before attributing behavior.|
|sing-box|December testing branch. Go TLS fragmentation tests. Stable [v1.14.12 route/conn.go:143–144](https://github.com/SagerNet/sing-box/blob/68c269c0f816ab3740a29f8531ba544e56694506/route/conn.go#L143-L144) uses two booleans. Testing uses a method field. Do not generate configuration from branch names alone.|

**Distribution screening, not legal clearance.** The host [LICENSE](../../LICENSE) contains GPLv3. Preserve executable boundaries and review the actual release archive, dependencies, assets and drivers separately. Merely launching a program does not settle redistribution rights.

- MIT candidates permit reuse subject to retaining copyright and permission notices. Check vendored components independently. NullDPI's upstream/docs/LICENSE.txt names bol-van. No project-wide license grant was located for its Go code. Do not copy or redistribute it without clarification. See [GitHub licensing guidance](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/licensing-a-repository).
- SpoofDPI's Apache-2.0 requires license and applicable notices, modification notices for changed files and review of patent terms. Preserve any applicable NOTICE. Check all dependencies before combining or shipping.
- Xray's MPL-2.0 applies at covered-file level. When distributing executables provide the required source availability information for covered files, including modifications. See [Mozilla MPL FAQ](https://www.mozilla.org/en-US/MPL/2.0/FAQ/).
- sing-box identifies GPLv3 or later and adds a naming/association condition. Review corresponding source delivery, notices and branding before redistribution. No permission to redistribute a composite build is inferred here.

### Source and issue register

Source links pin reviewed commits. The release links are separate metadata from GitHub's latest-release endpoint. The issues feed was sampled, not exhaustively searched. Project documentation supplements code. See also [Xray Freedom documentation](https://xtls.github.io/en/config/outbounds/freedom.html) and [sing-box route action documentation](https://sing-box.sagernet.org/configuration/route/rule_action/).


#### [FossilizedProgrammer/nulldpi](https://github.com/FossilizedProgrammer/nulldpi)

[019f403bdec0f42bac71d27be68cec2d17d43361](https://github.com/FossilizedProgrammer/nulldpi/tree/019f403bdec0f42bac71d27be68cec2d17d43361) · main · 2026-12-02 · [release v1.8.4](https://github.com/FossilizedProgrammer/nulldpi/releases/tag/v1.8.4)

[README.md](https://github.com/FossilizedProgrammer/nulldpi/blob/019f403bdec0f42bac71d27be68cec2d17d43361/README.md) · [upstream/docs/LICENSE.txt](https://github.com/FossilizedProgrammer/nulldpi/blob/019f403bdec0f42bac71d27be68cec2d17d43361/upstream/docs/LICENSE.txt) · [internal/cli/learn.go:46-118](https://github.com/FossilizedProgrammer/nulldpi/blob/019f403bdec0f42bac71d27be68cec2d17d43361/internal/cli/learn.go#L46-L118) · [internal/cli/learn.go:202-255](https://github.com/FossilizedProgrammer/nulldpi/blob/019f403bdec0f42bac71d27be68cec2d17d43361/internal/cli/learn.go#L202-L255) · [internal/cli/tune.go:152-310](https://github.com/FossilizedProgrammer/nulldpi/blob/019f403bdec0f42bac71d27be68cec2d17d43361/internal/cli/tune.go#L152-L310) · [internal/cli/probe.go:103-138](https://github.com/FossilizedProgrammer/nulldpi/blob/019f403bdec0f42bac71d27be68cec2d17d43361/internal/cli/probe.go#L103-L138) · [internal/cli/probe.go:263-318](https://github.com/FossilizedProgrammer/nulldpi/blob/019f403bdec0f42bac71d27be68cec2d17d43361/internal/cli/probe.go#L263-L318) · [internal/cli/config.go:128-215](https://github.com/FossilizedProgrammer/nulldpi/blob/019f403bdec0f42bac71d27be68cec2d17d43361/internal/cli/config.go#L128-L215) · [internal/cli/proxy.go:107-142](https://github.com/FossilizedProgrammer/nulldpi/blob/019f403bdec0f42bac71d27be68cec2d17d43361/internal/cli/proxy.go#L107-L142) · [internal/cli/socks.go:150-191](https://github.com/FossilizedProgrammer/nulldpi/blob/019f403bdec0f42bac71d27be68cec2d17d43361/internal/cli/socks.go#L150-L191) · [internal/cli/desync.go:284-381](https://github.com/FossilizedProgrammer/nulldpi/blob/019f403bdec0f42bac71d27be68cec2d17d43361/internal/cli/desync.go#L284-L381) · [internal/cli/packet.go](https://github.com/FossilizedProgrammer/nulldpi/blob/019f403bdec0f42bac71d27be68cec2d17d43361/internal/cli/packet.go) · [internal/cli/probe_test.go](https://github.com/FossilizedProgrammer/nulldpi/blob/019f403bdec0f42bac71d27be68cec2d17d43361/internal/cli/probe_test.go) · [internal/cli/tune_test.go](https://github.com/FossilizedProgrammer/nulldpi/blob/019f403bdec0f42bac71d27be68cec2d17d43361/internal/cli/tune_test.go)

No issue returned in the sampled all-state feed. This does not establish absence of defects.

#### [bol-van/zapret](https://github.com/bol-van/zapret)

[5fa754d03113d290e6ce30dc9d0d08aa9d481612](https://github.com/bol-van/zapret/tree/5fa754d03113d290e6ce30dc9d0d08aa9d481612) · master · 2026-12-06 · [release v72.13](https://github.com/bol-van/zapret/releases/tag/v72.13)

[docs/readme.en.md:9](https://github.com/bol-van/zapret/blob/5fa754d03113d290e6ce30dc9d0d08aa9d481612/docs/readme.en.md#L9) · [docs/LICENSE.txt](https://github.com/bol-van/zapret/blob/5fa754d03113d290e6ce30dc9d0d08aa9d481612/docs/LICENSE.txt) · [tpws/tamper.c](https://github.com/bol-van/zapret/blob/5fa754d03113d290e6ce30dc9d0d08aa9d481612/tpws/tamper.c) · [nfq/desync.c:380-486](https://github.com/bol-van/zapret/blob/5fa754d03113d290e6ce30dc9d0d08aa9d481612/nfq/desync.c#L380-L486) · [blockcheck.sh](https://github.com/bol-van/zapret/blob/5fa754d03113d290e6ce30dc9d0d08aa9d481612/blockcheck.sh)

[Issue #2180](https://github.com/bol-van/zapret/issues/2180) (closed) — blockcheck prerequisite detection.

#### [hufrea/byedpi](https://github.com/hufrea/byedpi)

[306b65d4acb3d9b1bb253974867287fb677b13be](https://github.com/hufrea/byedpi/tree/306b65d4acb3d9b1bb253974867287fb677b13be) · main · 2026-12-26 · [release v0.17.3](https://github.com/hufrea/byedpi/releases/tag/v0.17.3)

[README.md](https://github.com/hufrea/byedpi/blob/306b65d4acb3d9b1bb253974867287fb677b13be/README.md) · [LICENSE](https://github.com/hufrea/byedpi/blob/306b65d4acb3d9b1bb253974867287fb677b13be/LICENSE) · [proxy.c:934-1000](https://github.com/hufrea/byedpi/blob/306b65d4acb3d9b1bb253974867287fb677b13be/proxy.c#L934-L1000) · [desync.c:398-490](https://github.com/hufrea/byedpi/blob/306b65d4acb3d9b1bb253974867287fb677b13be/desync.c#L398-L490) · [extend.c:45-123](https://github.com/hufrea/byedpi/blob/306b65d4acb3d9b1bb253974867287fb677b13be/extend.c#L45-L123) · [extend.c:350-399](https://github.com/hufrea/byedpi/blob/306b65d4acb3d9b1bb253974867287fb677b13be/extend.c#L350-L399) · [main.c:850-893](https://github.com/hufrea/byedpi/blob/306b65d4acb3d9b1bb253974867287fb677b13be/main.c#L850-L893) · [win_service.c](https://github.com/hufrea/byedpi/blob/306b65d4acb3d9b1bb253974867287fb677b13be/win_service.c)

[Issue #435](https://github.com/hufrea/byedpi/issues/435) (closed) — reported memory safety issue, verify release applicability.

#### [xvzc/SpoofDPI](https://github.com/xvzc/SpoofDPI)

[0ba4b7b1268803c25b0ae6d2f059ea159290fe3a](https://github.com/xvzc/SpoofDPI/tree/0ba4b7b1268803c25b0ae6d2f059ea159290fe3a) · main · 2026-12-13 · [release v1.8.2](https://github.com/xvzc/SpoofDPI/releases/tag/v1.8.2)

[docs/getting-started/introduction.md](https://github.com/xvzc/SpoofDPI/blob/0ba4b7b1268803c25b0ae6d2f059ea159290fe3a/docs/getting-started/introduction.md) · [docs/getting-started/install.md](https://github.com/xvzc/SpoofDPI/blob/0ba4b7b1268803c25b0ae6d2f059ea159290fe3a/docs/getting-started/install.md) · [LICENSE](https://github.com/xvzc/SpoofDPI/blob/0ba4b7b1268803c25b0ae6d2f059ea159290fe3a/LICENSE) · [internal/desync/desyncer_tls.go:83-138](https://github.com/xvzc/SpoofDPI/blob/0ba4b7b1268803c25b0ae6d2f059ea159290fe3a/internal/desync/desyncer_tls.go#L83-L138) · [internal/desync/desyncer_udp.go:51-145](https://github.com/xvzc/SpoofDPI/blob/0ba4b7b1268803c25b0ae6d2f059ea159290fe3a/internal/desync/desyncer_udp.go#L51-L145) · [internal/desync/hop.go:186-225](https://github.com/xvzc/SpoofDPI/blob/0ba4b7b1268803c25b0ae6d2f059ea159290fe3a/internal/desync/hop.go#L186-L225) · [internal/proxy/socks5/handler_udp_assoc.go](https://github.com/xvzc/SpoofDPI/blob/0ba4b7b1268803c25b0ae6d2f059ea159290fe3a/internal/proxy/socks5/handler_udp_assoc.go) · [internal/proxy/serve_tcp.go](https://github.com/xvzc/SpoofDPI/blob/0ba4b7b1268803c25b0ae6d2f059ea159290fe3a/internal/proxy/serve_tcp.go) · [internal/ipv6/ipv6.go](https://github.com/xvzc/SpoofDPI/blob/0ba4b7b1268803c25b0ae6d2f059ea159290fe3a/internal/ipv6/ipv6.go) · [internal/measure/dpi.go](https://github.com/xvzc/SpoofDPI/blob/0ba4b7b1268803c25b0ae6d2f059ea159290fe3a/internal/measure/dpi.go) · [docs/user-guide/quic.md](https://github.com/xvzc/SpoofDPI/blob/0ba4b7b1268803c25b0ae6d2f059ea159290fe3a/docs/user-guide/quic.md) · [docs/user-guide/tls.md](https://github.com/xvzc/SpoofDPI/blob/0ba4b7b1268803c25b0ae6d2f059ea159290fe3a/docs/user-guide/tls.md) · [docs/developer-guide/running-tests.md](https://github.com/xvzc/SpoofDPI/blob/0ba4b7b1268803c25b0ae6d2f059ea159290fe3a/docs/developer-guide/running-tests.md)

[Issue #414](https://github.com/xvzc/SpoofDPI/issues/414) (closed) — page loads versus media failure.

#### [SadeghHayeri/GreenTunnel](https://github.com/SadeghHayeri/GreenTunnel)

[b1cca954e944e5243d71e36a27b1eb3811ffa8cd](https://github.com/SadeghHayeri/GreenTunnel/tree/b1cca954e944e5243d71e36a27b1eb3811ffa8cd) · main · 2026-10-20 · [release v3.0.5](https://github.com/SadeghHayeri/GreenTunnel/releases/tag/v3.0.5)

[README.md](https://github.com/SadeghHayeri/GreenTunnel/blob/b1cca954e944e5243d71e36a27b1eb3811ffa8cd/README.md) · [LICENSE](https://github.com/SadeghHayeri/GreenTunnel/blob/b1cca954e944e5243d71e36a27b1eb3811ffa8cd/LICENSE) · [packages/cli/package.json](https://github.com/SadeghHayeri/GreenTunnel/blob/b1cca954e944e5243d71e36a27b1eb3811ffa8cd/packages/cli/package.json) · [packages/cli/src/core/proxy/connect-tunnel.ts](https://github.com/SadeghHayeri/GreenTunnel/blob/b1cca954e944e5243d71e36a27b1eb3811ffa8cd/packages/cli/src/core/proxy/connect-tunnel.ts) · [packages/cli/src/core/tls/fragment.ts:14-92](https://github.com/SadeghHayeri/GreenTunnel/blob/b1cca954e944e5243d71e36a27b1eb3811ffa8cd/packages/cli/src/core/tls/fragment.ts#L14-L92) · [packages/cli/src/core/http/rewriter.ts:13-110](https://github.com/SadeghHayeri/GreenTunnel/blob/b1cca954e944e5243d71e36a27b1eb3811ffa8cd/packages/cli/src/core/http/rewriter.ts#L13-L110) · [packages/cli/src/core/http/rewriter.test.ts](https://github.com/SadeghHayeri/GreenTunnel/blob/b1cca954e944e5243d71e36a27b1eb3811ffa8cd/packages/cli/src/core/http/rewriter.test.ts) · [packages/cli/src/core/config.ts](https://github.com/SadeghHayeri/GreenTunnel/blob/b1cca954e944e5243d71e36a27b1eb3811ffa8cd/packages/cli/src/core/config.ts)

[Issue #248](https://github.com/SadeghHayeri/GreenTunnel/issues/248) (open) — Windows uninstall residue.

#### [Mehrschad/autodpi](https://github.com/Mehrschad/autodpi)

[0b5b7c52cb239bdbbf3f697376a1f99864ae4f26](https://github.com/Mehrschad/autodpi/tree/0b5b7c52cb239bdbbf3f697376a1f99864ae4f26) · main · 2026-05-30 · [release v0.1.1](https://github.com/Mehrschad/autodpi/releases/tag/v0.1.1)

[README.md](https://github.com/Mehrschad/autodpi/blob/0b5b7c52cb239bdbbf3f697376a1f99864ae4f26/README.md) · [LICENSE](https://github.com/Mehrschad/autodpi/blob/0b5b7c52cb239bdbbf3f697376a1f99864ae4f26/LICENSE) · [src/strategy.rs](https://github.com/Mehrschad/autodpi/blob/0b5b7c52cb239bdbbf3f697376a1f99864ae4f26/src/strategy.rs) · [src/clienthello.rs:190-233](https://github.com/Mehrschad/autodpi/blob/0b5b7c52cb239bdbbf3f697376a1f99864ae4f26/src/clienthello.rs#L190-L233) · [src/forwarder.rs:21-110](https://github.com/Mehrschad/autodpi/blob/0b5b7c52cb239bdbbf3f697376a1f99864ae4f26/src/forwarder.rs#L21-L110) · [src/probe.rs:54-104](https://github.com/Mehrschad/autodpi/blob/0b5b7c52cb239bdbbf3f697376a1f99864ae4f26/src/probe.rs#L54-L104) · [src/tuner.rs:30-117](https://github.com/Mehrschad/autodpi/blob/0b5b7c52cb239bdbbf3f697376a1f99864ae4f26/src/tuner.rs#L30-L117)

No issue returned in the sampled all-state feed. This does not establish absence of defects.

#### [XTLS/Xray-core](https://github.com/XTLS/Xray-core)

[d58322b5b82d05acbc155253b4a953b565caafda](https://github.com/XTLS/Xray-core/tree/d58322b5b82d05acbc155253b4a953b565caafda) · main · 2026-12-30 · [release v26.12.22](https://github.com/XTLS/Xray-core/releases/tag/v26.12.22)

[README.md](https://github.com/XTLS/Xray-core/blob/d58322b5b82d05acbc155253b4a953b565caafda/README.md) · [LICENSE](https://github.com/XTLS/Xray-core/blob/d58322b5b82d05acbc155253b4a953b565caafda/LICENSE) · [proxy/freedom/freedom.go:440-477](https://github.com/XTLS/Xray-core/blob/d58322b5b82d05acbc155253b4a953b565caafda/proxy/freedom/freedom.go#L440-L477) · [proxy/freedom/freedom.go:705-845](https://github.com/XTLS/Xray-core/blob/d58322b5b82d05acbc155253b4a953b565caafda/proxy/freedom/freedom.go#L705-L845) · [transport/internet/browser_dialer/dialer.go](https://github.com/XTLS/Xray-core/blob/d58322b5b82d05acbc155253b4a953b565caafda/transport/internet/browser_dialer/dialer.go) · [app/observatory/observer.go:131-188](https://github.com/XTLS/Xray-core/blob/d58322b5b82d05acbc155253b4a953b565caafda/app/observatory/observer.go#L131-L188)

[Issue #7825](https://github.com/XTLS/Xray-core/issues/7825) (closed) — Linux proxy outbound regression report.

#### [SagerNet/sing-box](https://github.com/SagerNet/sing-box)

[1914b7044e237153661c19205a4f9f9fc525354d](https://github.com/SagerNet/sing-box/tree/1914b7044e237153661c19205a4f9f9fc525354d) · testing · 2026-12-28 · [release v1.14.12](https://github.com/SagerNet/sing-box/releases/tag/v1.14.12)

[README.md](https://github.com/SagerNet/sing-box/blob/1914b7044e237153661c19205a4f9f9fc525354d/README.md) · [LICENSE](https://github.com/SagerNet/sing-box/blob/1914b7044e237153661c19205a4f9f9fc525354d/LICENSE) · [route/conn.go:139-158](https://github.com/SagerNet/sing-box/blob/1914b7044e237153661c19205a4f9f9fc525354d/route/conn.go#L139-L158) · [common/tlsfragment/conn.go:28-119](https://github.com/SagerNet/sing-box/blob/1914b7044e237153661c19205a4f9f9fc525354d/common/tlsfragment/conn.go#L28-L119) · [common/tlsfragment/conn_test.go](https://github.com/SagerNet/sing-box/blob/1914b7044e237153661c19205a4f9f9fc525354d/common/tlsfragment/conn_test.go) · [protocol/group/urltest.go](https://github.com/SagerNet/sing-box/blob/1914b7044e237153661c19205a4f9f9fc525354d/protocol/group/urltest.go) · [common/urltest/urltest.go:94-150](https://github.com/SagerNet/sing-box/blob/1914b7044e237153661c19205a4f9f9fc525354d/common/urltest/urltest.go#L94-L150) · [docs/schema.json](https://github.com/SagerNet/sing-box/blob/1914b7044e237153661c19205a4f9f9fc525354d/docs/schema.json)

[Issue #4875](https://github.com/SagerNet/sing-box/issues/4875) (open) — goroutine retention report.

#### [bol-van/zapret2](https://github.com/bol-van/zapret2)

[2be09e63f9feffca223cb999245d8e2382568940](https://github.com/bol-van/zapret2/tree/2be09e63f9feffca223cb999245d8e2382568940) · master · 2026-12-30 · [release v1.0.9](https://github.com/bol-van/zapret2/releases/tag/v1.0.9)

[docs/manual.en.md](https://github.com/bol-van/zapret2/blob/2be09e63f9feffca223cb999245d8e2382568940/docs/manual.en.md) · [docs/LICENSE.txt](https://github.com/bol-van/zapret2/blob/2be09e63f9feffca223cb999245d8e2382568940/docs/LICENSE.txt) · [nfq2/desync.c:558-586](https://github.com/bol-van/zapret2/blob/2be09e63f9feffca223cb999245d8e2382568940/nfq2/desync.c#L558-L586) · [nfq2/lua.c](https://github.com/bol-van/zapret2/blob/2be09e63f9feffca223cb999245d8e2382568940/nfq2/lua.c) · [lua/zapret-auto.lua:9-110](https://github.com/bol-van/zapret2/blob/2be09e63f9feffca223cb999245d8e2382568940/lua/zapret-auto.lua#L9-L110) · [lua/zapret-auto.lua:160-410](https://github.com/bol-van/zapret2/blob/2be09e63f9feffca223cb999245d8e2382568940/lua/zapret-auto.lua#L160-L410) · [lua/zapret-tests.lua](https://github.com/bol-van/zapret2/blob/2be09e63f9feffca223cb999245d8e2382568940/lua/zapret-tests.lua) · [blockcheck2.sh](https://github.com/bol-van/zapret2/blob/2be09e63f9feffca223cb999245d8e2382568940/blockcheck2.sh)

[Issue #400](https://github.com/bol-van/zapret2/issues/400) (closed) — multi-packet ClientHello handling.

## Architectural Decisions

Preserve the hybrid architecture, Rust management core, Linux-first sequence and later Windows validation. Keep rootless operation as the default. Separate connection mode, transport owner and engine selection. Preserve existing ANI, Xray, Direct and optional sing-box behavior. No new backend, dependency, privileged helper, schema or API is approved by this research.

The useful comparison unit is one mechanism with a known observer. A retry inside a candidate plus ANI recovery could multiply attempts and obscure attribution. Compare independent runs before considering composition. Reuse existing parsers, file locking, lifecycle boundaries and typed stage data where appropriate. An independent diagnostic verdict is justified because none of the reviewed caches describes equivalent end-to-end evidence.

## Modified Files

Created docs/adaptive-network/phase-2-research.md and updated docs/adaptive-network/progress.md. No deletions. Phase 1 report and specification preserved. No changes to production, tests, manifests, lockfiles or system settings. No commit. The six pre-existing tracked edits remain outside this phase.

## Test Results

**Static research checks.** Nine shallow upstream checkouts inspected. Verified the local NullDPI HEAD match, plus the stable sing-box tag separately. Checked all 78 pinned source links against Git objects and line bounds across nine repositories. Compared the tracked working snapshot against the Phase 1 SHA-256 inventory. The inventory matched. These are document and source checks only.

**Laboratory: UNTESTED.** No candidate executable run, benchmark, fault injection, production regression rerun or diagnostic framework implementation. Phase 1 test results remain historical evidence only.

**Real networks: UNTESTED.** No destination compatibility trials or ISP measurements. Public repository retrieval was the only external research activity. No privileged operations.

## Risks and Limitations

- The inspected branches are moving targets. Reconfirm build flags, binary provenance, dependencies, release advisories and license scope before any execution or distribution. Issue samples are incomplete.
- Source-level IPv6 handling does not guarantee every feature works on IPv6. Windows builds and driver paths require separate validation. Costs and expected benefits remain unmeasured.
- External defaults may start network probes, change system proxy settings or write persistent state. Uncontrolled defaults are unsuitable for a controlled baseline.
- A failed probe may indicate DNS, local policy, certificate, route, server or transport failure. It cannot by itself establish interference. Unknown outcomes must remain distinct from failures.

## Blockers

No outstanding blocker for Phase 2 research. NullDPI redistribution rights remain unresolved. Candidate artifact safety, isolated privileged facilities, Windows and authorized external endpoints remain open for later decisions. No authorization for any host network change follows from approving this report.

## Acceptance Criteria

|Requirement|Result|
|---|---|
|Eight named projects plus evidence-based discovery|PASS, nine source reviews|
|Mechanism overlap, partial coverage, platforms, privileges, both modes, incremental value and dispositions|PASS, source-level assessment|
|NullDPI automatic behavior, tuning, persistence and limitations|PASS, source verified|
|Six accepted architectural limitations re-examined|PASS, observations proposed only|
|Repository, revision, path, issue and licensing evidence|PASS for research. Distribution clearance remains open|
|Resource consumption and compatibility|Qualitative assessment only. Runtime and real networks UNTESTED|
|Preserve existing files and phase gate|PASS, documentation only|

## Proposed Next Phase

**Phase 3 would build an independent diagnostic framework first.** The list below prioritizes controlled comparisons, not integrations. Do not run external candidates until the baseline distinguishes failures and the artifact and endpoint are approved. Keep external binaries outside production. Phase 5 remains the integration gate.

|Order|Comparator|Question and decision evidence|
|---|---|---|
|0|Plain local connection, ANI off, Direct and native Xray, then managed Xray|Calibrate the oracle against known clean and failing fixtures. Separate TCP, verified TLS, HTTP, complete transfer and upload outcomes. Record incorrect success counts by observation point.|
|1|NullDPI rootless proxy, only with an authorized local artifact|Does per-host learning beat ANI address ranking on repeated controlled cases? Compare first-pass versus full-transfer winners, especially stalls beyond 32 KiB. If unavailable, retain the prefix test as a fixture without running the project.|
|2|Existing sing-box and Xray binaries in isolated unprivileged proxy mode|Compare equivalent write and record behavior and identify which process actually observes TLS. Measure setup, complete delivery and startup cost. Skip TUN changes.|
|3|ByeDPI after applicable issue and artifact review|Does destination caching help or conflate hosts sharing an address? Count stale decisions, repeated attempts and FD growth.|
|4|SpoofDPI rootless explicit proxy only|Separate UDP relay from TCP fallback and compare cancellation under load. Exclude capture, injection and system configuration.|
|5|GreenTunnel and AutoDPI as optional controls|Use GreenTunnel only for a justified plaintext HTTP framing case. AutoDPI ranks pass rate then best latency, so its early positive signal is a useful negative control. Prefer fixtures if another runtime adds no evidence.|
|Deferred|Zapret2 and legacy Zapret|No privileged trials in the initial queue. Revisit Zapret2 only if rootless evidence shows a distinct gap and isolation is approved. Exclude legacy Zapret from new integration.|

Proposed deliverables are a reproducible fixture suite, failure taxonomy, independent outcome records, diagnostic workflow and limitations report. Cover DNS, routing, local proxy and firewall conditions, TCP resets and timeout, certificate rejection, HTTP errors, incomplete body, failed upload, server errors, loss, latency and IPv4/6. Keep suspected interference and unknown causes separate. Measure stage timing, first byte, complete bytes and integrity, upload receipt, throughput, stability, failure rate, CPU, RSS, descriptors and startup. Record versions, environment, timestamps, attempts and non-sensitive configuration IDs. Store lab and separately authorized real-network evidence independently. No test implementation was started.

## Approval Required

Phase 2 stops here. Explicit owner approval is required before Phase 3.

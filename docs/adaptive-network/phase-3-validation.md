# Phase 3 — Independent diagnostic framework and validation

## Phase Summary

2026-12-30 · [Specification](../../DPI_ENGINE_SPEC.md) · [Approved audit](phase-1-audit.md) · [Approved research](phase-2-research.md) · [Commands and JSON interpretation](diagnostics.md) · [Raw laboratory results](test-results/laboratory/phase-3.json)

Implemented a standalone JSON CLI in the existing Python loopback test suite. The Rust management core, production ANI, UI, engine selection and backend configuration are unchanged. No additional production backend was evaluated or integrated. This phase measures what the current counters mean.

## Verified Findings

**Laboratory observation.** Two repetitions of 14 identical application cases were sent serially through each backend. Each repetition deliberately included four valid transfers and ten negative cases. Direct and native Xray each recorded 28 setup successes in isolated ANI state. Each actually verified 8 transfers. All 20 deliberately failed transfers in each path still produced a setup success. The difference is 20/28 or 71.43 percentage points in this constructed mix. It is not an estimate of failure prevalence, production reliability or the probability of DPI.

|Mode|Trials|Client setup complete|ANI success increments|Transfers verified|Clean controls|
|---|---:|---:|---:|---:|---:|
|Plain IPv4 plus six additional faults per pass|40|28|N/A|8|8/8|
|Plain IPv6|28|26|N/A|8|8/8|
|Direct SOCKS5|28|26|28|8|8/8|
|Xray WS with ANI absent|28|26|0|8|8/8|
|Xray WS with native TLS recovery|28|26|28|8|8/8|
|Xray XHTTP with managed TLS|28|26|0|8|8/8|

**Observation boundaries.** The 26 client setups exclude two intentional certificate name failures. ANI Direct records upstream TCP before application TLS in src/ani/direct.rs:133–145. Native recovery records outer TLS before upgrade and relay in src/ani/recovery.rs:28–85. The fresh-file delta was exactly one for each request on both paths. Delayed writes or multiple events would make that attribution inconclusive. The client can observe inner HTTPS certificate rejection even while the outer WS transport succeeds.

Managed XHTTP used an ephemeral pinned certificate. Its zero ANI increments agree with src/config.rs:106–109 and src/dialer.rs:158–175, where the local bridge precedes native recovery. Zero counters do not measure zero connectivity. Managed XHTTP and native WS also differ in transport, so this comparison cannot isolate a TLS performance effect.

## Architectural Decisions

- Existing tests/loopback.py already generated TLS material, isolated Xray server policies and client profiles. Extracted these into lab_support.py for both callers. Reused the Direct temporary configuration and Linux process sampling patterns from tests/ani_direct.py. Existing echo tests remain separate regression signals.
- The endpoint computes a receipt from received bytes. The client independently checks its intended payload, status, framing, length and digest. A setup milestone, task acceptance, response status and completed application transaction are distinct observations.
- The diagnostic process owns fixtures and children. Readiness waits are bounded, and cleanup closes pipes, waits and escalates only for its own children. A disposable process models cancellation, silent startup and termination after readiness. No production process is deliberately crashed.
- Use the existing standard-library test workflow to keep the observer independent of the code being measured. No Rust dependency, production schema or automatic retry change. No additional privilege. No copied third-party implementation.
- Symptoms and attribution remain separate. A timeout or reset alone has UNKNOWN cause. Explicit evidence mappings are tested without claiming the host firewall or routing was inspected.

## Modified Files

Created tests/diagnostics.py, tests/lab_http.py, tests/lab_support.py, tests/test_diagnostics.py, docs/adaptive-network/diagnostics.md, this report and test-results/laboratory/phase-3.json. Updated tests/loopback.py and docs/adaptive-network/progress.md. No removals. The earlier OOB work in loopback.py remains intact. Other pre-existing edits and untracked specification and reports were preserved. No commit.

## Test Results

**Laboratory.** Linux x86_64, Python 3.14.10, debug dialer, isolated local listeners. Checked the existing archive against the [Xray release metadata](https://api.github.com/repos/XTLS/Xray-core/releases/tags/v26.12.22). The published Linux x64 ZIP SHA-256 matched 70d9c5eaee8950b117c1a00ee118ae1e65d3bfd4217c7447a4b37b0cb9d7d34e. The archived executable and installed file both hashed to 1c5640ac2686869b34620ced0677c46482279bd371fb290dc4bade4a5fec7fcd. No unverified candidate binaries were executed.

|Check|Observed result|
|---|---|
|cargo build --locked --offline, root and desktop manifests|PASS|
|cargo fmt --check, both manifests|PASS|
|cargo test --locked --offline, both manifests|PASS 26 core unit, 1 lifecycle and 6 desktop. One external archive download test ignored.|
|cargo clippy --offline --locked --all-targets -- -D warnings|PASS core. FAIL desktop with three existing collapsible_if diagnostics in desktop/src/main.rs lines 607, 619 and 620. Normal desktop Clippy completed with warnings.|
|node --check desktop/ui/app.js, python3 -m py_compile tests/*.py, python3 -m tabnanny tests, git diff --check|PASS|
|python3 tests/ani_direct.py with and without ANI_OOB=1|PASS both|
|python3 tests/loopback.py with ANI_RESET=1 ANI_OOB=1, separately ANI_XHTTP=1 ANI_RECOVERY=1, separately BACKEND=rustls|PASS all three. Session-ended messages accompanied XHTTP and Rustls runs. No attribution from those logs alone.|
|python3 -W error::ResourceWarning tests/test_diagnostics.py -v|PASS 9. An earlier run exposed a child stdin pipe left open after exit. Fixed in the test runner and added explicit closure assertions.|
|python3 -W error::ResourceWarning tests/diagnostics.py --mode all --repeat 2|PASS all seven modes, 180 application/network observations and 6 lifecycle observations. Expected negative outcomes are included.|

The first development run also caught a missing Direct system_dns field and a reset fixture that produced EOF because of socketserver shutdown order. Both were corrected in fixtures before measurement.

Dialer process samples from the recorded run. Each mode started once. Rates are medians of two healthy HTTP GETs and two confirmed POSTs. The shared server and other child processes are excluded from dialer CPU and memory.

|Mode|Startup ms|Stop ms|CPU % of one core|Peak KiB|FD ready → pre-stop|GET MiB/s|POST MiB/s|
|---|---:|---:|---:|---:|---:|---:|---:|
|direct|10.545|817.142|3.448|17336|10 → 12|158.65|50.17|
|off|81.58|3.251|2.161|21000|14 → 16|24.84|20.98|
|native|91.59|3.224|2.162|21620|14 → 16|23.02|22.85|
|managed|91.725|3.258|1.703|22308|14 → 24|22.38|25.49|

**Real networks: UNTESTED.** The authorized HTTPS workflow was tested with a substituted loopback address and local trust store only. No real-network dataset exists. The CLI keeps those results separate from laboratory output.

## Risks and Limitations

- Two repeats of short debug-build transfers measure fixture behavior. They cannot establish long-term stability, typical Internet throughput or ISP compatibility. Active sessions can still be draining at the pre-stop sample. FD changes alone cannot establish leaks.
- Loopback DNS loss and application delay are controlled simulations, not kernel-wide packet loss or WAN latency. The refusal and queue saturation scenarios depend on Linux behavior. IPv6 was tested on the client fixture only.
- No live firewall, TUN, host routing, system DNS or privileged rollback test was performed. Attribution rules require corroboration. Ordinary network symptoms keep UNKNOWN cause. No interference was inferred.
- The client supports a bounded HTTP/1.1 Content-Length contract rather than arbitrary websites. The real-network path measures the first resolved address over existing OS routing. The dialer's internal DNS and TLS durations remain unobservable at the application socket.
- A free-port reservation is released before a child binds. Run on an isolated development machine. The runner has no authentication boundary against hostile local processes. The active-exit and timeout tests exercise test supervision, not the desktop mutex or its blocking readiness read.
- No external candidate, native Windows or elevated feature was validated. Three pre-existing desktop lint warnings remain. The test runner does not change production selection based on measurements.

## Blockers

No blocker for the local framework. A separately authorized endpoint and network are needed for real measurements. Live routing and firewall tests require isolated facilities and separate approval. Other Xray binaries require independent verification. Desktop strict lint remains blocked by unrelated existing warnings.

## Acceptance Criteria

|Requirement|Outcome|
|---|---|
|Independent CLI, reproducible private fixtures, JSON and documented commands|PASS|
|HTTP and verified HTTPS, length, digest, upload receipt and late stall|PASS|
|Controlled DNS, TCP, TLS, HTTP, content, upload, cancellation, timeout and exit scenarios|PASS|
|Distinguish observation points and quantify setup versus delivery|PASS for measured Linux fixtures|
|Stage timing, CPU, memory, FD, startup, shutdown and throughput|PASS within documented observer scope|
|Routing, firewall and suspected interference attribution|PARTIAL, evidence mappings tested, live causes UNTESTED|
|Local regression checks|PASS except strict desktop Clippy|
|Real network, long-run reliability, privileged operations and Windows|UNTESTED|
|No new production backend, ANI redesign or host network changes|PASS|

## Proposed Next Phase

After approval, Phase 4 would design the modular hybrid architecture around the existing Rust owners. The measured distinction between setup and transfer should inform how the design represents evidence and unavailable observations. The next report should cover ownership, capability boundaries, lifecycle and cancellation, migration, interface proposals and ADRs. No Phase 4 design or production change was started.

## Approval Required

Phase 3 stops here. Explicit owner approval is required before Phase 4.

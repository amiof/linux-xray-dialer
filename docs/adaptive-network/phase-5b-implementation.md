# Phase 5B — Process lifecycle hardening

## Phase Summary

**Incomplete.** Implemented and exercised Linux ownership, interruption, private agent handoff, cleanup and reconciliation. The regression matrix passed within its prior scope. The remaining edge cases below prevent unconditional lifecycle sign-off. No Phase 5C evaluation has run.

## Verified Findings

Baseline HEAD `7a1972ad6323ba2ed2f4b47542142206462d3b0f` plus the approved dirty 5A tree. Before implementation, captured status, sorted tracked and untracked file hashes, the debug CLI and executable digests. [Checks and identities](test-results/laboratory/phase-5b-checks.txt) include the SHA-256 of that manifest and the local Xray 26.12.22 executable. Rechecked the frozen files after editing. Earlier reports, fixtures, profiles, manifests and lockfiles were preserved.

Reviewed the [specification](../../DPI_ENGINE_SPEC.md), [5A implementation](phase-5a-implementation.md), [5B proposal](phase-5b-plan.md), [architecture](phase-4-architecture.md), [contracts](backend-interface.md), [lifecycle](lifecycle-state-machine.md), [migration](configuration-migration.md), [ADR 003](adr/003-lifecycle.md), progress and both prior lab records. Rechecked both Cargo manifests, the changed source paths below, ANI engine and settings, config, Windows job and DNS guards, tests/lifecycle.rs, tests/ani_backend.rs, diagnostics.py, lab_support.py, lab_http.py and the loopback and Direct fixtures.

Originally the desktop held a mutex over launch and read_line. A shared status query could satisfy managed startup. Early returns could bypass explicit child waits. Dropping a JoinSet or aborting a driver did not establish task completion. Baseline runs reproduced launch, stop, restart, simulated cancellation, Direct's deadline and higher managed Xray descriptor counts.

## Architectural Decisions

- **Direct.** One blocking owner thread per worker takes the only Child. A separate settings mutex serializes v1 writes. Controller state records an owner nonce, generation, optional request ID, saved and active revisions and distinct primary and cleanup errors. Revisions describe local saves, not file contents or cross-process epochs. Idle → Starting → Running → CleanupPending → Idle. Stop can skip Running. Cancellation and readiness compete under the same short lock. Duplicate current starts share the generation. Conflicting starts return Busy. A bounded 128-entry history rejects old request IDs. Legacy UI calls omit the ID.
- **Interruption.** The Linux launcher reads at most seven bytes from a per-spawn socket attached to stdout with 25 ms read checks. The protocol remains ready followed by LF. The worker observes stdin at listener acquisition, checks for closure before publication, stops admissions, drains and explicitly joins aborted sessions. The existing two-second drain, deadline log and three-second desktop grace remain. Previously unbounded Direct readiness now uses the existing managed launch envelope of 22 s. A 5.2 s split frame passed. The start waiter allows 26 s, stop allows 4 s. Reap retries retain the child after callers time out. These bounds cover the read and normal cleanup, not an OS call that never returns.
- **Managed.** Linux start and restart reserve launch.lock before validation. Stop targets the reservation's random local listener before using shared IPC. One restart can occupy the launch reservation while waiting for release. Other contenders fail Busy. The agent gets a private inherited socket. The launcher validates a fresh UUID, request UUID and actual child ID echoed on that socket. The agent checks its own PID and replaces inherited stdin with a null descriptor. Commit, acknowledgement and final release separate rollback from independent lifetime. Possession of the private channel authenticates the peer within the local same-user threat model. Status polling cannot confer ownership. The 22 s readiness and 4 s control waits remain. The launcher awaits an unsuccessful child. The handoff never uses a stored PID to signal a process.
- **Cleanup.** Manager retains preflight handles outside cancellable waits. Its post-spawn outcome converges on listener closure, probe cleanup, tunnel termination and reader join, session and HTTP driver shutdown, Xray reap, owned path removal and lock release. The inline access reader has no independent task. Driver guards still request abort. The owning session group retains join handles outside the worker future. Live agents record generation, phase and resource identity separately from health. An unavailable control channel with a held instance lock fails closed. A lost stop response is an error, and a later status can reconcile release. The control path must match the recorded device and inode before crash recovery. Existing Unix file locks remain authoritative. A privileged service or second supervisor would add a competing owner.
- **Compatibility and security.** Existing v1, Direct transformations, TLS ownership, ANI counters, registry and backend choices remain unchanged. No new dependencies. Debug markers require NATIVE_LAB_TRACE and contain only fixed labels and monotonic times. Evidence excludes personal profiles, credentials and process IDs. The diagnostic JSON retains synthetic fixture addresses and ports. Unix state stays in the private application directory. The new launch lock is runtime coordination metadata.

## Modified Files

Changed desktop/src/main.rs, desktop/src/ani.rs, src/main.rs, src/ani/direct.rs, src/manager.rs, src/manager/tun.rs, src/dialer.rs and src/dialer/xhttp.rs. Added desktop/src/ani/slot.rs, src/manager/handoff.rs, tests/process_cycles.py and tests/test_process_lifecycle.py. Updated progress.md. Added this report, [5C plan](phase-5c-plan.md), [checks](test-results/laboratory/phase-5b-checks.txt), [diagnostic JSON](test-results/laboratory/phase-5b.json) and [cycle measurements](test-results/laboratory/phase-5b-cycles.json). No files removed.

## Test Results

**Linux laboratory.** [Commands, exits and selected test names](test-results/laboratory/phase-5b-checks.txt). Locked offline builds, both format checks, strict core Clippy, ordinary desktop Clippy and node syntax passed. Rust moved from 43 passing to 58 passing (41 core units, 3 integrations, 14 desktop). One remote download test stayed ignored. Strict desktop Clippy still reports exactly the three original collapsible-if warnings, now at 611, 623 and 624. Nine diagnostic tests and four handoff integration tests passed. OpenSSL and Rustls WS, reset recovery with and without urgent data, XHTTP upload and download, rejection of an untrusted certificate and Direct both ways passed.

The all-mode repeat-two suite matched all 186 records against 5A, Phase 3 and the fresh pre-edit run. Compared mode, case, attempt, observer, transport owner, failure, expected failure, cause, result, matched, setup_ok, verified and ani_ok_delta. All 48 healthy transfers verified. All 132 deliberate negatives and six lifecycle cases matched. Setup counters remain independent of application completion.

Concurrency tests used barriers, channels, socket pairs, process stdin closure and private handshake milestones. They covered duplicate and conflicting reservations, idle and simultaneous stops, stale transitions, pre- and post-spawn cancellation, silent and malformed frames, EOF, partial and late readiness, slow readiness, private cancellation, lost reply, competing restart reservations, wrong agent, disconnect after bind and acknowledgement, stale socket recovery and preservation of replacements. The Rust test executable impersonated the TUN helper for ready and fatal paths. No TUN was opened. An intermediate false readiness wakeup initially cancelled a healthy agent. Requiring a read result resolved it and the real lifecycle regression passed.

### Timing and resource measurements

Run `python3 tests/process_cycles.py` from the repository root after a locked debug build. DIALER can point at a verified frozen build. Each row describes one new process tree and temporary profile. Four lab workers ran independently. The XHTTP cases each held four negotiated sessions exchanging the same bytes. Measurements use monotonic milliseconds from spawn. The raw JSON records cold and stage descriptor categories, final application byte, peer FIN where observed, stop request, signal or EOF dispatch, pidfd exit observation and wait completion. Debug markers separate cancellation receipt, admission closure and drain, abort and join. Blank observations are unavailable. Zero means a return to starting socket count for Direct or zero active sessions for XHTTP. Quiet adds 150 ms. The held snapshot samples target concurrency and can miss short peaks. Cold Xray counts first appeared in the instrumented run. Values below are minimum / median / nearest-rank p95 / maximum. Small cells have p95 equal to maximum. Forced counts mean harness kills. Incomplete counts include failed exit or surviving control path. PID presence was checked separately.

|Path|Stop policy|n each|5A shutdown ms|5B shutdown ms|5B cancellation latency ms|5A / 5B deadlines|
|---|---|---:|---|---|---|---|
|healthy|immediate|3|0.398/0.494/0.549/0.549|0.428/0.57/1.456/1.456|0.03/0.063/0.164/0.164|0 / 0|
|healthy|complete|3|0.505/2.094/2.125/2.125|0.469/1.43/1.825/1.825|0.04/0.136/0.234/0.234|0 / 0|
|healthy|zero|3|0.701/2.284/2.528/2.528|0.577/2.073/2.104/2.104|0.085/0.313/0.339/0.339|0 / 0|
|idle|immediate|3|2003.564/2003.726/2003.743/2003.743|2002.339/2003.845/2005.819/2005.819|0.022/0.023/0.034/0.034|3 / 3|
|idle|complete|3|0.437/0.452/0.536/0.536|0.342/0.349/1.541/1.541|0.031/0.033/0.146/0.146|0 / 0|
|idle|zero|3|2.065/2.135/2.386/2.386|1.412/2.016/2.056/2.056|0.257/0.277/0.365/0.365|0 / 0|
|stall|immediate|3|902.865/902.904/902.962/902.962|900.924/902.599/902.7/902.7|0.134/0.282/0.311/0.311|0 / 0|
|stall|complete|3|1.177/2.533/2.571/2.571|0.759/2.388/2.45/2.45|0.138/0.569/0.603/0.603|0 / 0|
|stall|zero|3|2.291/2.434/2.474/2.474|0.651/1.726/2.276/2.276|0.124/0.28/0.281/0.281|0 / 0|
|mixed|immediate|3|2003.748/2003.871/2004.001/2004.001|2001.557/2002.716/2003.355/2003.355|0.077/0.197/0.275/0.275|3 / 3|
|mixed|complete|3|2.807/2.847/2.87/2.87|0.59/0.662/2.638/2.638|0.075/0.178/0.555/0.555|0 / 0|
|mixed|zero|3|2.16/2.222/2.394/2.394|0.626/2.165/2.281/2.281|0.086/0.269/0.292/0.292|0 / 0|
|native|zero|30|1.707/6.029/6.713/6.938|1.52/3.475/6.69/7.236|—|0 / 0|
|managed|zero|30|1.863/6.16/6.985/7.078|1.567/4.223/7.666/8.723|—|0 / 0|

|Build|Path|n|Startup ms|Forced|Incomplete|PID still present|
|---|---|---:|---|---:|---:|---:|
|5A|Direct|36|1.597/7.072/8.461/8.712|0|0|0|
|5A|native|30|71.684/88.112/93.893/94.046|0|0|0|
|5A|managed|30|71.868/90.761/98.873/103.81|0|0|0|
|5B|Direct|36|1.532/5.162/8.743/8.802|0|0|0|
|5B|native|30|68.092/84.587/95.758/96.159|0|0|0|
|5B|managed|30|72.109/87.048/96.12/101.118|0|0|0|

|Build|XHTTP|Owner|Cold|Ready|Four held|Zero|Quiet|
|---|---|---|---|---|---|---|---|
|5A|native|dialer|3/3.0/3/4|14/14.0/14/14|22/22.0/22/22|14/14.0/14/14|14/14.0/14/14|
|5A|native|xray|—|9/9.0/9/9|17/17.0/17/17|9/9.0/9/9|9/9.0/9/9|
|5A|managed|dialer|3/3.0/4/4|14/14.0/14/14|22/22.0/22/22|14/14.0/14/14|14/14.0/14/14|
|5A|managed|xray|—|10/10.0/10/10|26/26.0/26/26|10/10.0/10/10|10/10.0/10/10|
|5B|native|dialer|3/3.0/3/3|14/14.0/14/14|22/22.0/22/22|14/14.0/14/14|14/14.0/14/14|
|5B|native|xray|4/4.0/6/6|9/9.0/9/9|17/17.0/17/17|9/9.0/9/9|9/9.0/9/9|
|5B|managed|dialer|3/3.0/3/4|14/14.0/14/14|22/22.0/22/22|14/14.0/14/14|14/14.0/14/14|
|5B|managed|xray|3/4.0/6/6|10/10.0/10/10|26/26.0/26/26|10/10.0/10/10|10/10.0/10/10|

### Interpretation

Direct immediate stop with an open idle peer hit the deadline in 3/3 idle and 3/3 mixed cases per build. No other cell did. The six final cases received cancellation within 0.275 ms and joined within 0.335 ms of abort. A stall released after the remaining 900 ms of the fixture pause produced a median 902.599 ms shutdown. The test harness also waits for that release before checking exit. These samples support bounded session drain as the explanation for the reproduced message. They do not establish the cause of every historical outlier. No drain or kill deadline change is justified. Direct now uses an extra owned duplicate of the cancellation pipe during service.

Rust returned from 22 to 14 FDs in both XHTTP modes. Native Xray went from 9 to 17 to 9, managed from 10 to 26 to 10. The additional held descriptors were sockets. Each mode produced 240 driver starts, 240 abort requests and 240 completion markers across 30 runs. Managed produced 240 bridge-open markers. Completion can precede guard drop. All last driver completions preceded sampled zero, and each shutdown recorded driver group join. This supports a concurrency-related increase. It cannot exclude growth within a long-lived process. The trace tracks aggregate completion and sampled socket closure, without a per-socket mapping to a bridge. Parallel background load and instrumentation limit performance comparisons.

**Real networks, live TUN, host DNS and route changes, elevated execution and Windows execution — UNTESTED.** Only loopback and isolated process fixtures were used.

## Risks and Limitations

- Stop waiters can time out independently of ongoing owner cleanup. A wedged agent that never consumes private EOF can leave the launching command awaiting reap. There is no safe evidence for shortening recovery of real routing state. Startup uses cooperative cancellation between synchronous calls.
- The managed command line generates fresh request identities. It does not replay a supplied cross-process idempotency key. Direct duplicate history is process-local and bounded. The desktop path on Windows retains blocking pipe reads and managed Windows startup retains its earlier shared status flow.
- A failed removal during Drop of preflight or launcher files logs a failure without retaining a retry owner. Live manager control cleanup retries. Crash recovery covers a recorded control socket, not arbitrary abandoned launch sockets, unknown legacy sockets or unconfirmed privileged rollback. Device and inode checks assume a private directory and cannot defend against a malicious same-user path swap.
- Fakes did not inject cancellation at every individual acquisition boundary or prove behavior with an unkillable kernel task. A standalone foreground serve without a private launcher has no private startup stop channel. The existing Windows job and DNS paths require native validation.

### Safe rollback

Drain Direct through aniStop and managed service through stop. Verify generation release and disappearance of owned listeners and children. Keep pending owners alive until reconciled. Restore the paired CLI and desktop from the saved 5A build or reverse only the listed 5B hunks against the frozen working tree. Preserve earlier uncommitted changes, ANI settings, profiles and evidence. Do not reset the repository or unlink an unknown socket. Re-run the baseline matrix before resuming use.

## Blockers

Full acceptance requires demonstrable bounded disposition of a non-cooperating agent, retained cleanup for preflight and launcher deletion errors, complete cancellation-boundary tests and a defined retry contract beyond a single launcher invocation. Forced agent termination while routing ownership is uncertain needs an approved safe policy. Native Windows and live privileged behavior remain outside this laboratory scope.

## Acceptance Criteria

|Criteria|Result|
|---|---|
|1–3 builds, compatibility, regressions|PASS within Linux matrix. Three unchanged desktop lint findings.|
|4 bounded interruption|PARTIAL. Cooperative Linux paths and Direct readiness tested. A non-cooperating agent can extend launch cleanup.|
|5 stale readiness|PASS for tested Linux private channels and generation checks.|
|6 mutual exclusion|PASS for tested reservations and instance locks. Exhaustive acquisition interleavings remain unverified.|
|7–8 reap and observable cleanup|PARTIAL. Exercised child paths reaped. Some Drop-only file failures have no retained reconciliation.|
|9 truthful stop|PASS in tested cases including lost response. Crash and privileged restoration coverage is incomplete.|
|10–11 measurement and oracle|PASS for 192 cycles and 186 semantic comparisons.|
|12–13 v1 and backend boundaries|PASS. No external candidate or selector activated.|

## Proposed Next Phase

[Phase 5C evaluation plan](phase-5c-plan.md) remains conditional on closing or explicitly disposing of these gaps.

## Approval Required

Stop here. Explicit owner approval is required before Phase 5C.

# Phase 4 — Modular hybrid architecture design

## Phase Summary

2026-12-30 · Design for review only · Baseline 7a1972ad6323ba2ed2f4b47542142206462d3b0f plus the approved working tree.

The proposed architecture keeps one owner for each resource. The CLI describes available operations and validates a plan. The existing Direct worker, Xray agent and optional tunnel continue to own their resources. A readiness signal never grants permission to report verified application delivery.

Authority: [specification](../../DPI_ENGINE_SPEC.md), [Phase 1](phase-1-audit.md), [Phase 2](phase-2-research.md), [Phase 3](phase-3-validation.md), [diagnostics guide](diagnostics.md) and [laboratory record](test-results/laboratory/phase-3.json). Earlier ANI phase numbering is independent.

|Design deliverable|Contents|
|---|---|
|[Backend interface](backend-interface.md)|Proposed Rust types, validation, error, capability, health and evidence contracts|
|[Lifecycle](lifecycle-state-machine.md)|State diagram, connection sequences, concurrency, deadlines, cleanup and two investigations|
|[Configuration migration](configuration-migration.md)|Compatibility matrix, schema example, write coordination and rollback|
|[Ownership](adr/001-ownership.md), [evidence](adr/002-evidence.md), [lifecycle](adr/003-lifecycle.md), [compatibility](adr/004-compatibility.md), [trust](adr/005-trust.md)|Proposed decisions, rejected alternatives and consequences|

## Verified Findings

### Current architecture

```mermaid
flowchart TD
    UI[Desktop UI] --> IPC[Tauri commands]
    IPC --> CLI[Sibling CLI]
    IPC --> Launcher[Direct child handle]
    Launcher --> Direct[Direct worker]
    CLI --> Direct
    CLI --> Agent[Managed agent]
    Agent --> X[Xray core]
    Agent --> T[Optional sing-box TUN]
    T --> X
    Agent --> Dial[WS and XHTTP dialer]
    X -->|Local tasks| Dial
    Dial -->|Managed bridge| X
    Dial --> Native[Native transport]
    Native --> Recovery[Optional ANI recovery]
    Direct --> Store[ANI setup statistics]
    Recovery --> Store
    Direct --> Hello[ClientHello helpers]
    Recovery --> Hello
    Lab[Python diagnostics] -->|Loopback client| Direct
    Lab -->|SOCKS client| X
```

Source paths are relative to the repository root. The left two columns below describe inspected code. The final column describes proposed responsibility. This is a logical map, not a request to create every module.

|Source boundary|Existing behavior|Proposed reuse or change|
|---|---|---|
|desktop/ui/app.js:227–247, 438, 831–905 and desktop/src/main.rs:88–161,195–207,552–566|Invoke commands, periodic snapshot, separate ANI state and optional connectivity probe|Keep command names and legacy state. Add optional safe capability and active-generation projections later. No UI-side selection.|
|desktop/src/ani.rs:1–92|Includes shared settings source, saves changes, launches Direct with pipes and waits for ready|Keep one desktop child owner. Make readiness cancellable outside the mutex.|
|src/main.rs:41–147, config.rs:106–181,290–358,437–577|Loads and validates profiles, generates Xray configuration and dispatches commands|Retain sole profile model. Build an immutable plan after validation, before effects.|
|src/config_routing.rs:74–185, geodata.rs|Ordered routes, uplink, assets and application constraints|Retain routing policy authority. Check ownership against requested hooks.|
|src/manager.rs:29–78,124–390,395–455|Child guards, instance lock, local IPC, readiness and handoff|Keep agent supervisor. Add generation-scoped ownership and cleanup reporting here.|
|src/manager/tun.rs:38–231|Resolves endpoint, excludes selected IP, prepares native TUN or supervises sing-box|Keep one tunnel owner. Expose reservations and cleanup obligations.|
|src/dialer.rs:158–290, dialer/xhttp.rs:82–174, tls.rs|Native setup, managed bridge, WS relays, Hyper driver guard, TLS wrappers|Retain protocol and payload ownership. Publish observations only where measured.|
|src/ani/mod.rs:23–196, recovery.rs:13–135|Optional Engine, typed failures, retry and cold trial|Extend Engine with validated handles. Preserve retry eligibility, cooldown and original attempt.|
|src/ani/direct.rs:91–214,258–423, dns.rs, hello.rs|Policy, resolver, address ranking, relay, bounded tasks and initial TLS handling|Keep Direct's client-owned TLS boundary. No second proxy parser or resolver.|
|src/ani/settings.rs:9–131, store.rs:34–181|Strict policy, private bounded setup history and network scoping|Share parsing and locking. Keep outcome semantics and diagnostic provenance distinct.|
|desktop/src/download.rs:65–104, tun_access.rs, install-tun.sh, install-dns.sh|Release digest checks and separate administrative setup paths|Reuse source metadata and validation concepts. Do not silently invoke installers from discovery.|
|src/manager/windows.rs, windows/dns.rs, desktop/src/elevation.rs|Job Objects, named pipes, dynamic WFP protection and elevated relaunch|Contain platform details behind narrow operations. Windows remains untested in this phase.|
|tests/diagnostics.py:48–203,242–366, lab_http.py, lab_support.py|Independent process sampling, controlled transfers, receipts and separate datasets|Offline contract and regression evidence only. No production Python dependency.|

### Evidence checked against the raw record

Seven modes contain 186 observations, of which six are lifecycle cases. The two repeated Direct and native WS runs each contain 28 application attempts, 26 client setups, 28 private-state setup increments and eight verified transfers. All eight clean controls per path passed. Each of the 20 deliberately unsuccessful cases still incremented the setup counter in those paths. Managed XHTTP has eight verified transfers with zero native increments. The counts describe this controlled workload only. A missing observation remains unavailable even if a different layer has data.

Direct's 817.142 ms stop and the managed dialer's 14 to 24 ready-to-pre-stop FD count warrant follow-up. The raw trace also shows managed counts falling from 34 to 14 between adjacent observations. See [investigation plan](lifecycle-state-machine.md#open-investigations-from-phase-3). Neither finding establishes a defect.

## Architectural Decisions

Everything in this section is proposed. No component below has been installed or activated.

```mermaid
flowchart TD
    Request[Existing CLI or desktop request] --> Validate[Shared settings and profile validation]
    Registry[Compiled capability descriptors] --> Plan[Immutable execution plan]
    Validate --> Plan
    Facts[Platform facts and artifact trust] --> Plan
    Plan --> D[Direct owner]
    Plan --> M[Existing managed agent]
    D --> Relay[Direct policy and relay]
    M --> Core[Xray and optional tunnel]
    M --> Transport[Native or managed setup]
    Plan -.-> Future[Qualified future sidecar lease]
    Relay --> Events[Bounded typed observations]
    Transport --> Events
    Core --> Events
    Future -.-> Events
    Events --> View[Redacted status projection]
    Events --> Legacy[Existing setup counters only]
    Python[Independent Python oracle] --> Fixtures[Isolated evidence fixtures]
    Fixtures -.-> Tests[Offline Rust contract tests]
```

The sidecar edge denotes a conditional resource request, never a new supervisor. Only the existing owner acquiring that lease can start or stop it. The statistics arrow denotes existing setup writes at their original call sites. It must not route asynchronous events back into the store or count outcomes twice.

### Minimal module layout

- **src/ani/backend.rs** would contain the single registry, descriptors and pure plan checks. Start within ANI. Split a module only when the first qualified adapter requires it. No dynamic discovery by scanning executable directories.
- **src/ani/observation.rs** would define typed projections of existing Stage and Kind, missing reasons and provenance. Keep existing error formatting at compatibility boundaries. Do not reinterpret recovery state as a health score.
- **src/manager.rs and its current submodules** remain responsible for the managed process graph. A small internal scope helper may centralize deadlines and lease accounting. The Direct desktop slot owns only its worker. Any Direct-specific external dependency belongs to that worker. No cross-process shared Child or background management service.
- **src/ani/settings.rs** remains the dependency-light source shared across packages. Do not import Tokio, manager or TLS runtime types into it. Keep backend descriptors private to the CLI. Desktop consumes versioned data through existing command dispatch, preserving compatibility when advanced commands are absent.
- **No new runtime dependencies.** Both manifests are Rust 2024. Use existing Tokio channels, timeouts, JoinSet, serde, UUID and existing platform bindings in the core. Desktop has Tauri, tempfile and sha2. Core does not directly declare sha2. Do not assume desktop verification proves the identity of a later CLI launch. Resolve this gap before a new external adapter. No new executable is needed for the native compatibility step.

### Platform and privilege boundary

Keep transport policy portable. Use existing cfg-gated implementations at the manager boundary. Prefer small functions over a universal platform object. A future interface could group these contracts when a second implementation needs them:

```rust
trait PlatformOps {
    type ChildIdentity;
    type NetworkLease;
    fn facts(&self) -> PlatformFacts;
    fn owns_listener(&self, child: &Self::ChildIdentity, port: u16)
        -> Result<bool, BackendError>;
    fn reconcile<'a>(&'a self, lease: &'a mut Self::NetworkLease, op: Operation)
        -> Task<'a, CleanupReport>;
}
```

|Concern|Linux first|Windows later|
|---|---|---|
|Control and supervision|Private Unix socket, handle identity, process group and parent-death safeguards|Private named pipe, process handles and retained Job Object|
|Listener evidence|Existing socket ownership checks and actual bind|Existing TCP owner lookup. Validate IPv6 and ACL behavior separately.|
|Platform features|Linux urgent support and optional procfs samples|Reject unsupported urgent requests. Use Unavailable for missing telemetry.|
|Network operations|Existing TUN owners, DNS service and interface checks|Wintun, route APIs and WFP guard. No Linux shell assumptions.|
|Privileges|Ordinary launch by default. Future operation-scoped authorization.|Existing elevated relaunch is legacy behavior. Do not extend it to the general backend manager.|

A future privileged operation requires an explicit, reviewable plan naming resources, expected preconditions, effect, lifetime and undo steps. Approval binds the exact operation, artifact, generation and expiry. Privileged grants cannot be selected by config, cached as an engine preference or inferred from an elevated process. Revalidate after approval. No implicit package installation or system service enabling. Where rollback cannot be guaranteed, refuse automatic application and require a separate administrative workflow.

Only a narrowly scoped helper may apply new privileged mutations after separate authorization. Journal prior state and owned deltas privately, verify after each step, restore in reverse order only when the current state matches the owned change. Preserve unrelated rules and changes by other VPNs. Never flush global tables. Surface partial rollback and retain recovery metadata. A transaction does not cover earlier installer side effects. Implementation and isolated privilege testing belong to a later gate.

### External trust and licensing

Require an artifact record with source URL and revision, release, target, build flags, expected size and digest, digest source, signature status, distribution channel, license review and operator approval. Review provenance independently of a checksum delivered by the same source. Treat missing verification as unavailable. Before version probing or launch, validate trusted path components, ownership and write permissions, match exact bytes and prevent replacement between check and spawn. Prefer a private immutable staged artifact or a platform-supported handle-bound launch. Fail closed where that guarantee is unavailable.

No shell construction. Use fixed argument templates, a minimal explicit environment, private working directory, restrictive files, closed inherited descriptors, bounded log capture, validated loopback endpoints and least privilege. Pass secrets only through protected channels. A command-line version response is compatibility evidence only after trust checks. Test forged readiness, changed bytes, truncated archives, malicious output and unexpected exit with owned fixtures.

Retain the [Phase 2 dispositions](phase-2-research.md). No new license clearance is implied. Review binary, source, dependencies, notices, drivers and redistribution separately. NullDPI's top-level grant remains unresolved. Do not copy or bundle it. Zapret 1 remains excluded. Preserve Xray MPL obligations and review sing-box source delivery and naming conditions before distribution. Launch permission, redistribution rights and host change approval are independent gates.

## Modified Files

Created this report, backend-interface.md, lifecycle-state-machine.md, configuration-migration.md and the five linked ADRs under docs/adaptive-network/adr. Updated progress.md only. No source, test, dependency, configuration or recorded evidence changes. No files removed or commits created.

## Test Results

Design checks only. Recomputed the Phase 3 counts and process samples from the recorded JSON. Checked relative links, headings, fenced blocks, example JSON and diagram structure. Compared pre-existing file hashes, excluding the requested progress update. Mermaid was not rendered. Rust sketches are illustrative and were not compiled. No new laboratory, real-network, privileged, Windows or runtime tests were executed.

## Risks and Limitations

- Timing budgets and cancellation handoff need fault-injection tests. A cancelled caller cannot prove a child exited.
- Port selection races and cross-process edits remain possible. A generation check alone cannot confine a hostile local process.
- Direct sockets may follow a TUN route. Endpoint pinning can bypass fallback before recovery. Do not silently alter routes, DNS ownership or user selection.
- New observations cannot fix legacy network identity or distinguish hidden TLS outcomes. No production reliability estimate is available.
- Technical debt includes the existing blocking Direct readiness read, managed startup handoff, persistent installer effects, private endpoint-bearing legacy state and the three pre-existing desktop Clippy collapsible_if findings at desktop/src/main.rs:607,619,620. None were fixed here.

## Blockers

No blocker to the design review. Before new external execution, resolve trusted verification in the core, artifact distribution rights and a controlled fixture environment. Open decisions include whether Direct must follow or bypass an active TUN, which Windows privilege broker is acceptable, and whether v2 is needed before manual selection. Until resolved preserve existing semantics and reject new requests requiring unsupported guarantees.

## Acceptance Criteria

Phase 4 design coverage is complete for ownership, capability negotiation, lifecycle, compatibility, diagnostic boundaries, privilege separation, rollback and decision records. Runtime acceptance is pending. No new feature, automatic selector or production migration is claimed.

## Proposed Next Phase

**Entry conditions.** Require explicit owner approval of Phase 4 and the named Phase 5 scope. Freeze the working baseline including uncommitted tests. Confirm which existing binaries are verified. Establish rollback to the unchanged v1 path. No new candidate or host privilege is implicitly authorized.

**Incremental validation and exit gates:**

1. Adapt the existing native path first. Verify deterministic registry uniqueness and unsupported combinations, preserve no-file operation, v1 defaults, parsing failures, saved links, ordered routing, DNS policy, ordinary WS, XHTTP and current TUN configuration generation. No runtime v2 write required.
2. Exercise Direct and agent startup, cancellation before and after spawn, repeated stop, concurrent restart, stale events, occupied ports, invalid readiness, unexpected exit, IPC loss, configuration races and failed cleanup. Require owned children reaped or explicitly pending recovery, and no leaked resources after measured quiescence. Follow both [investigations](lifecycle-state-machine.md) before introducing performance gates.
3. Replay sanitized evidence shapes offline. Require missing TLS values to remain unavailable, setup-only rows never to count as verified, an origin mismatch to be rejected and redaction tests to exclude secrets. Repeat the Phase 3 cases separately, with every healthy control verified and every negative case recognized. Compare each observer separately. Do not require identical timing or a fixed production failure percentage.
4. Run existing Rust and desktop tests, formatting, Clippy against the recorded warning baseline, JS syntax, diagnostic tests, loopback OOB and XHTTP regressions. Record command results, raw measurements and limitations. No new lint regressions. Record unavailable platform tests explicitly.
5. Consider one separately approved external comparator only if it addresses a measurable gap. Require source, licensing, provenance, isolated diagnostics and a reversible integration decision first. Reject or defer if benefit is unproven. A negative evaluation is a valid result. No automatic selection, UI redesign or privileged deployment.

## Approval Required

Stop at Phase 4. Phase 5 requires explicit owner approval.

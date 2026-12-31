# Phase 5A — Native backend foundation

## Phase Summary

Implemented a static capability registry, immutable v1 projections and runtime setup evidence within the existing Rust ANI paths. No selection policy, new executable backend, supervisor, privilege mechanism, dependencies, UI or configuration format changes. [Phase 5B plan](phase-5b-plan.md) is documentation only.

## Verified Findings

Baseline HEAD 7a1972ad6323ba2ed2f4b47542142206462d3b0f, Linux x86_64. The working tree already included six tracked edits (README.md, desktop/src/ani.rs, desktop/ui/app.js, tests/ani_direct.py, tests/hello.py and tests/loopback.py), untracked specification, reports, ADRs, lab evidence and diagnostic Python files. Before edits, recorded Git status and file hashes. Verified pre-existing work remained byte-identical except for the requested progress update. No fixtures were edited.

Reviewed [specification](../../DPI_ENGINE_SPEC.md), [audit](phase-1-audit.md), [research](phase-2-research.md), [validation](phase-3-validation.md), [diagnostics](diagnostics.md), [design and ADR index](phase-4-architecture.md), [contracts](backend-interface.md), [lifecycle](lifecycle-state-machine.md) and [migration](configuration-migration.md). Rechecked both Cargo manifests, src/main.rs, config.rs, config_routing.rs, tls.rs, manager.rs, manager/tun.rs, dialer.rs, dialer/xhttp.rs, ANI settings, Engine, Direct, recovery and store, desktop command ownership and the recorded diagnostic data.

The ownership assumptions still hold. Direct owns the outgoing TCP socket and the application owns TLS. Rust owns native WS or XHTTP setup. Managed XHTTP uses the Xray bridge before the native open branch. A subtle compatibility constraint is that the recovery flag still controls error classification for managed HTTP. Removing the Engine just because the bridge owns TLS would change diagnostics.

## Architectural Decisions

### Compiled inventory

```sh
target/debug/native-dialer ani-capabilities
target/debug/native-dialer ani-capabilities ani.recovery
```

The optional ID filters an ordered, duplicate-checked table. Unknown IDs and extra arguments fail before directory initialization. Discovery has no process, executable lookup, network or profile access. Compiled denotes code availability only. It never asserts installation, readiness, authorization or verified delivery.

|ID|Scope and ownership|Supported operations|
|---|---|---|
|ani.direct|Direct worker TCP, application TLS|SOCKS CONNECT, HTTP CONNECT, record split, Linux urgent SNI|
|xray.native|Rust dialer upstream|WS, XHTTP, existing Fragment|
|ani.recovery|Additional native setup operations|Reconnect, configured static DNS fallback, first-write retry or Linux urgent retry|
|xray.managed|Xray owns outer transport and TLS|XHTTP local bridge for ECH or certificate pins|

All rows describe user-level **transport operations**. TUN is an independent ingress requirement delegated to its existing manager. No standalone executable or tunnel registration is implied. UnsupportedOperation and RequiresLinux are distinct from missing configuration. AccessRequirement is separate from OperationIdentity (ID, operation and process-local generation). AuthorizationGrant is non-serializable with no production issuer. A matching identity is required by the grant contract. No new entitlement or permission path exists. The CLI returns fixed metadata only and does not echo arbitrary input.

### Projection and behavior

Plan::direct and Plan::xray take validated inputs and a supplied generation. Their private fields store the applicable operation set, descriptors, ingress requirement and requested recovery state. No file I/O, child, DNS, executable lookup or profile mutation occurs in projection. The caller assigns a process-local sequence at snapshot load. The number is not a persistent revision or cross-process lifecycle token. Existing settings::read, settings::parse and Profile validation remain authoritative.

|Case|Observed or source-verified outcome|
|---|---|
|Missing sidecar or recovery disabled|No active recovery engine. Plain Xray lab controls verified. Missing Direct policy still fails.|
|Direct v1|Existing listener, allowlist, DNS and split/urgent rules retained. Project before resolver creation and bind.|
|Unknown fields, invalid combination or v2|Existing strict settings parser rejects them. CLI negative tests preserve original bytes. No new policy writer.|
|Native recovery with Fragment|Fragment remains on the profile. TCP retry and eligible static DNS remain possible. No TLS retry requested.|
|Managed XHTTP|Bridge only, no native setup hook or TLS timing. Recovery flag retained for HTTP errors. Managed Fragment rejected by profile validation and capability matching.|
|Proxy/TUN and routing|Mode reflected in plan. No generated configuration code changed. Existing routing and DNS unit tests pass. Live TUN UNTESTED.|

Scope is intentionally narrower than the illustrative Phase 4 traits. The existing Engine owns the plan when active. Direct reads its transform flags from the plan. Recovery reads urgent retry eligibility there. The existing monomorphic connector, manager, endpoint selection, cooldown, retry count and data pumps remain in control. No arbitrary engine request or mutating command was added. New inventory queries reject invalid requests before side effects. The legacy agent still loads ANI at dialer startup after core launch. This phase does not move existing startup validation or guarantee that every legacy error precedes spawning.

### Observation boundary

Plan::observe produces fixed-size SetupEvidence with runtime origin, snapshot generation, backend, observer, owner, optional Stage/Kind symptom and unknown attribution. Service running, health, readiness, setup and transfer verification occupy separate fields. A setup site has no application oracle. Transfer stays Unmeasured even after successful TLS. Direct outer TLS timing is Unavailable, native timing Unmeasured and managed timing Opaque. Only observed setup outcomes map back to the legacy transaction input. No opaque observation becomes success by absence of an error. The private record contains no raw profile, endpoint, application data, original exception, key or token. There is no new log stream, diagnostic import or persistent evidence store. Existing setup keys, timestamps and asynchronous success writes retain their semantics.

## Modified Files

- Added [backend.rs](../../src/ani/backend.rs), [observation.rs](../../src/ani/observation.rs) and [CLI integration tests](../../tests/ani_backend.rs), including eight unit tests across the two modules and two integration tests.
- Updated src/ani/mod.rs, src/ani/direct.rs, src/ani/recovery.rs, src/ani/store.rs, src/dialer.rs and src/main.rs.
- Added this report, phase-5b-plan.md, [sanitized checks](test-results/laboratory/phase-5a-checks.txt) and [raw lab JSON](test-results/laboratory/phase-5a.json). Updated progress.md. No deletions or commits.

## Test Results

The baseline checks ran before editing. The full lab reference is the approved [Phase 3 JSON](test-results/laboratory/phase-3.json). Build and test commands below ran from the repository root. For desktop checks append --manifest-path desktop/Cargo.toml before any trailing Rust flags.

|Command|Before|Final|
|---|---|---|
|cargo fmt --check, both manifests|PASS|PASS|
|cargo build --locked --offline|PASS|PASS core and desktop|
|cargo test --locked --offline|26 unit + 1 integration passed|34 unit + 3 integration passed|
|cargo test --locked --offline --manifest-path desktop/Cargo.toml|6 passed, 1 ignored|6 passed, same external archive test ignored|
|cargo clippy --locked --offline --all-targets -- -D warnings|PASS core|PASS core|
|Same strict Clippy on desktop|FAIL at desktop/src/main.rs:607,619,620|Same three collapsible_if errors. Ordinary desktop Clippy passed with those warnings.|
|node --check desktop/ui/app.js|PASS|PASS|
|python3 -W error::ResourceWarning tests/test_diagnostics.py -v|9 passed|9 passed|
|python3 -m py_compile tests/*.py and python3 -m tabnanny tests|Phase 3 reference|PASS|
|git diff --check|No new input required|PASS|

The local Xray SHA-256 matched the Phase 3 verified executable 1c5640ac2686869b34620ced0677c46482279bd371fb290dc4bade4a5fec7fcd before execution. Lab debug dialer SHA-256 a4c0601d20c13051fa5995ae3595efb0d2ec5495d772dd635296d5c9a98cba66 matched the JSON. No new download.

```sh
python3 -W error::ResourceWarning tests/diagnostics.py --mode all --repeat 2
python3 tests/loopback.py
BACKEND=rustls python3 tests/loopback.py
ANI_RESET=1 python3 tests/loopback.py
ANI_RESET=1 ANI_OOB=1 python3 tests/loopback.py
ANI_XHTTP=1 ANI_RECOVERY=1 python3 tests/loopback.py
UNTRUSTED=1 python3 tests/loopback.py
python3 tests/ani_direct.py
ANI_OOB=1 python3 tests/ani_direct.py
```

**Laboratory PASS.** All seven modes passed. Matched all 186 observations against Phase 3 by mode, case, repetition, owner, observer, setup, verification, result, failure and ANI increment. All 48 healthy controls verified. The 132 deliberate network and transfer negatives and six process cases matched expectations. Direct and native each retained 28 setup increments and eight verified transfers. Managed and off retained zero increments. These constructed cases measure semantics, not field reliability.

Both WS engines, both reset recoveries, XHTTP bidirectional exchange, certificate rejection and Direct with and without urgent data passed. Session-ended log events occurred without failing transfer assertions. Both Direct stress runs emitted the shutdown deadline message with the intentional idle client, as in earlier testing. The separate diagnostic Direct stop sample was 867.281 ms. Managed FDs went from 14 at readiness to 24 before stop with a peak sample of 34 and a return to 14. No defect or performance trend is established.

**Real networks, Windows, elevated operations and live TUN: UNTESTED.** No host network changes or external destination trials.

## Risks and Limitations

Compiled capability does not establish runtime reachability. Authorization matching is a type boundary only. Generation does not solve stale process readiness. No production transfer verifier or automatic selector is introduced. Counter success still describes setup. Existing legacy log and state privacy boundaries remain unchanged.

## Blockers

No new failure in the exercised scope. The three existing strict desktop lint failures remain outside 5A. Further lifecycle work requires explicit approval, isolated race fixtures and evidence before changing deadlines.

## Acceptance Criteria

All ten 5A criteria met within the tested scope. The binaries build, current paths pass the comparison, no dependency or v1 schema changed, discovery and plan constraints have focused tests, owners are unchanged, evidence cannot promote setup to verified delivery, and no new external backend or automatic choice is active.

## Proposed Next Phase

See [5B prerequisites and source-specific work plan](phase-5b-plan.md). Rollback of 5A requires stopping only affected test or managed sessions, reversing the six source edits and removing the two new Rust modules and their CLI tests before rebuilding the prior binary. Preserve unrelated working edits. No policy or statistics conversion is required. Retain the reports for audit.

## Approval Required

Stopped after Phase 5A. Do not begin 5B without explicit owner approval.

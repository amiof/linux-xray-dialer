# Backend contracts • Phase 4 proposal

[Architecture](phase-4-architecture.md) · [Lifecycle](lifecycle-state-machine.md) · [Configuration](configuration-migration.md)

**Status.** All interfaces here are proposed sketches, not compiled APIs. Unqualified names such as Profile, Engine, Stage and Kind refer to existing types. Omitted opaque types are described below. No ABI, dynamic loading, service or crate is required.

## Registration and scope

One immutable list of descriptors in the CLI crate, compiled with the product. Each entry has one stable product ID and a factory. Reject duplicate IDs in tests and at registry construction. Never derive IDs from user paths. The desktop queries that list through the CLI instead of maintaining a second registry. Discovery is read-only, bounded and offline. It must not execute a candidate to determine whether it is safe to run.

A backend supplies an operation at a specific boundary. Xray, optional sing-box TUN and the Direct worker already have owners. Describing an existing owner does not transfer its handle. A native strategy may have no child or listener. A platform-specific operation is constrained by its provider and OS. It need not be an executable.

```rust
enum Path { Direct, Xray }                 // Profile.mode still means Proxy or Tun
enum Selection { Disabled, Manual(BackendId), Automatic }
enum Provider { Native, ExistingCore, Sidecar, Platform }
enum Owner { Client, DirectWorker, RustDialer, XrayCore, SingBox, Sidecar }
enum Hook { DirectInitialBytes, NativeSetup, ManagedBridge, Ingress, Route }
enum Protocol { SocksTcp, HttpConnect, Ws, Xhttp, Udp }
enum Family { V4, V6 }
enum Platform { Linux, Windows }
enum Access { User, Approved(OperationId) }
struct Capability {
    path: Path, hook: Hook, owner: Owner, protocol: Protocol,
    family: Family, platform: Platform, access: Access,
    observes: &'static [Point], constraints: &'static [Constraint],
}
struct Descriptor {
    id: BackendId, provider: Provider, capabilities: &'static [Capability],
}
enum Availability { Available, Missing, Unsupported, NeedsApproval, Unverified }
struct Request<'a> {
    path: Path, selection: Selection, settings: Option<&'a Settings>,
    profile: Option<&'a Profile>, generation: u64,
}
```

Each row is a supported **combination**, never a Cartesian product of separate lists. Generate repeated rows from constants. Validate all configured listeners, address families and required hooks together. Constraints include allowed core versions, mutually exclusive options, DNS ownership and required direct socket access. Availability is a snapshot per row with reason and artifact identity. A grant is checked separately at the moment of use. A declaration is neither proof of installation nor runtime test evidence.

|Illustrative entry or operation|Required context|Observation limit and rejection|
|---|---|---|
|ani.direct, plain or record split|Direct TCP via SOCKS or CONNECT, v4/v6, user|Listener and outbound TCP. Split requires an eligible initial handshake. Client owns TLS. No UDP.|
|ani.direct, urgent|Same, Linux only, no record split|No usable SNI means no observed application of the transform. Preserve legacy behavior. Reject unsupported explicit guarantees before start.|
|ani.recovery|Xray WS or native XHTTP, Rust TLS, user|DNS/TCP/TLS setup. Linux urgent retry needs Fragment off. Never advertise retry on managed TLS.|
|xray.managed|XHTTP with ECH or pins, existing Xray|Bridge readiness and HTTP events. No native outer TLS timing or Fragment. Preserve pin checks.|
|xray.tun or singbox.tun|Existing profile chooses one TUN owner, OS-specific authorization|Ingress and route status only. Xray UDP support does not enable Direct UDP.|
|Future sidecar|No enabled rows until separately qualified|Never assume an HTTP proxy owns the Rust upstream socket.|

Linux rows qualify only with matching platform support. Portable Windows rows initially report untested availability separately from actual unsupported operations. Do not disable existing working Windows paths merely because new adapters lack qualification.

## Plan construction

1. Load one immutable generation using the existing parsers. Require a Direct policy for Direct and a validated Profile for Xray. Derive mode, effective transport owner and hook from the profile, including core_tls(). Never infer the path from the selected engine.
2. Resolve legacy intent per the migration matrix. Disabled adds no engine. Manual requires an exact ID. Automatic is reserved and returns SelectionUnavailable until separately approved. No fallback to another mode or implicit privilege elevation.
3. Match every required row and constraint. Detect conflicting listeners, reserved ports, TUN route exclusions, resolver ownership, conflicting transformations and nested retry budgets. Recheck availability, binary identity, permission and actual bind results at acquisition. Unknown route ownership blocks a new route-changing integration. Legacy coexistence remains unchanged with an explicit diagnostic limitation.
4. Return a private, immutable Plan bound to generation, effective owner, matched row IDs, version, verification ticket, network epoch and remaining deadlines. Revalidate on generation change. Only a redacted plan summary crosses IPC. No second deserialized profile or arbitrary command vector.

## Rust lifecycle and data plane

```rust
use std::{future::Future, pin::Pin};
type Task<'a, T> = Pin<Box<dyn Future<Output = Result<T, BackendError>> + Send + 'a>>;

struct Operation {
    generation: u64,
    deadline: tokio::time::Instant,
    cancelled: tokio::sync::watch::Receiver<bool>,
}
trait Backend: Send + Sync {
    fn descriptor(&self) -> &'static Descriptor;
    fn discover<'a>(&'a self, env: &'a Environment, op: Operation)
        -> Task<'a, Inventory>;
    fn validate(&self, request: &Request<'_>, found: &Inventory)
        -> Result<Plan, BackendError>;
    fn initialize<'a>(&'a self, plan: Plan, scope: &'a mut Scope, op: Operation)
        -> Task<'a, Box<dyn Instance>>;
}
trait Instance: Send {
    fn start<'a>(&'a mut self, scope: &'a mut Scope, op: Operation) -> Task<'a, ()>;
    fn ready<'a>(&'a mut self, op: Operation) -> Task<'a, Readiness>;
    fn health(&self) -> Health;
    fn stop<'a>(&'a mut self, op: Operation) -> Task<'a, ()>;
}
trait NativeSetup: Send + Sync {
    fn open<'a>(&'a self, p: &'a Profile, c: &'a tls::Connector, op: Operation)
        -> Task<'a, Box<dyn tls::Stream>>;
}
```

Environment contains platform facts and trusted artifact metadata. Inventory pairs each descriptor row with availability. Scope is a generation-local resource ledger owned by the existing supervisor. Record an acquisition before the next await. Scope::cleanup consumes remaining leases in reverse dependency order and reports every failure. It runs even if initialize never returns an Instance. Existing child handles remain in manager or the Direct launcher. A lease references their owner, never a second kill handle. Readiness contains local checks, timestamp and generation. Health returns an immutable cached snapshot, never waits on a child. A native instance starts by installing validated immutable handles. A sidecar starts through its owner's spawn function and exposes a typed endpoint only after readiness. No shared send-payload method.

Boxed futures allow heterogeneous descriptors without async-trait. Use them at lifecycle boundaries. Keep existing monomorphic Engine::open, TLS connector and Direct upload/relay on hot paths unless profiling justifies indirection. NativeSetup illustrates an optional seam, not a requirement for a route owner. Direct continues to own its parser and byte relay. Each WS/XHTTP request borrows a generation-scoped handle. Only its owner cancels or disposes the shared instance.

## Errors, health and evidence

```rust
enum BackendError {
    Invalid(FieldCode), UnknownId, Unsupported(Constraint), SelectionUnavailable,
    MissingArtifact, UnverifiedArtifact, LicenseBlocked, ApprovalRequired(OperationId),
    Busy, StaleGeneration, BindConflict, Cancelled, Deadline(Step),
    ChildExit(Option<i32>), Transport(Stage, Kind), Cleanup(Vec<ResourceCode>),
}
enum Health { Unknown, Healthy, Degraded(Reason), Unavailable }
enum Point { Listener, LocalControl, Dns, Tcp, Bridge, OuterTls,
             Upgrade, HttpHeaders, Body, Receipt, Process }
enum Missing { NotApplicable, Opaque, NotMeasured, Interrupted, Unsupported }
enum Observation<T> { Observed(T), Unavailable(Missing) }
enum Verdict { Pass, Fail, Partial, Inconclusive, Unsupported, Untested }
enum Attribution { Unknown, LocalFirewall, Routing, SuspectedInterference }
enum Origin { Runtime, Laboratory, AuthorizedNetwork }
struct Evidence {
    provenance: Provenance, point: Point, observer: Observer, owner: Owner,
    elapsed_us: Observation<u64>, bytes: Observation<u64>,
    setup: Observation<bool>, transfer: Observation<Verdict>,
    symptom: Option<(Stage, Kind)>, attribution: Attribution,
}
```

Keep the primary failure and cleanup failures together in an operation outcome. A cancelled wait is not a failed network attempt. Map existing Failure to stage/kind and preserve existing retry boundaries. A new diagnostic symptom code may refine legacy Kind without changing v1 serialization. Retry is decided by existing recovery only before payload submission. Never retry certificate failures or replay requests to improve a score.

Provenance contains schema version, random run and attempt IDs, generation, origin, backend ID and version, opaque configuration revision, network epoch, protocol, family, monotonic offset, UTC timestamp and measurement method. Observer identifies the measuring component. Owner identifies the resource measured, not necessarily the observer. Distinguish application TLS from outer transport TLS by point and layer. A bridge measured by Rust gives OuterTls = Unavailable(Opaque). Missing counters are not a zero duration, failure or success.

|Signal|Permitted conclusion|Excluded inference|
|---|---|---|
|Direct bind or Xray local control handshake|Local readiness at that generation|Internet availability|
|Direct TCP or Engine::open success|Named transport milestone|Successful upgrade, complete body or receipt|
|Hyper body EOF or relay byte counts|Observed stream progress or end|Integrity of opaque user traffic|
|Controlled client checks expected status, length and SHA-256|Verified download for that attempt|Other destinations or future reliability|
|Controlled server receipt matches intended bytes and digest|Verified upload for that attempt|Delivery inferred from local send completion|

The Python schema-1 lab document nests runs and observations. Authorized reports have top-level observations. Proposed offline contract tests map both shapes to the semantics above using sanitized fixtures, reject missing origin or inconsistent parent fields, retain unknowns, and check units and attempt alignment. A matched negative fixture is a passing test with a failed transfer. The CLI never launches Python or reads lab JSON at startup. Keep lab, authorized and runtime evidence physically separate. No importing test rates into ani-state.json. Unknown attribution is the default. Local drop logs or route evidence must match the attempt, and suspected interference requires repeated controlled comparisons. A timeout alone is insufficient.

Use allowlisted structured fields in new events. Example proposed diagnostic projection:

```json
{"schema":1,"run":"r7","attempt":"a2","generation":4,"origin":"runtime","backend":"xray.managed","observer":"rust_dialer","owner":"xray_core","point":"outer_tls","duration":{"unavailable":"opaque"},"transfer":{"unavailable":"not_measured"},"attribution":"unknown"}
```

Use fresh random identifiers in production. Never serialize raw errors, arguments, environment, tokens, keys, TLS material, URIs, user profiles, network names, absolute paths, request logs or message bodies. Existing dashboard access lines and endpoint-bearing state are private legacy surfaces, not event input. No stable destination hash in logs. Bound event size and queue length, coalesce repeated health events and record dropped counts. Preserve terminal status independently of log delivery.

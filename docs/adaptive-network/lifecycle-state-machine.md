# Lifecycle and cleanup • Phase 4 proposal

[Architecture](phase-4-architecture.md) · [Interface](backend-interface.md)

## State ownership

One lifecycle per resource owner and generation. The dashboard holds read-only views. Direct child supervision stays in the desktop launch path when desktop-started. CLI Direct owns its own worker. The managed agent remains independent of the dashboard after launch. A process-local coordinator means the existing owner's event loop, not a new daemon.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Initializing: start
    Initializing --> Starting: plan validated
    Starting --> Ready: required checks pass
    Ready --> Running: publish serving generation
    Running --> Degraded: recoverable service impairment
    Degraded --> Running: service checks restored
    Initializing --> Stopping: cancellation or error
    Starting --> Stopping: deadline or failure
    Ready --> Stopping: stop or lost readiness
    Running --> Stopping: stop or fatal exit
    Degraded --> Stopping: stop or fatal exit
    Stopping --> Idle: clean stop or cancellation
    Stopping --> Failed: fatal error or cleanup incomplete
    Failed --> Stopping: reconcile owned resources
    Failed --> Initializing: explicit retry after clean release
```

Ready means the required local checks passed. Running means the generation is accepting work even with zero sessions. Degraded is a service condition such as loss of the reusable control channel. An individual certificate rejection or unverified transfer does not by itself transition the service. Health is a separate timestamped observation and may remain Unknown while Running. Preserve the existing ready, reconnecting and capacity reporting for legacy clients. Terminal errors survive transition in the last operation result.

## Proposed connection sequences

```mermaid
sequenceDiagram
    participant U as Desktop
    participant L as Direct launcher
    participant D as Direct worker
    participant C as Client
    participant R as Remote
    U->>L: Start with revision
    L->>L: Validate settings and reserve generation
    L->>D: Spawn existing Direct command
    D->>D: Validate snapshot and bind listeners
    alt Bound and generation current
        D-->>L: Local ready
        L-->>U: Publish active generation
        C->>D: SOCKS or CONNECT
        D->>R: Resolve and open TCP
        D-->>C: Proxy response
        C->>D: Application stream
        D->>R: Relay with eligible initial handling
        R-->>C: Response through worker
        Note over C,D: Only the client can verify its application contract
    else Cancellation or startup failure
        L->>D: Close control input and reap
        L-->>U: Cancelled or failed
    end
```

```mermaid
sequenceDiagram
    participant C as CLI
    participant M as Existing agent
    participant X as Xray
    participant D as Rust dialer
    participant R as Remote
    C->>M: Start immutable plan
    M->>M: Lock and validate generated configuration
    M->>X: Start supervised child
    M->>D: Start dialer after listener checks
    D->>X: Upgrade local control
    M->>M: Finish required TUN and DNS checks
    M-->>C: Local readiness
    X->>D: WS or XHTTP task
    alt Managed XHTTP
        D->>X: Open local bridge
        X->>R: Own outer TLS
        Note over D,X: No native outer TLS observation
    else Rust owns outer TLS
        D->>R: Existing native setup
        opt Existing recovery policy allows one retry
            D->>R: Retry setup before payload
        end
    end
    D->>D: Upgrade or HTTP exchange and relay
    Note over D,R: Stream progress cannot certify application delivery
```

## Concurrency and cancellation

- Attach a boot nonce, generation and request ID to commands. Serialize mutations per owner. Use a bounded command queue and a separate watch cancellation signal so stop never waits behind a full start queue. Duplicate request IDs return the existing operation status. Conflicting starts return Busy. Stop while idle succeeds. Concurrent stops join one cleanup. Restart waits for clean stop and uses a fresh revision. A stale callback cannot publish readiness or signal another generation.
- Hold the desktop mutex only to reserve or read a slot. Move the unique Child into the launcher's operation, publish only status and a cancellation sender. Replace the blocking read under the mutex with an interruptible, length-limited handshake. On Linux use a nonblocking pipe with bounded polling. Windows needs cancellable pipe I/O or a contained reader with guaranteed handle closure. A timeout around spawn_blocking alone cannot cancel a blocking read.
- For Xray retain the manager lock and private IPC. Before the current late control bind, the launching CLI needs a private startup cancellation channel or equivalent owned handle. The launcher remains responsible until an authenticated local handoff for that generation. An unrelated agent responding to status cannot satisfy readiness. After handoff, closing the desktop should not stop the independent agent. Closing the Direct parent input retains its current stop meaning.
- Serialize cross-process settings commits via a short stable writer lock and revision check. Never wait for child I/O, a task join or network access while holding that lock. Keep the existing ANI statistics lock independent. Direct workers in separate processes may coexist only with disjoint resources. Actual bind is authoritative. Never evict a listener because a port is busy.
- Pass absolute monotonic deadlines down the operation. Check cancellation before and after each acquisition and before publishing. Use Tokio select with cancellation precedence and watch channel closure as cancellation while attached. Stop admits no new sessions. Preserve the 256-session bounds. Retain join handles for readers, drivers and pumps. Aborting a wait is not proof a process exited.

### Proposed budget policy

|Operation|Existing evidence|Proposal for later validation|
|---|---|---|
|Direct startup|desktop/src/ani.rs:77–89 reads one line without a deadline|5 s from spawn request, cap readiness line at 64 bytes. Reject EOF, malformed reply or stale generation.|
|Agent startup|src/manager.rs:179–292 has 8 s validation, 5 s listener, 6 s control and 5 s DNS checks. start polls 220 times at 100 ms plus query time.|One 22 s launcher deadline after any explicit preflight. Use the smaller of remaining time and existing sublimits including optional 8 s tunnel startup. Validate slow valid profiles before enforcing.|
|Direct shutdown|src/ani/direct.rs:416–423 drains for 2 s. Desktop closes stdin and waits 3 s.|Retain drain and parent grace. Reserve an additional 2 s for forced termination and reap.|
|Managed shutdown|src/manager/tun.rs:216–231 allows 1 s graceful stop. manager.rs:376–386 allows 2 s for Xray.|5 s aggregate with reverse cleanup, platform-specific signaling and reserved reaping time. Align the caller's current 4 s response timeout before exposing this budget.|

These values are candidates for testing. Keep existing behavior until compatibility and slow-path checks pass. If cleanup exceeds its deadline, return CleanupPending with a retained owner and block a conflicting start. Never silently detach, claim success or wait forever on the caller thread.

## Resource ledger and failure policy

1. The owner registers its instance lock, configuration handles, temporary files, pipes, IPC endpoint, child or job handle, listener guards, driver tasks, route and DNS leases at acquisition. Register compensations before publishing side effects. On partial initialization the same ledger covers the acquired subset.
2. Freeze admissions and invalidate pending readiness. Cancel new work, drain existing sessions within budget, then abort and join remaining tasks. Stop the dependent tunnel before Xray. Keep DNS protection through route teardown. Release only matching owned changes after verifying current state. Stop sidecars after their last consumer. Continue cleanup after individual failures.
3. Reap children using retained handles. Close and join pipe readers, remove owned temporary files and IPC endpoints, release the instance lock last. A drop guard is a last resort, never the sole async cleanup mechanism. Preserve primary and cleanup errors separately. Return a final stop acknowledgement only after confirmed disposition.
4. On child exit, stop dependent paths and mark Failed after cleanup. No new automatic restart loop. On network change, increment the observation epoch, mark previous health stale, revalidate affected dependencies and request an explicit restart when ownership or routes would change. Do not change mode or initiate privileged remediation.
5. After a crash, inspect only private ownership records under lock. Compare boot identity, process creation identity, resource generation and current state. Never signal by stale PID alone. Quarantine ambiguous records for explicit recovery. A helper's undo journal must survive frontend loss. Recovery of an already authorized transaction cannot authorize unrelated mutations.

## Open investigations from Phase 3

**Direct stop.** The [lab JSON](test-results/laboratory/phase-3.json) records 817.142 ms from the Python stop helper, 10 FDs ready and 12 before stop. The second stall sample reached 14 then returned to 12. The server sleeps 1.5 s after sending a prefix while the client waits 0.6 s (tests/lab_http.py:93–96,311). A residual wait near 0.9 s minus later requests is consistent with the two-second drain. This is a hypothesis. The helper also samples process state, closes stdin and waits. The measurement is not GUI latency.

**Managed descriptors.** The dialer starts at 14 FDs, reaches 24 before the first truncate case, falls to 14 during that case, reaches 34 before the second truncate, falls to 14 again and ends at 24. Each truncate took about two seconds. The samples are from the Rust process, excluding Xray. Pending bridge sockets, task lifetime or delayed closes are plausible. src/dialer/xhttp.rs:144–174 drops a driver guard that requests abort. It does not establish when every descriptor closes. These snapshots establish neither a leak nor its absence.

**Proposed experiment, not run.** Repeat randomized healthy-only, stall-only, early-close and mixed cases with fixed concurrency. Compare immediate stop to stop after the fixture pause and after zero active tasks. Record cancellation, last byte, half-close, task join, driver exit and process reap separately. Sample descriptor counts by type and owner at ready, peak, zero sessions and after bounded quiescence across repeated cycles. Compare native and managed XHTTP with the same workload to remove the WS difference. Retain only counts. Escalate if the post-drain baseline grows across cycles or healthy shutdown repeatedly exceeds budget. Do not shorten grace or change transport behavior on this evidence alone.

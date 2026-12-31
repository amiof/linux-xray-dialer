# Phase 5C — Controlled evaluation plan

**Unapproved. No candidate has been evaluated in this phase.**

## Entry gate

1. Review the [5B limitations](phase-5b-implementation.md#blockers). Resolve or explicitly defer each under a stated scope. Require single-owner cancellation and release evidence for any path under evaluation.
2. Obtain explicit owner approval naming the candidate, binary, workload and laboratory scope. Carry forward the [Phase 2 source and licensing dispositions](phase-2-research.md) and [Phase 4 contracts](backend-interface.md).
3. Record source URL and revision, package origin, release signature or approved digest, license and redistribution restrictions. Reject an unverifiable artifact. Keep it outside the product and do not fetch or execute it implicitly.

## Proposed procedure

- Freeze the approved tree and binaries. Repeat the loopback oracle and lifecycle tests. Require all 186 expected observations, 48 verified controls and no new lint failures. Identify actual owners and opaque stages.
- Compare one approved rootless implementation at a time. First consider the previously prioritized NullDPI local proxy only if its artifact and terms are approved. Otherwise retain a fixture-only comparison. Existing Xray and sing-box proxy comparisons follow only for distinct questions. Preserve Phase 2 review gates for later candidates. No TUN, capture, privileged changes or automatic selection.
- Use private directories, explicit argument vectors, isolated loopback fixtures and independent child ownership. Record readiness, cancellation, failure after spawn, stale responses, cleanup and port release. Reject runs with missing provenance, pending resources, invalid certificates accepted or unexpected external traffic.
- Match concurrency, case order, body digests, upload receipts and repetitions across controls. Separate cold from repeated requests. Report setup-only positives, verified completion, failure classifications, throughput, CPU, memory, FD categories and latency distributions. Preserve UNKNOWN and INCONCLUSIVE. Test shared-address behavior and late stalls without importing results into runtime history.
- Compare measured differences with within-control variance and the added maintenance and licensing cost. Keep an equivalent implementation out unless the data establish distinct value. Treat laboratory evidence separately from any independently authorized field study.

## Deliverables and exit

Produce a source and provenance ledger, reproducible commands, sanitized raw JSON, comparison tables, lifecycle and licensing findings, regression deltas, limitations and a retain, defer or reject recommendation. Restore only owned resources. Stop for owner review before any integration, publication or subsequent phase.

# ADR 003 — Serialized ownership and bounded cancellation

Status: proposed in Phase 4.

**Context.** A blocking readiness read under the Direct mutex can prevent stop. The managed launcher hands off to an independent agent. Shutdown must also cover partial acquisition.

**Decision.** Serialize mutations per owner, identify generations, provide out-of-band cancellation and retain a reverse-order cleanup ledger. Scope failure never authorizes termination of an unrelated process.

**Alternatives.** A global lock would stall unrelated paths. Timing out a blocking worker without reclaiming its child can leave orphaned work. Relying on destructors alone cannot await cleanup.

**Consequence.** Restart can remain blocked in reconciliation. This costs availability but avoids double ownership. Budget values require slow-path tests.

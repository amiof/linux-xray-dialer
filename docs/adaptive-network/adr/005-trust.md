# ADR 005 — Qualify artifacts and authorize operations independently

Status: proposed in Phase 4.

**Context.** Release downloads check asset digests. Manually selected executables and elevated setup have different trust boundaries. Phase 2 did not clear every candidate for redistribution.

**Decision.** Separate artifact verification, license review, runtime compatibility and operation-specific consent. Keep the ordinary management process unprivileged. Limit any future helper to validated reversible operations.

**Alternatives.** A trusted path alone cannot establish identity. A verified digest cannot grant a license or permission. Elevating the whole application expands the effect of unrelated failures.

**Consequence.** An otherwise useful backend may remain unavailable. Phase 5 must resolve verification mechanics before new executable launch. Privileged implementation remains separately gated.

# ADR 002 — Record only observable milestones

Status: proposed in Phase 4.

**Context.** Each of two ANI paths counted 28 setup successes and eight verified transfers in a deliberately fault-heavy lab workload. Managed TLS recorded no native counters.

**Decision.** Keep legacy setup statistics. Model health, readiness, evidence verdict and attribution separately. Carry provenance and explicit missing values. Use the independent Python oracle for offline contract fixtures only.

**Alternatives.** Replacing setup counters with transfer scores would silently change v1 semantics. Inferring success from byte counts or embedding Python in the desktop would add uncertainty or runtime coupling.

**Consequence.** Opaque sessions often lack a transfer verdict. That is correct. Future selection must tolerate insufficient evidence and cannot train on laboratory results.

# ADR 004 — Project v1 intent before introducing v2

Status: proposed in Phase 4.

**Context.** ANI settings deny unknown fields. Two packages consume the same source. The profile TLS backend and ingress mode already have unrelated meanings.

**Decision.** Keep v1 and its outcome store unchanged. Reserve opt-in v2 for choices that cannot be expressed today. Require reader negotiation, approval, private backups and revision-checked rollback.

**Alternatives.** Adding v1 keys breaks existing readers. Another writable policy file risks divergence. Automatic conversion makes binary rollback unsafe.

**Consequence.** New features may be unavailable during mixed-version operation. Revisit after round-trip and crash recovery fixtures pass.

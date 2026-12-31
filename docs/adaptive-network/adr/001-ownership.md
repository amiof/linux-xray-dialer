# ADR 001 — Extend the existing owners

Status: proposed in Phase 4.

**Context.** manager.rs already supervises Xray, tun.rs owns the optional tunnel, and desktop/src/ani.rs owns the desktop Direct child. Direct CLI also works independently.

**Decision.** Use one compiled descriptor list in the CLI. Give each existing owner a generation-local scope. Delegate lifecycle through typed adapters and keep data operations specific to their transport. Separate connection path, ingress, TLS owner and selection.

**Alternatives.** A new central daemon would add IPC, a competing lifecycle and a new failure domain. A universal byte-stream trait cannot faithfully represent a route owner. Dynamic plugins add ABI and trust concerns without a demonstrated need.

**Consequence.** Existing behavior stays local. Cross-process resource checks and version negotiation require explicit tests. Revisit only if multiple applications need shared long-lived ownership.

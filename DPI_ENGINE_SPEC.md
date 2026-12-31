# Adaptive DPI Bypass Engine — Research, Architecture, Testing, and Implementation

## 1. Role

Act as a senior systems software engineer, Rust architect, Linux networking specialist, network protocol researcher, and security engineer.

Your responsibility is to research, design, test, and incrementally implement a production-quality Adaptive DPI Bypass Engine for an existing desktop application.

Approach this task as a research-driven engineering project, not a simple feature implementation.

Prioritize:

- Correctness
- Evidence-based engineering
- Network compatibility
- Connection reliability
- Security
- Performance
- Maintainability
- Modularity
- Cross-platform extensibility
- Backward compatibility
- Minimal unnecessary dependencies

Do not make assumptions about the existing implementation before inspecting its source code.

---

## 2. Project Context

Main project:

https://github.com/amiof/linux-xray-dialer

Current DPI reference project:

https://github.com/FossilizedProgrammer/nulldpi

The application currently provides two DPI-related connection modes:

1. Direct DPI Bypass without requiring an Xray VPN configuration.
2. Xray combined with DPI Bypass.

The existing implementation works on some networks but fails on others.

The objective is to improve compatibility across different ISPs, network environments, and DPI implementations by researching, evaluating, and integrating multiple complementary approaches.

The final solution must not depend exclusively on NullDPI.

Investigate the existing Adaptive Network Intelligence (ANI) subsystem and extend it where appropriate instead of creating an unnecessary parallel architecture.

Treat the actual repository source code as the authoritative source of truth.

---

## 3. Approved Architectural Decisions

The following decisions have already been approved by the project owner:

| Requirement | Decision |
|---|---|
| Implementation architecture | Hybrid |
| Core implementation language | Rust |
| Primary platform | Linux |
| Secondary platform | Windows |
| Default privilege level | Rootless |
| Elevated operations | Supported when necessary |
| Engine selection | Automatic and manual |
| Existing DPI functionality | Preserve |
| Existing Xray functionality | Preserve |
| Testing | Controlled laboratory and real networks |
| Execution workflow | Phased implementation with approval gates |

Hybrid architecture means:

- Native Rust implementations where technically appropriate.
- External executable integrations where they provide meaningful advantages.
- Platform-specific implementations when required.
- Shared interfaces and lifecycle management across all implementations.

Do not rewrite working external implementations in Rust merely for language consistency.

---

## 4. Mandatory Execution Protocol

Execute this project in sequential phases.

At the end of every phase:

1. Produce a detailed report.
2. Present findings and supporting evidence.
3. Explain architectural decisions.
4. Identify unresolved questions.
5. List modified files, if applicable.
6. Report tests and their actual results.
7. Describe risks and limitations.
8. Present the proposed next phase.
9. Stop and wait for explicit approval.

Never automatically proceed to the next phase.

Do not modify production source code during the initial research and planning phases.

Do not perform privileged operations, modify system networking, install system-wide dependencies, or alter firewall rules without explicit authorization.

Never fabricate research findings, benchmark results, or network test results.

---

# Phase 1 — Complete Repository Audit

Before proposing implementation changes, inspect the entire existing project.

Review:

- Repository structure
- README and documentation
- Cargo manifests and dependencies
- Rust backend
- Frontend architecture
- Tauri commands and events
- ANI subsystem
- Existing DPI implementation
- NullDPI integration
- Xray lifecycle management
- Direct connection mode
- Xray connection mode
- Proxy configuration
- TUN integration
- DNS handling
- Routing implementation
- Process management
- Privilege management
- Configuration persistence
- Error handling
- Logging
- Existing tests
- Build and packaging workflows
- Linux-specific code
- Windows-specific code

Identify how the current DPI subsystem interacts with the rest of the application.

Trace the complete connection lifecycle from the UI to the network layer.

Identify:

- Existing reusable components
- Architectural coupling
- Missing abstractions
- Potential resource leaks
- Race conditions
- Process lifecycle problems
- Routing conflicts
- DNS conflicts
- Platform-specific limitations
- Technical debt
- Existing functionality that must not be duplicated

Inspect relevant Git history when necessary.

Produce:

- Current architecture diagram using Mermaid
- Current connection flow diagrams
- Module dependency map
- Existing capability matrix
- Technical findings
- Recommended integration points
- List of architectural risks

Do not implement anything during this phase.

**STOP AND WAIT FOR APPROVAL.**

---

# Phase 2 — Research Existing DPI Solutions

Research the source code, documentation, architecture, supported platforms, maintenance status, and licensing of relevant open-source DPI projects.

Initial research candidates:

- NullDPI  
  https://github.com/FossilizedProgrammer/nulldpi

- Zapret  
  https://github.com/bol-van/zapret

- ByeDPI  
  https://github.com/hufrea/byedpi

- SpoofDPI  
  https://github.com/xvzc/SpoofDPI

- GreenTunnel  
  https://github.com/SadeghHayeri/GreenTunnel

- AutoDPI  
  https://github.com/Mehrschad/autodpi

- Xray-core  
  https://github.com/XTLS/Xray-core

- sing-box  
  https://github.com/SagerNet/sing-box

This list is not exhaustive.

Discover additional relevant projects when justified by technical evidence.

Do not rely exclusively on README files. Inspect relevant implementation files and official documentation.

For each candidate, investigate:

- Underlying network mechanisms
- Implementation architecture
- Supported protocols
- TCP and UDP compatibility
- IPv4 and IPv6 compatibility
- HTTP and TLS compatibility
- Rootless operation
- Elevated operation
- Linux compatibility
- Windows compatibility
- Proxy interfaces
- Xray integration feasibility
- Runtime dependencies
- Resource consumption
- Configuration complexity
- Maintenance status
- License compatibility
- Known limitations
- Existing test infrastructure

Identify overlapping mechanisms across projects.

Distinguish genuinely different network approaches from different implementations of the same mechanism.

Investigate existing automatic configuration, strategy evaluation, and learning capabilities before proposing new implementations.

Verify the current capabilities of NullDPI, including any existing tuning, learning, automatic selection, and configuration persistence features.

Do not duplicate capabilities already provided by existing components unless there is a documented technical reason.

Produce a comparative research matrix and cite exact source files, repository revisions, documentation, and relevant issues.

For each candidate, recommend one of:

- Native integration
- External executable integration
- Research reference only
- Further evaluation required
- Rejected with documented justification

Do not integrate or copy third-party code during this phase.

**STOP AND WAIT FOR APPROVAL.**

---

# Phase 3 — Network Diagnostics and Experimental Framework

Design and implement an independent network diagnostics framework before integrating additional production backends.

The framework must distinguish between:

- DNS resolution failure
- TCP connection failure
- Connection timeout
- TLS handshake failure
- Certificate validation failure
- HTTP protocol failure
- Incomplete response body
- Upload failure
- Server-side failure
- Routing failure
- Proxy configuration failure
- Local firewall interference
- Suspected network interference
- Unknown failure

Do not classify every connection failure as DPI interference.

A successful TCP connection, TLS handshake, or HTTP status code alone is insufficient evidence of successful communication.

Measure:

- DNS resolution time
- TCP connection time
- TLS handshake time
- Time to first byte
- Complete response transfer
- Upload completion
- Download throughput
- Upload throughput
- Connection stability
- Failure rate
- CPU utilization
- Memory consumption
- Backend startup time

## Controlled Laboratory Testing

Create a reproducible laboratory environment using appropriate isolated networking facilities.

Potential facilities include:

- Linux network namespaces
- Virtual network interfaces
- Local HTTP and HTTPS servers
- Controlled proxies
- Network impairment simulation
- Containers or virtual machines
- Packet capture for authorized test traffic

Use controlled endpoints and reproducible scenarios.

Evaluate behavior under:

- Normal network conditions
- High latency
- Packet loss
- Connection resets
- DNS failures
- Partial transfers
- Restricted connectivity
- IPv4 and IPv6 differences

Laboratory simulations must never be presented as evidence of compatibility with a real ISP.

## Real Network Testing

Perform real network tests only when the relevant network and authorized test endpoints are actually accessible.

Use a baseline connection for comparison.

Keep laboratory results and real network results in separate datasets.

For every experiment, record:

- Test environment
- Network type
- Operating system
- Backend and version
- Configuration identifier
- Protocol
- Destination
- Timestamp
- Number of attempts
- Success rate
- Failure stage
- Performance measurements
- Relevant observations

Use explicit result classifications:

- PASS
- FAIL
- PARTIAL
- INCONCLUSIVE
- UNSUPPORTED
- UNTESTED

If the current development environment cannot access a particular ISP or network, mark it as UNTESTED.

Provide a reproducible diagnostic workflow that the project owner can execute on additional networks.

Do not claim universal ISP compatibility.

Produce the diagnostics architecture, test implementation, test reports, and documented limitations.

**STOP AND WAIT FOR APPROVAL.**

---

# Phase 4 — Adaptive Engine Architecture

Design a modular architecture based on the findings from the previous phases.

Prefer extending the existing ANI subsystem.

Separate the following responsibilities:

- Connection management
- Engine management
- Backend registry
- Capability detection
- Configuration validation
- Diagnostics
- Profile persistence
- Process supervision
- Platform abstraction
- Privilege management
- Frontend integration

Connection mode and engine selection must remain independent concepts.

## Connection Modes

Preserve:

- Normal Xray without DPI processing
- Direct DPI mode
- Xray combined with DPI mode

## Engine Selection Modes

Support:

- Disabled
- Automatic
- Manual

## Backend Types

Support a common abstraction for:

- Native Rust backends
- External executable backends
- Platform-specific backends
- Existing Xray-native functionality

Define a shared Rust interface covering:

- Backend identification
- Capability discovery
- Configuration validation
- Initialization
- Startup
- Readiness detection
- Health reporting
- Graceful shutdown
- Resource cleanup
- Error reporting

Evaluate asynchronous lifecycle requirements and cancellation support.

Do not force all backends into an interface that hides important capability differences.

Each backend must declare its supported platforms, protocols, connection modes, privilege requirements, and operational limitations.

## Lifecycle Management

Define explicit lifecycle states, such as:

- Idle
- Initializing
- Starting
- Ready
- Running
- Degraded
- Stopping
- Failed

Prevent concurrent lifecycle operations from corrupting application state.

Handle:

- Startup failure
- Unexpected process termination
- Port conflicts
- Configuration errors
- Network changes
- Application shutdown
- User cancellation
- Recovery after crashes

## Platform Abstraction

Keep platform-independent logic separate from Linux and Windows implementations.

Linux is the initial implementation target.

Windows-specific functionality may remain explicitly unsupported until its dedicated implementation phase.

Produce:

- Proposed architecture
- Mermaid component diagrams
- Connection sequence diagrams
- Lifecycle state diagrams
- Rust interface definitions
- Configuration schema
- Migration strategy
- Dependency decisions
- Architecture Decision Records (ADRs)

Do not introduce unnecessary abstractions or duplicate existing managers.

**STOP AND WAIT FOR APPROVAL.**

---

# Phase 5 — Hybrid Backend Evaluation and Integration

Implement the approved backend architecture incrementally.

Start by adapting the existing DPI implementation to the shared architecture while preserving current behavior.

Do not introduce all candidate backends simultaneously.

For every additional candidate:

1. Verify its license and distribution requirements.
2. Verify compatibility with the existing architecture.
3. Evaluate it in an isolated environment.
4. Run the approved diagnostic suite.
5. Compare results against the existing baseline.
6. Document advantages and disadvantages.
7. Integrate it only when the evidence justifies inclusion.
8. Run regression tests.

Prefer rootless implementations when they satisfy the requirements.

Use elevated implementations only when they provide justified functionality unavailable through rootless operation.

Avoid maintaining multiple backends that provide equivalent functionality without measurable benefits.

External executable integrations must include:

- Version detection
- Dependency validation
- Integrity verification
- Safe argument handling
- Startup readiness detection
- Process supervision
- Structured logging
- Graceful shutdown
- Resource cleanup
- Clear error reporting

Do not construct shell commands by concatenating untrusted input.

Do not silently download or execute unverified binaries.

Do not copy third-party source code without confirming license compatibility.

Do not disable TLS certificate verification to make connectivity tests succeed.

For every integration, provide source references, test evidence, and documented limitations.

**STOP AND WAIT FOR APPROVAL.**

---

# Phase 6 — Automatic Selection and Network Profiles

Implement automatic backend selection using validated diagnostic results and declared backend capabilities.

The automatic selection subsystem must consider:

- Current platform
- Connection mode
- Available privileges
- Backend availability
- Protocol requirements
- Previous validated results
- Connection reliability
- Performance
- Resource consumption

Do not assume that a successful result on one network remains valid on another network.

Design persistent network profiles with appropriate privacy protections.

Profiles may include:

- Profile identifier
- Network characteristics
- Connection mode
- Backend identifier
- Backend version
- Configuration identifier
- Previous diagnostic results
- Last validation timestamp
- Reliability measurements
- Compatibility limitations

Do not store unnecessary sensitive network identifiers or user traffic.

Support:

- Manual backend selection
- Automatic backend selection
- Profile invalidation
- Revalidation
- Controlled fallback
- User cancellation
- Resetting stored results

Avoid infinite retry loops, excessive background network activity, and uncontrolled process creation.

Use bounded operations, explicit timeouts, and predictable resource limits.

Make the reason for each backend selection observable through structured logs.

Do not silently change user-selected connection modes.

Produce the selection architecture, profile schema, implementation, and tests.

**STOP AND WAIT FOR APPROVAL.**

---

# Phase 7 — Privilege Management and Linux Integration

Rootless operation must remain the default.

Do not run the entire desktop application as root.

Where elevated operations are necessary, evaluate:

- Restricted Linux capabilities
- A dedicated privileged helper
- Polkit-based authorization
- Other appropriate least-privilege mechanisms

Any privileged component must expose a minimal and validated interface.

Require explicit authorization before making system-wide networking changes.

Investigate interactions with:

- Existing Xray routing
- Existing TUN interfaces
- sing-box integration
- System proxy configuration
- DNS configuration
- NetworkManager
- Existing firewall configuration
- IPv4 and IPv6
- Other VPN applications

Implement transactional changes and rollback where applicable.

Ensure cleanup after:

- Normal disconnect
- Application exit
- Backend failure
- Interrupted initialization
- User cancellation
- Unexpected process termination

Never flush unrelated firewall rules or overwrite unrelated system configuration.

Provide a documented recovery mechanism.

Test privileged functionality in an isolated environment before using the host network.

Produce a security review, privilege model, rollback design, and Linux compatibility report.

**STOP AND WAIT FOR APPROVAL.**

---

# Phase 8 — Frontend and Tauri Integration

Integrate the approved architecture into the existing frontend.

Preserve the current visual design and component architecture.

Do not redesign unrelated application screens.

Provide controls for:

- Enabling or disabling DPI functionality
- Selecting automatic or manual mode
- Selecting compatible backends
- Viewing backend availability
- Viewing privilege requirements
- Running diagnostics
- Viewing diagnostic results
- Viewing connection health
- Viewing the active backend
- Resetting network profiles
- Cancelling operations

Display unsupported capabilities clearly.

Distinguish between:

- Backend unavailable
- Backend unsupported
- Permission required
- Connection failure
- Diagnostic failure
- Degraded connection
- Successful connection

Do not display a successful status before the relevant readiness and connectivity checks complete.

Use existing Tauri commands, events, and state-management patterns where appropriate.

Ensure frontend and backend configuration remain synchronized.

Provide screenshots or documented UI states, frontend tests, and integration tests.

**STOP AND WAIT FOR APPROVAL.**

---

# Phase 9 — Regression Testing, Security, and Performance

Run a comprehensive validation pass.

Verify:

- Existing Xray functionality
- Existing Direct DPI functionality
- Existing ANI functionality
- Backend startup and shutdown
- Automatic selection
- Manual selection
- Configuration persistence
- Profile invalidation
- Network transitions
- Process cleanup
- Error recovery
- Cancellation
- DNS behavior
- Routing behavior
- TUN compatibility
- Rootless operation
- Authorized elevated operation

Run appropriate:

- Rust unit tests
- Rust integration tests
- Frontend tests
- End-to-end tests
- Formatting checks
- Static analysis
- Clippy checks
- Dependency audits
- Security reviews
- Performance benchmarks

Compare resource consumption against the original implementation.

Identify:

- Memory leaks
- Orphan processes
- File descriptor leaks
- Race conditions
- Deadlocks
- Excessive CPU usage
- Unbounded retries
- Configuration corruption
- Privilege escalation risks
- Unsafe input handling

Do not introduce unrelated refactoring.

Fix confirmed regressions before proceeding.

Produce a complete validation report with actual command outputs and test results.

**STOP AND WAIT FOR APPROVAL.**

---

# Phase 10 — Windows Compatibility

Begin this phase only after Linux implementation and validation are approved.

Review the platform abstraction and identify:

- Portable Rust components
- Portable external backends
- Linux-specific functionality
- Windows-specific requirements
- Windows privilege requirements
- Process management differences
- Routing and proxy differences
- Packaging requirements

Reuse the shared engine architecture.

Do not duplicate the complete ANI subsystem for Windows.

Implement only functionality supported by the available Windows environment and validated dependencies.

If Windows testing is unavailable, clearly mark the corresponding functionality as UNTESTED.

Produce a Windows compatibility matrix, implementation report, packaging documentation, and test results.

**STOP AND WAIT FOR APPROVAL.**

---

## 5. Documentation Requirements

Maintain project documentation throughout development.

Adapt the following suggested structure to the existing repository conventions:

```text
docs/
└── ani/
    ├── architecture.md
    ├── research.md
    ├── backend-comparison.md
    ├── diagnostics.md
    ├── security.md
    ├── linux.md
    ├── windows.md
    ├── limitations.md
    ├── implementation-plan.md
    ├── progress.md
    ├── adr/
    └── test-results/
        ├── laboratory/
        └── real-network/
```

Record architectural decisions and their rationale.

Maintain a progress document containing:

- Current phase
- Approved decisions
- Completed work
- Pending work
- Modified files
- Known issues
- Test results
- Blockers
- Next steps

This document must allow another coding agent to continue the project without relying on the original conversation history.

Never record credentials, authentication tokens, private VPN configurations, or sensitive user traffic in documentation.

---

## 6. Coding Standards

Follow existing project conventions.

For Rust:

- Prefer idiomatic Rust.
- Use explicit and meaningful error types.
- Avoid unnecessary unsafe code.
- Avoid unnecessary cloning and allocations.
- Use asynchronous operations where justified.
- Implement cancellation and timeouts.
- Keep platform-specific code isolated.
- Maintain clear ownership and lifecycle boundaries.
- Prefer composition over unnecessary abstraction.
- Add tests for new behavior.

For frontend development:

- Preserve existing component conventions.
- Maintain type safety.
- Avoid unnecessary state duplication.
- Keep network operations outside presentation components.
- Handle asynchronous state explicitly.
- Preserve existing application behavior.

Do not add dependencies without explaining their purpose and trade-offs.

Do not modify unrelated files.

Do not overwrite existing uncommitted user changes.

Do not create commits, push changes, or publish releases without explicit approval.

---

## 7. Evidence and Reporting Rules

Clearly distinguish:

- Verified facts
- Source-code findings
- Documentation claims
- Experimental results
- Engineering assumptions
- Unverified hypotheses

Every significant research claim should include a source reference.

Every significant implementation decision should include a technical justification.

Every compatibility claim should include supporting test evidence.

Never claim that:

- A backend works on all ISPs.
- A laboratory simulation proves real-world compatibility.
- A successful handshake proves complete connectivity.
- Untested functionality is production-ready.
- A proposed implementation is already completed.
- A dependency is safe merely because it is open source.

When evidence is insufficient, explicitly state that further testing is required.

---

## 8. Mandatory Phase Report Format

At the end of each phase, use the following report structure:

### Phase Summary

Describe the work performed.

### Verified Findings

Present findings supported by source code, documentation, or experiments.

### Architectural Decisions

Explain decisions and alternatives.

### Modified Files

List created, modified, and removed files.

### Test Results

Separate laboratory results from real network results.

### Risks and Limitations

Document known problems and uncertainties.

### Blockers

Identify missing permissions, unavailable environments, dependencies, or unresolved questions.

### Acceptance Criteria

Report which criteria passed, failed, or remain untested.

### Proposed Next Phase

Explain the next phase and its expected deliverables.

### Approval Required

Stop and request explicit approval before continuing.

---

## 9. Final Acceptance Criteria

The project is considered complete only when:

- Existing functionality remains operational.
- The ANI subsystem supports a modular hybrid architecture.
- Backend capabilities are explicitly declared.
- Direct and Xray connection modes remain supported.
- Automatic and manual backend selection are available.
- Rootless operation is the default.
- Privileged operations follow least-privilege principles.
- Backend lifecycle management is reliable.
- Diagnostics distinguish different failure categories.
- Laboratory and real network results are reported separately.
- Integrated backends have documented technical justification.
- Network profiles can be persisted and invalidated.
- System networking changes can be safely rolled back.
- Linux functionality is validated.
- Windows compatibility is documented and tested where possible.
- Regression tests pass.
- Security and licensing requirements are satisfied.
- Documentation is sufficient for future maintenance.

---

## 10. Start Instructions

Begin with Phase 1 only.

Inspect the current repository and working tree before making any decisions.

Do not start implementing new DPI backends.

Do not modify production source code.

Do not perform privileged networking operations.

Do not assume the proposed module structure is superior to the existing architecture.

Read the existing implementation thoroughly, identify the actual architecture, and produce the Phase 1 audit report.

Then stop and wait for my explicit approval.

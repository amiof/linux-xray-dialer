# ANI engineering audit, 2026-12-30

See [phase two](phase-two.md) for updated DNS, urgent data, persistence and benchmark findings.

## Ownership

[Dialer](https://github.com/amiof/linux-xray-dialer) 05df6d0. main.rs loads private profile.json or converts the strict file schema. The desktop selects a file and manages the agent. config.rs builds routing and stream settings. manager.rs supervises a child with generated JSON, readiness checks, watch state, local commands and TERM/kill cleanup. Control readiness and atomic byte counters don't establish remote reachability. dialer.rs fetches a token from loopback, upgrades the control connection, validates each task and bounds sessions. WS uses tungstenite, XHTTP uses Hyper HTTP/1 with a driver guard and separate uploads/downloads. WS setup collapses errors to fail. XHTTP checks status before streaming. Capture evidence before these boundaries.

[Go browser dialer](https://github.com/XTLS/Xray-core/blob/main/transport/internet/browser_dialer/dialer.go) and [SplitHTTP](https://github.com/XTLS/Xray-core/blob/main/transport/internet/splithttp/dialer.go) already delegate tasks. Go retains VLESS, routing and managed XHTTP TLS for ECH/pcs. Rust sees only a local socket there. Keep it opaque. A Go outbound fragment setting cannot control a Rust socket. No fork or second VLESS stack.

## [NullDPI](https://github.com/FossilizedProgrammer/nulldpi) f23ffb7, FossilizedProgrammer

Go 1.22 module, standard library plus optional external packet engine. No top-level license found at this revision. No source, Lua or assets imported. This is a static review, not a validation of effectiveness or an exhaustive bug audit.

|Source and mechanism|Layer, goal, permissions and decision|
|---|---|
|config.go, daemon.go, main.go|CLI, normalized JSON, user state/PID and daemon controls. Reuse existing supervisor for recovery. Direct foreground process avoids global proxy changes.|
|proxy.go, socks.go|HTTP CONNECT hijack and SOCKS5 CONNECT with optional credentials converge on first-payload handling then duplex copy. Ordinary sockets. Use exact destination allowlist and loopback. Skip plain HTTP forwarding and dcsmix Host case rewriting, which cannot change encrypted headers.|
|desync.go, proxy.go|First read waits for recognizable HTTP/TLS with deadlines. Position expressions target offsets, Host and parsed SNI across records. first-byte, sni-split, split, chunk and delays influence writes only. Extra copies, timers and incomplete input risk. Reuse existing bounded FirstWrite only for native TLS.|
|tlsrec, tlsminor|Single complete handshake record reframing adds headers. Version rewrite changes record metadata. Neither requires privilege. Reject external parsing and mutation due to compatibility, partial input and maintenance costs. Prefer library record limits where supported.|
|disorder, oob, platform_unix.go|Socket TTL changes rely on loss and retransmission. Urgent bytes introduce receiver-specific semantics. Ordinary Linux socket options, sensitive to route, IP family and buffering. Reject latency and stream integrity risks.|
|rawfake.go|Crafted IPv4 decoys and checksums require raw socket privilege. Reject injection, platform coupling and possible traffic exposure.|
|packet.go|External engine, staged Lua, nftables and NFQUEUE affect system traffic and require administrative access. Reject global rules, queue overhead and cleanup risk.|
|doh.go|JSON HTTPS queries with endpoint iteration, address filtering, A before AAAA, five-minute cache and system fallback. A success can hide IPv6. Private address heuristics can reject legitimate split DNS. System fallback exposes names.|
|probe.go, learn.go|Temporary proxies try a ladder per normalized host. Response bytes and redirects can reward a block page. Mutex and learned.json snapshots lack transactional cross-process updates and freshness. Scope by endpoint, mode and network, expire evidence and suppress failed alternatives.|

## Alternatives

[TLS 1.3 §5](https://www.rfc-editor.org/rfc/rfc8446#section-5) distinguishes handshake messages from records. Rustls max_fragment_size controls record construction subject to library constraints. OpenSSL has different limits. Neither guarantees ClientHello split placement across backends. [TCP_NODELAY](https://man7.org/linux/man-pages/man7/tcp.7.html) disables Nagle. Partial writes, kernel queues, MSS and offload still determine segmentation. Existing tls.rs wraps the initial write below TLS, preserving certificate verification and HTTP/1.1 ALPN. No packet guarantee. A retry costs a fresh socket and handshake. A healthy session needs no payload inspection.

[Geneva](https://github.com/Kkevsterrr/geneva) explores packet strategies experimentally. [zapret2](https://github.com/bol-van/zapret2/blob/master/docs/manual.en.md) documents queue interception. Neither fits an unprivileged byte stream. TUN needs separate routing, loop prevention, DNS and teardown ownership. Keep existing TUN untouched.

Release and open issue snapshots via GitHub API, not compatibility guarantees. [Xray](https://github.com/XTLS/Xray-core/releases) v26.12.22, [xray-rust](https://github.com/aimalygin/xray-rust) v0.12.0 (mobile SDK and alternative core, replacing Go would require configuration parity tests), [Tokio](https://github.com/tokio-rs/tokio/releases) 1.55.1, [rustls](https://github.com/rustls/rustls/releases) 0.23.49, [Hickory](https://github.com/hickory-dns/hickory-dns/releases) 0.26.4 and [zapret2](https://github.com/bol-van/zapret2/releases) 1.0.9 showed recent releases. Issue samples included rustls certificate compression and zapret2 kernel compatibility reports. Reports are unverified. Keep locked Tokio, OpenSSL and rustls. Migrating to async-std or a new TLS provider would duplicate adapters and trust configuration.

Tokio lookup_host preserves NSS and both address families. NSS controls cache and upstream privacy, and blocking lookups may outlive cancellation. Static per-host addresses avoid queries. Hickory offers TTL caching and configurable encrypted resolvers at dependency and bootstrap cost. DoH needs verified HTTPS and bootstrap, DoT needs authenticated TLS and reachable port 853. Never implicitly cross resolver policies. A successful lookup measures availability only. No claim about censorship or resolver honesty.

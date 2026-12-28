# Ownership and boundaries

One Linux supervisor owns the Xray child and Tokio dialer tasks. Xray owns the HTTP listener. A private Unix socket controls the supervisor. Keep credentials in a private directory, create a separate ephemeral JSON file, test with the selected Xray executable, launch with a loopback environment flag and report readiness after control upgrade and inbound availability.

Only a configured host, port and path may appear in a task. TCP can target a separate CDN address while TLS and Host use the configured public name. Never follow redirects. TLS backends return async byte streams. One WS codec owns both legs. Bound message sizes, session count and pending writes. Replace assigned controls independently of active sessions. Cancel on shutdown or child exit.

Loopback does not isolate hostile local processes. Xray publishes the token and accepts additional dialers. Use a private network namespace on shared machines. Port selection has a bind race. Check listener ownership before trusting the page. Protect the SOCKS inbound with authentication.

## Implemented lifecycle

The manager checks /proc/net/tcp against the child's open socket inodes before connecting. A Linux parent-death signal ties child lifetime to the spawning supervisor thread. A file lock excludes a second managed instance. Stop requests SIGTERM and escalates after two seconds. Generated JSON is removed once Xray binds. Xray output is discarded to avoid leaking task details.

The client probes the page for each idle control connection. Setup has a 30-second deadline. A JoinSet bounds active sessions at 256. The idle control socket stays open while completed sessions are reaped. At capacity one assigned task may wait up to three seconds for a free slot before receiving fail. Xray may retry. Messages and frames are capped at 1 MiB per leg. Two independent async pumps wait for each sink and apply 30-second write deadlines. Backpressure can delay pongs. Ping upstream every 25 seconds and time out a silent upstream after 75 seconds. End both pumps on close or error. Logs use fixed categories. Never retry a partially forwarded session.

A single shared TLS context per backend feeds the same Tungstenite implementation. Rustls uses ring with native roots. The selected ring provider lacks post-quantum groups and is deprecated upstream. OpenSSL uses the system library. VLESS encryption remains wholly inside Xray. CLI startup readiness is separate from connectivity to the CDN.

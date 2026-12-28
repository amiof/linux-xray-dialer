# Phase 1 • Linux Browser Dialer

## Wire contract

Target [26.11.9, 676eaf6](https://github.com/XTLS/Xray-core/tree/676eaf6/transport/internet/browser_dialer), matching the supplied binary. The [manual](https://xtls.github.io/en/config/features/browser_dialer.html) describes XRAY_BROWSER_DIALER. The platform flag xray.browser.dialer triggers Reload at initialization. Xray serves embedded HTML on the configured address. GET / and extract the substituted UUID following /websocket?token=. Never execute the page. Upgrade that relative URL on the same address. The server checks token, allows all origins and queues 256 sockets with a four-second upgrade timeout. Its page allows cross-origin reads. Local access is a trust assumption.

dialTask takes one socket, retries failed writes on another, then blocks reading a message whose payload must equal ok. Example text frame

    {"method":"WS","url":"wss://edge.example/ws","extra":{"protocol":"AQI"},"streamResponse":true}

[WS client and hub](https://github.com/XTLS/Xray-core/tree/676eaf6/transport/internet/websocket) use host, then TLS serverName, then destination, omitting default port. [Config loader](https://github.com/XTLS/Xray-core/blob/676eaf6/infra/conf/transport_method.go) removes ed from path query. Early bytes become unpadded base64url in protocol, omitted when empty. Offer verbatim via Sec-WebSocket-Protocol. Xray hub echoes it. No arbitrary WS headers travel in this task. After upstream upgrade send text ok, then relay messages both ways over that same socket. On setup failure send fail and close. Close both legs on EOF. No task IDs or reuse. Replenish immediately. [25.3.6](https://github.com/XTLS/Xray-core/blob/v25.3.6/transport/internet/browser_dialer/dialer.go) lacks streamResponse. Accept omission, verify other releases independently.

## Android comparison

Reviewed [v2rayNG 49a17b3](https://github.com/2dust/v2rayNG/tree/49a17b3/V2rayNG/app/src/main/java/com/v2ray/ang). core/CoreServiceManager reconciles the address, stops the previous contracts/IDialerService and selects service/DialerNativeService or WebView via enums/BrowserDialerMode. Native service probes HTML once, gates idle opens atomically, checks every second and replaces assigned sockets. Shared OkHttp, IO supervisor, retry on connection failure, 30s connect, 60s write, unlimited read, 25s ping with library pong handling. Listener callbacks forward text and bytes, acknowledge on open, fail pending setup and clean up peers on closure. Native accepts protocol arrays too and joins them. JS passes protocol directly and uses browser defaults for Origin, cookies and header policy. Both use the same control protocol. XHTTP streaming GET acknowledges before fetch and returns chunks. Unary tasks acknowledge, receive a binary body then acknowledge result. Native waits 15s for body, filters HTTP headers and handles referrer, cookie parsing commented out. Excluded here.

## Linux shortlist

All current candidates can negotiate TLS 1.2/1.3 and ALPN with suitable builds. HTTP/2 needs an HTTP stack and is unnecessary for classic WS Upgrade. Compare identical HTTP/1.1 requests with validated names and roots. Dedicated upgraded sockets cannot share an HTTP connection. Reuse TLS contexts where possible.

* [Rustls](https://docs.rs/rustls/latest/rustls/) with Tokio and ring supports provider-selected suites and groups, shared session cache and explicit roots. Pure async integration. Extension layout depends on release and provider.
* [OpenSSL](https://docs.openssl.org/3.5/man3/SSL_CTX_set_alpn_select_cb/) via tokio-openssl supports system policy, suites, groups and signature configuration. Native packaging and FFI cost. Explicit client session reuse takes additional work.
* [GnuTLS](https://gnutls.org/manual/gnutls.html) offers priority strings, ALPN and serialized sessions. Requires integrating nonblocking retries, trust and session management through bindings. No built-in WS or pooling.
* [libcurl](https://curl.se/docs/websocket.html) offers multi handles, connection/session caches and frame APIs. [TLS choices](https://curl.se/docs/ssl-compared.html) depend on build including OpenSSL and GnuTLS. Requires adapting partial frames and event readiness. HTTP/2 depends on build.
* [Chromium net](https://chromium.googlesource.com/chromium/src/+/main/net/README.md) integrates BoringSSL, HTTP/2, pools and browser WS policy. Large C++ build and lifecycle cost with no simple Tokio stream boundary. Hyper plus a WS codec is another option but adds HTTP machinery for two small requests.

Choose Tokio Tungstenite for framing, fragmentation and automatic pong with either finalist. Start with OpenSSL for local CA integration. Measure before recommending a default. No CPU, RSS, ordering, resumption, stability or filtering ranking follows from library names. Android provider and versions matter too.

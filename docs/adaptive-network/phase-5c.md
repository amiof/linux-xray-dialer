# Linux rootless manual methods

Two operations extend ani.direct and ani.recovery. Choose one per CLI process. The selection is inherited by the launched agent. Omit ANI_METHOD to restore ordinary behavior on the next launch. Stop the current instance before changing methods.

- sni-record divides the first ClientHello TLS record after the first hostname byte, preserving handshake bytes. The previous Direct split used a fixed offset. Native Xray now also supports record reframing.
- sni-write keeps the wire bytes intact and pauses 5 ms at the same position. This is an SNI-aware variant of write fragmentation. TCP segmentation is not guaranteed.

Use an existing v1 Direct listener with split_hello and urgent_sni disabled. Permit the test hostname via the existing Direct host policy. For native Xray proxy mode enable recovery, disable recovery_urgent and Fragment, and use a TLS name with SNI. Managed TLS and TUN are unsupported. The new methods run on the initial connection. TCP reconnect and static DNS fallback remain available. The existing automatic TLS retry is suppressed for manual trials.

```sh
target/debug/native-dialer ani-capabilities ani.direct
target/debug/native-dialer ani-capabilities ani.recovery
ANI_METHOD=sni-record target/debug/native-dialer direct
# Stop foreground Direct with Ctrl+C. Test Xray independently.
ANI_METHOD=sni-write target/debug/native-dialer start
target/debug/native-dialer stop
```

While the chosen listener is running, use a second terminal. Replace the example hostname with an authorized [fixture](diagnostics.md) serving the expected HTTPS body and upload receipt, and use the actual local SOCKS port. Run once without --socks-port for the OS route. Use unique labels per network and method. The label is caller supplied. The client cannot attest the listener configuration.

```sh
python3 tests/diagnostics.py --authorized-https lab.example.org --network-id ispA_record --socks-port 10808 --repeat 3 > field-record.json
```

The client sends a SOCKS domain request to loopback and validates the destination certificate. Compare verified counts, failures and total_ms. An arbitrary website cannot satisfy this fixture contract. Direct passes through unsupported traffic, including missing SNI or an incomplete hello after its bounded read. Native manual TLS requires SNI in the first record of the first write within 8192 bytes and fails explicitly otherwise. A passing application test alone cannot prove a particular packet layout.

## Candidate decisions

Used the [pinned Phase 2 source and license register](phase-2-research.md#source-and-issue-register). Both methods are original Rust code. Functional trials covered mechanisms. No candidate executable or third-party source was imported.

- NullDPI lacks a clear top-level grant at the reviewed revision. Its OOB family already exists. Per-host learning remains outside manual selection.
- ByeDPI (MIT) and GreenTunnel (MIT) informed the comparison of TLS records and writes. The native methods cover the tested gap. Destination caching and plaintext rewrites need separate correctness evidence.
- SpoofDPI (Apache-2.0) overlaps the TCP trial. QUIC requires UDP support absent from Direct. Capture and injection exceed rootless scope.
- Zapret legacy tpws (MIT core) overlaps the stream operations. Zapret2 packet processing requires excluded privileges.
- AutoDPI (MIT) fixed relays and prefix scoring do not establish full delivery. Existing Xray Fragment and sing-box record handling overlap the trials. No new runtime or redistribution is needed.

## Laboratory results

[Focused JSON](test-results/laboratory/phase-5c.json) includes 56 matching observations across two methods and two modes with 16 healthy controls. Both methods also passed Rustls WS, OpenSSL XHTTP upload/download and untrusted certificate rejection. Initial OpenSSL testing exposed a delayed flush stall. Returning only the consumed prefix resolved it.

Full default suite matched all 186 prior observations including 48 healthy transfers. Both WS engines, reset recovery with and without OOB, XHTTP, certificate rejection and both Direct variants passed. Core and desktop builds and formatting, JS syntax and strict core lint passed. Desktop strict lint retained the three known findings. 58 Rust tests passed, one download ignored. Nine Python diagnostics, four lifecycle and two manual tests passed. The field SOCKS contract was exercised locally. A final CLI preflight guard for start/restart/dial was added after the matrix. Core build, tests, lint, manual and lifecycle tests passed again. ISP effectiveness and Windows remain untested.

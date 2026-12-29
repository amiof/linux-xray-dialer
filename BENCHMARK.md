# Preliminary backend decision

Release build on this Linux host with stock Xray 26.11.9 on both sides. Three alternating runs per backend, each with a fresh RSA-2048 localhost certificate, four concurrent workers, 16 connections and 32 sequential 32 KiB echoes per connection. Latency includes SOCKS, VLESS early data, TLS, WS and the first echoed byte. MiB/s counts one direction. CPU includes process startup. Peak RSS from Linux VmHWM. Results are medians across runs.

|Backend|Successful echoes (sessions)|Median first byte ms|MiB/s|CPU s|Peak KiB|
|---|---:|---:|---:|---:|---:|
|OpenSSL|48/48|10.95|3.95|0.33|12156|
|Rustls|48/48|9.19|5.35|0.16|8900|

Select Rustls for lower peak memory and higher median throughput in this sample. Earlier runs had lower median latency with OpenSSL. Short shared-host runs vary substantially. Neither figures nor ClientHello differences establish filtering or Android performance. tcpdump lacked CAP_NET_RAW. No long-term stability or resumption conclusion.

## Reproduction

Build release, set XRAY to an absolute executable and run the benchmark three times. The numbers above use the managed supervisor. CPU and memory exclude both Xray processes and Python. Success requires exact echoed bytes. It does not require a clean close. For diagnostic runs from the project directory use

```sh
export DIALER="$PWD/target/release/native-dialer"
for backend in openssl rustls; do
    BACKEND=$backend EARLY=0 HOLD_SECONDS=65 python3 tests/loopback.py
    BACKEND=$backend UNTRUSTED=1 python3 tests/loopback.py
    BACKEND=$backend INSPECT_HELLO=1 python3 tests/loopback.py
done
```

Both backends rejected the untrusted local certificate and transferred data after a 65-second idle interval without early data. The diagnostic relay uses text2pcap and tshark on the first TLS records of a separate local run. TCP headers are synthetic. Exclude these runs from performance measurements.

## Observations

Both clients offered TLS 1.3 and 1.2 with ALPN http/1.1. Both ServerHellos selected TLS 1.3 and 0x1301. The encrypted ALPN response was not decoded. Both completed HTTP Upgrade. Values below are sample wire IDs. Cipher, group and signature IDs are hexadecimal. Extension IDs are decimal.

|Sample|First three suites|First three groups|First three signature schemes|Extension order|
|---|---|---|---|---|
|OpenSSL 3.5.5|1302 1303 1301|11ec 001d 0017|0905 0906 0904|65281 0 11 10 35 16 22 23 13 43 45 51 27|
|Rustls 0.23.49 with ring|1302 1301 1303|0018 001d 0017|0503 0403 0807|51 45 35 0 16 23 43 10 13 11 5|

Rustls extension order varied between captures. No Android device, GnuTLS, libcurl or Chromium measurements were made. One approved external profile was tested with Rustls and browser-mode settings. A verified HTTPS request to example.com returned 200 after restart. The Xray-facing WebSocket also reported an unclean close. This test is excluded from the comparison.

## WebSocket download experiment

Enable **Performance (WS)** under **Settings → Advanced** or set `"performance": true` in the profile and reconnect. This experimental option is off by default. It leaves Mux, Fragment, TLS verification and XHTTP unchanged. It uses a 16 KiB receive buffer on the remote WebSocket and batches immediately available frames after a small download frame, up to 16 frames per flush. It never waits for more frames to fill a batch. Higher memory use and slower transfers are possible.

For local throughput, run `BACKEND=rustls DIALER=target/release/native-dialer BULK=1 PERFORMANCE=1 python tests/loopback.py` and repeat with `PERFORMANCE=0`. Bulk mode streams 1 MiB per session while reading the echo concurrently. Compare multiple alternating runs. Internet downloads also depend on connection setup, the server and the network route.

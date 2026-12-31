# Independent transfer diagnostics

Run from the project root on Linux. The [CLI](../../tests/diagnostics.py) uses the Python standard library and the existing loopback suite's OpenSSL certificate generator. It does not load personal profiles, change system proxy settings, start TUN, alter routes or select engines. Each backend run uses a private temporary config directory. No third-party Python packages are required. Tested with Python 3.14.10. The lifecycle tests use the same interpreter.

## Reproduce the lab

```sh
python3 tests/diagnostics.py --help
python3 tests/diagnostics.py > plain.json
python3 tests/diagnostics.py --mode ipv6 > ipv6.json
python3 tests/diagnostics.py --mode lifecycle > lifecycle.json
cargo build --locked --offline
python3 tests/diagnostics.py --mode direct > direct.json
python3 tests/diagnostics.py --mode off > off.json
python3 tests/diagnostics.py --mode native > native.json
python3 tests/diagnostics.py --mode managed > managed.json
python3 tests/diagnostics.py --mode all --repeat 2 > lab.json
python3 -W error::ResourceWarning tests/test_diagnostics.py -v
```

Choose one mode per invocation or use all. Repeat accepts 1–20, default 1. The first three commands after help need no Rust build. Direct and the integration tests use the locally built debug CLI. Off, native and managed require the pre-existing Linux x64 Xray 26.12.22 binary at Xray-linux-64/xray. The diagnostic runner refuses a different digest and never downloads binaries. See [validation report](phase-3-validation.md) for the verification chain. The older standalone loopback regression script assumes a trusted binary.

|Mode|Observer and coverage|
|---|---|
|plain|Application client on IPv4 loopback. All 14 shared cases plus DNS NXDOMAIN, dropped DNS reply, TCP refusal, connect timeout, TCP reset and a non-TLS handshake response.|
|ipv6|Shared application cases on ::1. No claim about IPv6 inside Xray.|
|direct|Shared cases via an isolated Direct SOCKS5 listener with a loopback mapping. No optional transformations. ANI observes upstream TCP.|
|off|WS with Rust OpenSSL outer TLS, ANI file absent.|
|native|Same WS transport with ANI recovery enabled. ANI observes outer TLS setup.|
|managed|XHTTP packet-up with a SHA-256 certificate pin. Xray owns outer TLS. Rust sees the bridge. Recovery is enabled but no native TLS counters are expected.|
|lifecycle|Supervisor observes a silent child, cancellation while waiting and exit code 17 after readiness. No Xray crash is induced.|

Requests are sequential. Every repeat retains the process within its mode. The 14 cases are HTTP, HTTPS, 120 ms server delay, valid upload, wrong content, early EOF, partial HTTP 206, stall after 65,536 bytes, malformed HTTP, HTTP 503, rejected upload, short upload, corrupted upload and certificate name mismatch. The short upload intentionally submits only 4,096 bytes of the intended payload and checks what the server received. This is distinct from a socket failing mid-write. The late stall uses a 600 ms idle limit and a 1.5 s server pause. DNS uses a local UDP fixture for a reserved test name. The dropped reply is a controlled application-level loss simulation. TCP timeout uses a Linux loopback listener with a saturated accept queue. Kernel policy may yield another symptom. A mismatch fails validation instead of rewriting the observation.

## Read a report

Standard output contains one JSON document. Shell exit 0 means the fixtures behaved as expected, including expected failures. Exit 1 means a mismatch or unavailable run, 2 invalid arguments and 130 interruption. Inspect each run's validation and each observation's result separately. For example, a successful stall test includes the following fields.

```json
{"case":"stall","setup_ok":true,"verified":false,"result":"PARTIAL","failure":"BODY_TIMEOUT","failure_stage":"body","received_bytes":65536,"matched":true,"cause":"UNKNOWN"}
```

A valid upload has verified true, a receipt with received 131072 and digest_matches true, and upload_confirmed_ms. expected_sha256 describes the intended transfer. For POST the response sha256 covers the JSON receipt, not the uploaded bytes. A 200 status by itself cannot pass. Failure names describe observable symptoms. Cause remains UNKNOWN unless independent attribution evidence is supplied to the classifier. An ordinary reset is never labeled DPI. The evidence mappings for firewall, routing and suspected interference are unit-tested only. The runner does not read firewall logs or inspect host routes.

- PASS verifies the expected content or receipt. FAIL is an observed failure. PARTIAL indicates incomplete evidence of transfer such as partial data. INCONCLUSIVE covers unknown exceptions, cancellation or unavailable setup. UNSUPPORTED marks missing IPv6 when detected. UNTESTED is used in the report for unexecuted environments.
- Each row inherits environment, network, software identifiers and config_id from its parent. Timestamps are Unix seconds. Timings use a monotonic clock in milliseconds. For proxy paths tcp measures the local listener and socks the proxy exchange. tls is the application HTTPS handshake, never an inferred duration for hidden outer TLS. Numeric lookup is not a DNS round trip.
- ttfb_ms spans request start through the first response bytes. Upload timing ends on a verified receipt. Byte rates include request and response latency. body excludes bytes already received with headers. total_ms includes setup. No throughput is asserted for unverified data.
- summary includes deliberate failures. Use controls and controls_by_attempt for repeated clean transfers. Transport owner and observer are distinct. ani_ok_delta measures only changes in a fresh private snapshot. If counts do not align one-to-one, ani_comparison is INCONCLUSIVE. A zero count on managed or off does not imply failed connections.
- Linux process samples include cumulative CPU seconds, peak resident KiB and open FD snapshots. CPU percent uses one core and observed lifetime before stop. Parent runner samples include fixture threads. Dialer samples exclude its Xray child. The server entry covers the separate test Xray. Null means unavailable. No tree-wide memory or leak inference.

```sh
python3 - <<'PY'
import json
for r in json.load(open("lab.json"))["runs"]:
    print(r["mode"], r["validation"], r.get("controls"), r.get("ani_comparison"))
    for item in r["observations"]:
        if not item["matched"]:
            print(item["case"], item.get("failure"))
PY
```

## Separate authorized network workflow

Only use a hostname and network you are explicitly authorized to test. The optional invocation below is a template. No live run was made in Phase 3. It sends deterministic data to the named server. Do not expose the negative-test server publicly.

On the authorized server provide HTTP/1.1 over HTTPS on port 443 with a trusted hostname certificate. GET /https must return status 200 and exactly `bytes(range(256)) * 512`. POST /upload receives the reverse of those bytes. Compute the received length and lowercase SHA-256 from the actual request body and return a JSON object with integer received and string sha256. Both responses require one Content-Length, no compression, redirect or chunked encoding. Do not return static receipts. See [fixture contract](../../tests/lab_http.py).

```sh
mkdir -p results/real-network
python3 tests/diagnostics.py --authorized-https "$APPROVED_HOST" --network-id baseline --repeat 3 > results/real-network/baseline.json
python3 tests/diagnostics.py --authorized-https "$APPROVED_HOST" --network-id network-b --repeat 3 > results/real-network/network-b.json
```

Run the first command on a known baseline path and the second on another already authorized path. Keep the endpoint and payload identical. Use anonymous network labels. Protect reports because they include the endpoint hostname. This mode follows the existing OS route, uses system name resolution and the first returned address, and does not attach to or identify a VPN. Socket timeout is three seconds with a 15-second overall alarm per request. Output is marked real-network with top-level observations, never pooled into laboratory runs. Exit 0 requires every real transfer to verify. Compare repeated results and endpoint health before drawing conclusions. A single failing address cannot establish network-wide interference.

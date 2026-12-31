"""Transfer oracle and loopback fixtures. External DNS requires an explicit target."""
import errno
import hashlib
import json
import socket
import socketserver
import ssl
import struct
import time
from contextlib import ExitStack

BODY = bytes(range(256)) * 512
UPLOAD = BODY[::-1]
CASES = {
    "http": None, "https": None, "latency": None, "upload": None,
    "corrupt": "WRONG_CONTENT", "truncate": "TRUNCATED",
    "partial": "PARTIAL_RESPONSE", "stall": "BODY_TIMEOUT",
    "protocol": "HTTP_PROTOCOL", "server": "SERVER_ERROR",
    "upload_reject": "UPLOAD_REJECTED", "upload_short": "UPLOAD_INCOMPLETE",
    "upload_corrupt": "UPLOAD_INTEGRITY", "certificate": "CERTIFICATE",
}
TRANSFER = tuple(CASES)
CASES.update({
    "handshake": "TLS_HANDSHAKE", "reset": "RESET",
    "dns": "DNS", "refusal": "REFUSED", "tcp_timeout": "TCP_TIMEOUT",
    "dns_loss": "DNS_TIMEOUT",
})


def digest(data):
    return hashlib.sha256(data).hexdigest()


def receipt(data):
    return json.dumps({"received": len(data), "sha256": digest(data)},
                      sort_keys=True).encode()


class Endpoint(socketserver.BaseRequestHandler):
    def handle(self):
        try:
            with ExitStack() as stack:
                conn = self.request
                conn.settimeout(3)
                if conn.recv(1, socket.MSG_PEEK) == b"\x16":
                    conn = stack.enter_context(self.server.tls.wrap_socket(
                        conn, server_side=True))
                self.respond(conn)
        except (OSError, ValueError):
            # Certificate rejection, cancellation and late writes are expected.
            return

    def respond(self, conn):
        with conn.makefile("rb") as stream:
            line = stream.readline(1024)
            if not line:
                return
            method, path, _ = line.split()
            case = path[1:].decode()
            if case not in CASES:
                return
            size = 0
            for _ in range(16):
                line = stream.readline(1024)
                if line == b"\r\n":
                    break
                if line.lower().startswith(b"content-length:"):
                    size = int(line.split(b":")[1])
            else:
                return
            if not 0 <= size <= len(UPLOAD):
                return
            if case == "reset":
                conn.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER,
                                struct.pack("ii", 1, 0))
                conn.close()
                return
            if case == "protocol":
                conn.sendall(b"BAD RESPONSE\r\n\r\n")
                return
            if case == "latency":
                time.sleep(0.12)
            status = {"server": 503, "partial": 206, "upload_reject": 413}.get(case, 200)
            data = BODY
            if method == b"POST":
                data = receipt(stream.read(size))
            if case == "corrupt":
                data = b"!" + data[1:]
            if case == "partial":
                data = data[:4096]
            head = (f"HTTP/1.1 {status} Fixture\r\nContent-Length: {len(data)}\r\n"
                    "Connection: close\r\n\r\n").encode()
            if case in ("truncate", "stall"):
                conn.sendall(head + data[:65536])
                if case == "stall":
                    time.sleep(1.5)
                return
            conn.sendall(head + data)


class Failure(Exception):
    pass


def attribution(failure, evidence=None):
    """Only independent corroboration may attribute a network symptom."""
    if failure is None:
        return None
    if evidence == "matched_local_drop_log":
        return "LOCAL_FIREWALL"
    if evidence == "no_matching_route":
        return "ROUTING"
    if evidence == "repeated_path_differential_with_controls":
        return "SUSPECTED_INTERFERENCE"
    return "UNKNOWN"


def classify(exc, stage):
    if isinstance(exc, Failure):
        return str(exc)
    if isinstance(exc, ssl.SSLCertVerificationError):
        return "CERTIFICATE"
    if isinstance(exc, ssl.SSLError):
        return "TLS_HANDSHAKE" if stage == "tls" else "TLS_IO"
    if isinstance(exc, socket.gaierror):
        return "DNS"
    if isinstance(exc, TimeoutError):
        return stage.upper() + "_TIMEOUT"
    if isinstance(exc, ConnectionResetError):
        return "RESET"
    if isinstance(exc, ConnectionRefusedError):
        return "REFUSED"
    if getattr(exc, "errno", None) in (errno.ENETUNREACH, errno.EHOSTUNREACH):
        return "UNREACHABLE"
    return "UNKNOWN"


def exact(conn, n):
    data = bytearray()
    while len(data) < n:
        chunk = conn.recv(n - len(data))
        if not chunk:
            raise Failure("PROXY_EOF")
        data.extend(chunk)
    return data


def negotiate(conn, port, host=None):
    conn.sendall(b"\x05\x01\x00")
    if exact(conn, 2) != b"\x05\x00":
        raise Failure("PROXY_CONFIG")
    target = b"\x01\x7f\0\0\1"
    if host:
        domain = host.encode("ascii")
        target = bytes((3, len(domain))) + domain
    conn.sendall(b"\x05\x01\x00" + target + port.to_bytes(2, "big"))
    reply = exact(conn, 4)
    if reply[:3] != b"\x05\0\0" or reply[3] not in (1, 4):
        raise Failure("PROXY_REJECTED")
    exact(conn, 6 if reply[3] == 1 else 18)


def response(conn, row, mark, start, upload):
    # Only the fixture's bounded HTTP/1.1 Content-Length contract is accepted.
    buf = bytearray()
    mark("headers")
    while b"\r\n\r\n" not in buf:
        chunk = conn.recv(4096)
        if not chunk:
            raise Failure("HTTP_EOF")
        if not buf:
            row["ttfb_ms"] = elapsed(start)
        buf.extend(chunk)
        if len(buf) > 16384:
            raise Failure("HTTP_PROTOCOL")
    head, body = buf.split(b"\r\n\r\n", 1)
    lines = head.split(b"\r\n")
    status = lines[0].split()
    if (len(status) < 2 or status[0] != b"HTTP/1.1"
            or len(status[1]) != 3 or not status[1].isdigit()):
        raise Failure("HTTP_PROTOCOL")
    code = row["http_status"] = int(status[1])
    if code >= 500:
        raise Failure("SERVER_ERROR")
    if code == 206:
        raise Failure("PARTIAL_RESPONSE")
    if code != 200:
        raise Failure("UPLOAD_REJECTED" if upload else "HTTP_STATUS")
    lengths = [v.partition(b":")[2].strip() for v in lines[1:]
               if v.lower().startswith(b"content-length:")]
    if any(v.lower().startswith(b"transfer-encoding:") for v in lines[1:]):
        raise Failure("HTTP_PROTOCOL")
    if len(lengths) != 1 or not lengths[0].isdigit() or len(lengths[0]) > 9:
        raise Failure("HTTP_PROTOCOL")
    size = row["declared_bytes"] = int(lengths[0])
    if size > len(BODY):
        raise Failure("UNEXPECTED_LENGTH")
    mark("body")
    row["received_bytes"] = len(body)
    while len(body) < size:
        chunk = conn.recv(min(16384, size - len(body)))
        if not chunk:
            row["partial_sha256"] = digest(body)
            raise Failure("TRUNCATED")
        body.extend(chunk)
        row["received_bytes"] = len(body)
    if len(body) != size:
        raise Failure("UNEXPECTED_LENGTH")
    row["sha256"] = digest(body)
    if upload:
        mark("receipt")
        try:
            result = json.loads(body)
        except (ValueError, RecursionError):
            raise Failure("INVALID_RECEIPT")
        if not isinstance(result, dict):
            raise Failure("INVALID_RECEIPT")
        row["receipt"] = {"received": result.get("received")
                          if type(result.get("received")) is int else None,
                          "digest_matches": result.get("sha256") == digest(UPLOAD)}
        if row["receipt"]["received"] != len(UPLOAD):
            raise Failure("UPLOAD_INCOMPLETE")
        if result.get("sha256") != digest(UPLOAD):
            raise Failure("UPLOAD_INTEGRITY")
        row["upload_confirmed_ms"] = elapsed(start)
        row["upload_Bps"] = round(len(UPLOAD) / (time.monotonic() - start))
    else:
        if len(body) != len(BODY) or size != len(BODY):
            raise Failure("UNEXPECTED_LENGTH")
        if digest(body) != digest(BODY):
            raise Failure("WRONG_CONTENT")
        row["download_Bps"] = round(len(body) / (time.monotonic() - start))


def elapsed(start):
    return round((time.monotonic() - start) * 1000, 3)


def dns_fixture(port):
    # Fixed .test A query. No system resolver or public upstream is used.
    question = b"\x07invalid\x04test\x00\x00\x01\x00\x01"
    query = struct.pack("!6H", 123, 0x0100, 1, 0, 0, 0) + question
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as sock:
        sock.settimeout(0.3)
        sock.connect(("127.0.0.1", port))
        sock.send(query)
        answer = sock.recv(512)
    if answer == struct.pack("!6H", 123, 0x8183, 1, 0, 0, 0) + question:
        raise socket.gaierror(socket.EAI_NONAME, "NXDOMAIN")
    raise Failure("UNKNOWN")


class NegativeDNS(socketserver.BaseRequestHandler):
    def handle(self):
        query, sock = self.request
        if not self.server.drop:
            sock.sendto(query[:2] + b"\x81\x83" + query[4:], self.client_address)


def probe(case, host, port, proxy, context, *, authorized=False):
    upload = case.startswith("upload")
    tls = authorized or case in ("https", "certificate", "handshake")
    row = dict(case=case, observer="application_client", protocol="HTTPS" if tls else "HTTP",
               method="POST" if upload else "GET", destination=host, port=port,
               timestamp=time.time(), expected_bytes=len(UPLOAD if upload else BODY),
               expected_sha256=digest(UPLOAD if upload else BODY), timings_ms={},
               setup_ok=False, verified=False, cause="UNKNOWN")
    stage = None
    started = tick = time.monotonic()

    def mark(next_stage):
        nonlocal stage, tick
        if stage:
            row["timings_ms"][stage] = elapsed(tick)
        stage, tick = next_stage, time.monotonic()

    try:
        with ExitStack() as stack:
            mark("dns")
            if case in ("dns", "dns_loss"):
                row.update(protocol="DNS/UDP", method="A", query="invalid.test")
                dns_fixture(port)
            if not authorized:
                mark("numeric_lookup")
                row["timings_ms"].pop("dns")
            addr = socket.getaddrinfo("127.0.0.1" if proxy else host, proxy or port, type=socket.SOCK_STREAM,
                                      flags=0 if authorized else socket.AI_NUMERICHOST)[0]
            row["family"] = addr[0].name
            mark("tcp")
            conn = stack.enter_context(socket.socket(addr[0], socket.SOCK_STREAM))
            conn.settimeout(0.25 if case == "tcp_timeout" else 3)
            conn.connect(addr[4])
            row["tcp_connected"] = True
            if proxy:
                mark("socks")
                negotiate(conn, port, host if authorized else None)
            if tls:
                mark("tls")
                name = host if authorized else "localhost"
                if case == "certificate":
                    name = "invalid.test"
                conn = stack.enter_context(context.wrap_socket(conn, server_hostname=name))
            row["setup_ok"] = True
            mark("upload" if upload else "request")
            payload = UPLOAD if upload else b""
            if case == "upload_short":
                payload = payload[:4096]
            if case == "upload_corrupt":
                payload = b"!" + payload[1:]
            start = time.monotonic()
            authority = host if authorized else "localhost"
            req = (f"{row['method']} /{case} HTTP/1.1\r\nHost: {authority}\r\n"
                   f"Content-Length: {len(payload)}\r\nConnection: close\r\n\r\n")
            conn.sendall(req.encode() + payload)
            conn.settimeout(0.6 if case == "stall" else 3)
            response(conn, row, mark, start, upload)
            row.update(result="PASS", verified=True, failure=None, cause=None)
    except (OSError, Failure) as exc:
        kind = classify(exc, stage)
        result = "INCONCLUSIVE" if kind == "UNKNOWN" else "FAIL"
        if kind in ("PARTIAL_RESPONSE", "UPLOAD_INCOMPLETE") or (
            stage == "body" and row.get("received_bytes") and kind in
                ("TRUNCATED", "BODY_TIMEOUT", "RESET")):
            result = "PARTIAL"
        row.update(result=result, failure=kind, failure_stage=stage,
                   cause=attribution(kind))
    mark(None)
    row.update(total_ms=elapsed(started), expected_failure=CASES[case],
               matched=row["failure"] == CASES[case])
    return row

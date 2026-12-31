"""Linux standalone ANI integration and loopback measurement. Run after cargo build."""
import concurrent.futures
import contextlib
import json
import os
from pathlib import Path
import socket
import socketserver
import statistics
import subprocess
import tempfile
import threading
import time


class Echo(socketserver.BaseRequestHandler):
    def handle(self):
        while data := self.request.recv(65536):
            self.request.sendall(data)


def receive(s, size):
    data = bytearray()
    while len(data) < size:
        part = s.recv(size - len(data))
        assert part
        data.extend(part)
    return data


def client(i):
    start = time.monotonic()
    with socket.create_connection(ports[i % 2], timeout=10) as s:
        if i % 2:
            s.sendall(f"CONNECT echo.test:{port} HTTP/1.1\r\nHost: echo.test\r\n\r\nx".encode())
            reply = b"HTTP/1.1 200 Connection Established\r\n\r\nx"
            assert receive(s, len(reply)) == reply
        else:
            s.sendall(b"\x05\x01\x00")
            assert receive(s, 2) == b"\x05\x00"
            s.sendall(b"\x05\x01\x00\x03\x09localhost" + port.to_bytes(2, "big") + b"x")
            assert receive(s, 10)[:2] == b"\x05\x00"
            assert receive(s, 1) == b"x"
        latency = 1000 * (time.monotonic() - start)
        barrier.wait(10)
        data = bytes(range(256)) * 128
        for _ in range(32):
            s.sendall(data)
            assert receive(s, len(data)) == data
        s.shutdown(socket.SHUT_WR)
        assert s.recv(1) == b""
        return latency


with tempfile.TemporaryDirectory() as root, contextlib.ExitStack() as stack:
    local = ("127.0.0.1", 0)
    echo = stack.enter_context(socketserver.ThreadingTCPServer(local, Echo))
    port = echo.server_address[1]
    threading.Thread(target=echo.serve_forever, daemon=True).start()
    stack.callback(echo.shutdown)
    with socket.socket() as a, socket.socket() as b:
        a.bind(local)
        b.bind(local)
        ports = [a.getsockname(), b.getsockname()]
    folder = Path(root, "native-dialer")
    folder.mkdir(mode=0o700)
    config = folder / "ani.json"
    binary = os.getenv("DIALER", "target/debug/native-dialer")
    env = dict(os.environ, XDG_CONFIG_HOME=root, XRAY="/does/not/exist")
    example = json.loads(Path("docs/adaptive-network/ani.example.json").read_text())
    for invalid in [dict(example, version=2), dict(example, unexpected=True),
                    dict(example, direct=dict(example["direct"], socks5="0.0.0.0:1080")),
                    dict(example, direct=dict(example["direct"], hosts={"echo.test": []}))]:
        config.write_text(json.dumps(invalid))
        config.chmod(0o600)
        assert subprocess.run([binary, "direct"], env=env, timeout=3).returncode != 0
    config.unlink()
    assert subprocess.run([binary, "direct"], env=env, timeout=3).returncode != 0
    config.write_text(json.dumps(dict(version=1, direct=dict(
        socks5="%s:%s" % ports[0], http_connect="%s:%s" % ports[1],
        urgent_sni=bool(os.getenv("ANI_OOB")), split_prefix=bool(os.getenv("ANI_OOB_PREFIX")), system_dns=True, hosts={"echo.test": ["127.0.0.1"], "localhost": []}))))
    config.chmod(0o600)
    proc = subprocess.Popen([binary, "direct"], env=env)
    stack.callback(proc.wait, 6)
    stack.callback(proc.terminate)
    for _ in range(100):
        assert proc.poll() is None
        try:
            slow = stack.enter_context(socket.create_connection(ports[0], timeout=5))
            break
        except ConnectionRefusedError:
            time.sleep(.02)
    else:
        raise TimeoutError("proxy startup")
    with socket.create_connection(ports[1], timeout=3) as denied:
        denied.sendall(b"CONNECT denied.invalid:443 HTTP/1.1\r\n\r\n")
        assert denied.recv(128).startswith(b"HTTP/1.1 403")
    if os.getenv("ANI_OOB"):
        import ssl
        from hello import check_oob

        outgoing = ssl.MemoryBIO()
        tls = ssl.create_default_context().wrap_bio(
            ssl.MemoryBIO(), outgoing, server_hostname="echo.test"
        )
        with contextlib.suppress(ssl.SSLWantReadError):
            tls.do_handshake()
        hello = outgoing.read()
        with socket.create_server(local) as listener, socket.create_connection(ports[1], timeout=5) as client_socket:
            listener.settimeout(5)
            dest = listener.getsockname()[1]
            client_socket.sendall(f"CONNECT echo.test:{dest} HTTP/1.1\r\n\r\n".encode())
            reply = b"HTTP/1.1 200 Connection Established\r\n\r\n"
            assert receive(client_socket, len(reply)) == reply
            with listener.accept()[0] as peer:
                peer.settimeout(5)
                client_socket.sendall(hello)
                check_oob(peer)
                assert receive(peer, len(hello)) == hello
    n = 16
    barrier = threading.Barrier(n)
    start = time.monotonic()
    with concurrent.futures.ThreadPoolExecutor(n) as pool:
        times = list(pool.map(client, range(n)))
    elapsed = time.monotonic() - start
    stat = Path(f"/proc/{proc.pid}/stat").read_text().split()
    rss = Path(f"/proc/{proc.pid}/status").read_text().split("VmHWM:")[1].split()[0]
    print("clients", n, "median ms", statistics.median(times), "MiB/s", n / elapsed,
          "peak KiB", rss, "cpu s", (int(stat[13]) + int(stat[14])) / os.sysconf("SC_CLK_TCK"))
    state = json.loads((folder / "ani-state.json").read_text())
    assert sum(s["ok"] for s in state["entries"].values()) == n + int(bool(os.getenv("ANI_OOB")))
    proc.terminate()
    assert proc.wait(5) == 0
    assert slow.recv(1) == b""

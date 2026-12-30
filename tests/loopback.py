"""Stock Xray client -> native dialer -> stock Xray TLS server -> echo."""

import concurrent.futures, json, os, pathlib, socket, socketserver, statistics
import subprocess as sp, tempfile, threading, time, uuid, contextlib

binary = os.path.abspath(os.environ.get("DIALER", "target/debug/native-dialer"))
xray = os.path.abspath(os.environ.get("XRAY", "Xray-linux-64/xray"))
local = "127.0.0.1"
bulk = os.getenv("BULK") == "1"


class Echo(socketserver.BaseRequestHandler):
    def handle(self):
        while data := self.request.recv(65536):
            self.request.sendall(data)


def receive(s, n):
    data = bytearray()
    while len(data) < n:
        chunk = s.recv(n - len(data))
        assert chunk
        data.extend(chunk)
    assert len(data) == n
    return data


def probe(_, hold=None):
    start = time.monotonic()
    with socket.create_connection((local, socks), timeout=10) as s:
        s.settimeout(10)
        s.sendall(b"\x05\x01\x00")
        assert receive(s, 2) == b"\x05\x00"
        s.sendall(
            b"\x05\x01\x00\x01"
            + socket.inet_aton(local)
            + echo.server_address[1].to_bytes(2, "big")
        )
        assert receive(s, 10)[:2] == b"\x05\x00"
        s.sendall(b"x")
        assert receive(s, 1) == b"x"
        if hold is not None:
            hold.append(s.dup())
            return
        latency = (time.monotonic() - start) * 1000
        if _ == 0 and os.getenv("HOLD_SECONDS"):
            time.sleep(int(os.environ["HOLD_SECONDS"]))
        data = bytes(range(256)) * 128
        if bulk:
            payload = data * 32 * int(os.getenv("MIB","1"))
            sender = threading.Thread(target=s.sendall, args=(payload,))
            sender.start()
            assert receive(s, len(payload)) == payload
            sender.join()
        else:
            for i in range(32):
                s.sendall(data)
                assert receive(s, len(data)) == data
        return latency


with tempfile.TemporaryDirectory() as root, contextlib.ExitStack() as stack:
    os.chdir(root)

    def launch(args, **env):
        p = sp.Popen(args, env=dict(os.environ, **env), stdout=sp.DEVNULL)
        stack.callback(p.wait)
        stack.callback(p.terminate)
        return p

    def save(name, obj):
        pathlib.Path(name).write_text(json.dumps(obj))

    held = [socket.socket() for _ in range(2)]
    for s in held:
        s.bind((local, 0))
    port, socks = [s.getsockname()[1] for s in held]
    for s in held:
        s.close()
    echo = stack.enter_context(socketserver.ThreadingTCPServer((local, 0), Echo))
    threading.Thread(target=echo.serve_forever, daemon=True).start()
    sp.run(
        [
            "openssl",
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-keyout",
            "key",
            "-out",
            "cert",
            "-days",
            "1",
            "-subj",
            "/CN=localhost",
            "-addext",
            "subjectAltName=DNS:localhost",
            "-addext",
            "basicConstraints=CA:FALSE",
        ],
        check=True,
        stderr=sp.DEVNULL,
    )
    uid = str(uuid.uuid4())
    ws = dict(
        network="ws", security="tls", wsSettings=dict(host="localhost", path="/test")
    )
    xhttp = os.getenv("ANI_XHTTP") == "1"
    if xhttp:
        ws = dict(network="xhttp", security="tls",
                  xhttpSettings=dict(host="localhost", path="/test", mode="packet-up"))
    server = dict(
        ws,
        tlsSettings=dict(
            certificates=[
                dict(
                    certificateFile=os.path.abspath("cert"),
                    keyFile=os.path.abspath("key"),
                )
            ]
        ),
    )
    save(
        "server.json",
        dict(
            inbounds=[
                dict(
                    listen=local,
                    port=port,
                    protocol="vless",
                    settings=dict(clients=[dict(id=uid)], decryption="none"),
                    streamSettings=server,
                )
            ],
            outbounds=[
                dict(
                    protocol="freedom",
                    settings=dict(
                        finalRules=[
                            dict(
                                action="allow", ip=[local], port=echo.server_address[1]
                            ),
                            dict(action="block"),
                        ]
                    ),
                )
            ],
        ),
    )
    launch([xray, "run", "-c", "server.json"])
    reset = bool(os.getenv("ANI_RESET"))
    if os.getenv("INSPECT_HELLO") or reset:
        from hello import observe

        port, reset_next = observe(stack, port, reset)
    os.mkdir("native-dialer", 0o700)
    save(
        "native-dialer/profile.json",
        dict(
            xhttp=xhttp,
            performance=os.getenv("PERFORMANCE") == "1",
            backend=os.getenv("BACKEND", "openssl"),
            address=local,
            host="localhost",
            port=port,
            path="/test",
            id=uid,
            encryption="none",
            early=int(os.getenv("EARLY", "2048")),
            xray=xray,
            socks=socks,
        ),
    )
    os.chmod("native-dialer/profile.json", 0o600)
    if os.getenv("ANI_RECOVERY") or reset:
        save("native-dialer/ani.json", dict(version=1, recovery=True,recovery_urgent=bool(os.getenv("ANI_OOB"))))
        os.chmod("native-dialer/ani.json", 0o600)
    env = dict(XDG_CONFIG_HOME=root, SSL_CERT_FILE=os.path.abspath("cert"))
    if os.getenv("UNTRUSTED"):
        del env["SSL_CERT_FILE"]
    p = launch([binary, "serve"], **env)
    for _ in range(100):
        assert p.poll() is None
        if pathlib.Path("native-dialer/control").exists():
            break
        time.sleep(0.05)
    else:
        raise TimeoutError("supervisor")
    # Keep the negative SOCKS negotiation test in the standard suite.
    if not bulk:
        with socket.create_connection((local, socks), timeout=3) as s:
            s.sendall(b"\x05\x01\x02")
            assert receive(s, 2) == b"\x05\xff"
    if reset:
        cold=probe(0)
        if os.getenv("ANI_BENCH"):
            reset_next()
            warm=probe(1)
            print("reset_ms",cold,warm)
        entries = json.loads(pathlib.Path("native-dialer/ani-state.json").read_text())["entries"]
        strategy = "UrgentSni" if os.getenv("ANI_OOB") else "FirstWrite"
        assert any(strategy in k and v["ok"] == (2 if os.getenv("ANI_BENCH") else 1) for k, v in entries.items()), entries
        print("Recovered after one TLS reset")
    elif xhttp:
        probe(0)
        print("XHTTP upload and download verified")
    elif os.getenv("HOLD_CONNECTIONS"):

        def status():
            return sp.check_output(
                [binary, "status"], env=dict(os.environ, **env), text=True
            )

        held = []
        try:
            for i in range(int(os.environ["HOLD_CONNECTIONS"])):
                probe(i, held)
            for sock in held:
                sock.sendall(b"ok")
                assert receive(sock, 2) == b"ok"
            report = status()
            assert f"Sessions {len(held)}/" in report
            print("verified", len(held), report, flush=True)
            if "Control at capacity" in report:
                start = time.monotonic()
                try:
                    probe(0)
                except (AssertionError, ConnectionError):
                    assert 2.5 < time.monotonic() - start < 8
                else:
                    raise AssertionError("exceeded session limit")
                held.pop().close()
                probe(0, held)
            print(
                "RSS KiB",
                pathlib.Path(f"/proc/{p.pid}/status")
                .read_text()
                .split("VmRSS:")[1]
                .split()[0],
            )
        finally:
            for sock in held:
                sock.close()
        for _ in range(100):
            if "Sessions 0/" in status():
                break
            time.sleep(0.05)
        else:
            raise AssertionError("sessions did not drain")
        probe(0)
    elif os.getenv("UNTRUSTED"):
        try:
            probe(0)
        except (AssertionError, ConnectionError):
            assert p.poll() is None
            print("Untrusted certificate connection rejected")
        else:
            raise AssertionError("untrusted connection succeeded")
    else:
        start = time.monotonic()
        with concurrent.futures.ThreadPoolExecutor(int(os.getenv("CLIENTS","4"))) as pool:
            times = list(pool.map(probe, range(16)))
        stat = pathlib.Path(f"/proc/{p.pid}/stat").read_text().split()
        rss = (
            pathlib.Path(f"/proc/{p.pid}/status")
            .read_text()
            .split("VmHWM:")[1]
            .split()[0]
        )
        print(
            os.getenv("BACKEND", "openssl"),
            "cpu s",
            (int(stat[13]) + int(stat[14])) / os.sysconf("SC_CLK_TCK"),
            "peak KiB",
            rss,
            "max ms",
            sorted(times)[-1],
            "median ms",
            statistics.median(times),
            "MiB/s",
            16 * int(os.getenv("MIB","1")) / (time.monotonic() - start),
        )
    sp.run([binary, "stop"], env=dict(os.environ, **env), check=True, stdout=sp.DEVNULL)
    assert p.wait(timeout=5) == 0
    assert not pathlib.Path("native-dialer/control").exists()

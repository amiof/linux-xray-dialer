"""Independent Phase 3 loopback diagnostics. Run from the repository root."""
import argparse
import contextlib
import errno
import json
import os
from pathlib import Path
import platform
import re
import select
import signal
import socket
import socketserver
import ssl
import subprocess
import sys
import tempfile
import threading
import time

from lab_http import CASES, TRANSFER, Endpoint, Failure, NegativeDNS, digest, elapsed, probe
from lab_support import certificate, client_profile, local, server_config

DIALER = Path("target/debug/native-dialer").resolve()
XRAY = Path("Xray-linux-64/xray").resolve()
XRAY_SHA = "1c5640ac2686869b34620ced0677c46482279bd371fb290dc4bade4a5fec7fcd"
OWNERS = {"plain": "client", "ipv6": "client", "direct": "ANI Direct TCP, client TLS",
          "off": "Rust OpenSSL WS (ANI off)",
          "native": "Rust OpenSSL WS", "managed": "Xray XHTTP pinned TLS",
          "lifecycle": "fixture child"}


class Server(socketserver.ThreadingTCPServer):
    daemon_threads = True


class Server6(Server):
    address_family = socket.AF_INET6


class BadTLS(socketserver.BaseRequestHandler):
    def handle(self):
        self.request.settimeout(2)
        self.request.recv(4096)
        self.request.sendall(b"HTTP/1.1 400 Bad Request\r\n\r\n")


def sample(pid):
    root = Path("/proc") / str(pid)
    try:
        fields = (root / "stat").read_text().rsplit(")", 1)[1].split()
        return dict(cpu_s=(int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK"),
                    peak_kib=int((root / "status").read_text().split("VmHWM:")[1].split()[0]),
                    fds=len(list((root / "fd").iterdir())))
    except (OSError, ValueError, IndexError):
        return None


def stop(child, metrics):
    start = time.monotonic()
    metrics["lifetime_ms"] = elapsed(metrics.pop("spawn_time"))
    metrics["before_stop"] = sample(child.pid)
    if child.stdin:
        with contextlib.suppress(BrokenPipeError):
            child.stdin.close()
    elif child.poll() is None:
        child.terminate()
    try:
        child.wait(timeout=5)
    except subprocess.TimeoutExpired:
        metrics["forced_kill"] = True
        child.kill()
        child.wait(timeout=3)
    if child.stdout:
        child.stdout.close()
    metrics.update(exit_code=child.returncode, shutdown_ms=elapsed(start))


def launch(stack, metrics, args, root, pipe=False):
    env = dict(os.environ, XDG_CONFIG_HOME=str(root), SSL_CERT_FILE=str(root / "cert"))
    env.pop("XRAY", None)
    metrics["spawn_time"] = time.monotonic()
    child = subprocess.Popen(args, cwd=root, env=env, stderr=subprocess.DEVNULL,
                             stdin=subprocess.PIPE if pipe else subprocess.DEVNULL,
                             stdout=subprocess.PIPE if pipe else subprocess.DEVNULL)
    stack.callback(stop, child, metrics)
    return child


def ready(child, test, timeout=8, cancel=None):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if cancel and cancel.is_set():
            raise Failure("CANCELLED")
        if child.poll() is not None:
            raise Failure("BACKEND_EXIT")
        if test():
            return
        time.sleep(0.01)
    raise Failure("STARTUP_TIMEOUT")


def lifecycle(root, report):
    for case in ("STARTUP_TIMEOUT", "CANCELLED", "BACKEND_EXIT"):
        metrics = {}
        row = dict(case=case, timestamp=time.time(), observer="process_supervisor",
                   protocol="process", destination="local child", metrics=metrics,
                   result="INCONCLUSIVE", matched=False, cause="UNKNOWN")
        start = time.monotonic()
        with contextlib.ExitStack() as stack:
            code = "import time; time.sleep(10)"
            if case == "BACKEND_EXIT":
                code = "print('ready', flush=True); input(); raise SystemExit(17)"
            child = launch(stack, metrics, [sys.executable, "-I", "-c", code], root,
                           pipe=case == "BACKEND_EXIT")
            cancel = threading.Event()
            if case == "CANCELLED":
                timer = threading.Timer(0.05, cancel.set)
                timer.start()
                stack.callback(timer.cancel)
            stage = "startup"
            try:
                if case == "BACKEND_EXIT":
                    ready(child, lambda: bool(select.select([child.stdout], [], [], 0)[0]), 2)
                    if os.read(child.stdout.fileno(), 128) != b"ready\n":
                        raise Failure("READINESS_ERROR")
                    metrics["startup_ms"] = elapsed(start)
                    stage = "running"
                    child.stdin.write(b"stop\n")
                    child.stdin.flush()
                ready(child, lambda: False, 0.15 if case == "STARTUP_TIMEOUT" else 2, cancel)
            except Failure as e:
                row.update(failure=str(e), matched=str(e) == case, failure_stage=stage,
                           result="INCONCLUSIVE" if str(e) == "CANCELLED" else "FAIL")
            row["detection_ms"] = elapsed(start)
        report["observations"].append(row)


def free_port():
    with socket.socket() as sock:
        sock.bind((local, 0))
        return sock.getsockname()[1]


def save(path, obj):
    path.write_text(json.dumps(obj))
    path.chmod(0o600)


def backend(stack, root, mode, target, report):
    folder = root / "native-dialer"
    folder.mkdir(mode=0o700)
    cfg = dict(version=1, recovery=mode != "direct")
    socks = free_port()
    direct = mode == "direct"
    if direct:
        cfg["direct"] = dict(socks5=f"{local}:{socks}", system_dns=False, hosts={local: [local]})
    else:
        if digest(XRAY.read_bytes()) != XRAY_SHA:
            raise Failure("UNVERIFIED_XRAY")
        report["core"] = dict(version="26.12.22", sha256=XRAY_SHA)
        managed = mode == "managed"
        port = free_port()
        uid, server = server_config(root, port, target, managed)
        save(root / "server.json", server)
        remote = launch(stack, report.setdefault("server", {}),
                        [XRAY, "run", "-c", "server.json"], root)

        def listening():
            try:
                with socket.create_connection((local, port), timeout=0.1):
                    return True
            except OSError:
                return False

        ready(remote, listening)
        profile = client_profile(uid, port, socks, str(XRAY), managed)
        if managed:
            profile["pcs"] = digest(ssl.PEM_cert_to_DER_cert((root / "cert").read_text()))
        save(folder / "profile.json", profile)
    if mode != "off":
        save(folder / "ani.json", cfg)
    metrics = report.setdefault("dialer", {})
    report["dialer_sha256"] = digest(DIALER.read_bytes())
    args = [DIALER, "direct", "--desktop"] if direct else [DIALER, "serve"]
    start = time.monotonic()
    child = launch(stack, metrics, args, root, direct)
    if direct:
        buf = bytearray()

        def bound():
            if select.select([child.stdout], [], [], 0)[0]:
                buf.extend(os.read(child.stdout.fileno(), 128))
            return buf == b"ready\n"

        ready(child, bound)
    else:
        ready(child, (folder / "control").exists)
    metrics.update(startup_ms=elapsed(start), ready=sample(child.pid))
    return socks, child


def count(root):
    path = root / "native-dialer/ani-state.json"
    if not path.exists():
        return 0
    return sum(v["ok"] for v in json.loads(path.read_text())["entries"].values())


def endpoint(stack, root, host, handler):
    cls = Server6 if host == "::1" else Server
    server = stack.enter_context(cls((host, 0), handler))
    server.tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    server.tls.load_cert_chain(root / "cert", root / "key")
    threading.Thread(target=server.serve_forever, args=(0.03,), daemon=True).start()
    stack.callback(server.shutdown)
    return server.server_address[1]


def special(stack, root, case, port):
    if case in ("dns", "dns_loss"):
        server = stack.enter_context(socketserver.UDPServer((local, 0), NegativeDNS))
        server.drop = case == "dns_loss"
        server.timeout = 1
        thread = threading.Thread(target=server.handle_request, daemon=True)
        thread.start()
        stack.callback(thread.join, 1.1)
        return server.server_address[1]
    if case == "handshake":
        return endpoint(stack, root, local, BadTLS)
    if case in ("refusal", "tcp_timeout"):
        sock = stack.enter_context(socket.socket())
        sock.bind((local, 0))
        if case == "tcp_timeout":
            # Linux: fill the zero-backlog accept queue without changing host settings.
            sock.listen(0)
            stack.enter_context(socket.create_connection(sock.getsockname(), timeout=1))
        return sock.getsockname()[1]
    return port


def exercise(mode, root, report, attempts):
    if mode == "lifecycle":
        for attempt in range(attempts):
            lifecycle(root, report)
            for row in report["observations"][-3:]:
                row["attempt"] = attempt + 1
        return
    certificate(root)
    ctx = ssl.create_default_context(cafile=str(root / "cert"))
    host = "::1" if mode == "ipv6" else local
    with contextlib.ExitStack() as stack:
        port = endpoint(stack, root, host, Endpoint)
        proxy = child = None
        if mode in ("direct", "off", "native", "managed"):
            proxy, child = backend(stack, root, mode, port, report)
        cases = CASES if mode == "plain" else TRANSFER
        for attempt in range(attempts):
            for case in cases:
                if child and child.poll() is not None:
                    raise Failure("BACKEND_EXIT")
                before = count(root)
                with contextlib.ExitStack() as fixtures:
                    dest = special(fixtures, root, case, port)
                    row = probe(case, host, dest, proxy, ctx)
                row["attempt"] = attempt + 1
                if child:
                    row["dialer_sample"] = sample(child.pid)
                    row["ani_ok_delta"] = count(root) - before
                    row["ani_observer"] = "private_state_snapshot"
                report["observations"].append(row)
        if child and child.poll() is not None:
            raise Failure("BACKEND_EXIT")
    report["ani_ok_total"] = count(root) if child else None


def summarize(rows):
    n = len(rows)
    good = sum(r["verified"] for r in rows)
    return dict(attempts=n, verified=good, setup_ok=sum(r["setup_ok"] for r in rows),
                setup_without_transfer=sum(r["setup_ok"] and not r["verified"] for r in rows),
                success_rate=good / n if n else None,
                failure_rate=sum(r["result"] in ("FAIL", "PARTIAL") for r in rows) / n
                if n else None, inconclusive=sum(r["result"] == "INCONCLUSIVE" for r in rows))


def run(mode, attempts):
    start = time.monotonic()
    rows = []
    report = dict(runner_before=sample(os.getpid()), config_id="lab-v1/" + mode,
                  transport_owner=OWNERS[mode],
                  mode=mode, timestamp=time.time(), observations=rows,
                  backend=mode, repetitions=attempts, observer="lab_runner")
    cpu = time.process_time()
    try:
        with tempfile.TemporaryDirectory() as directory:
            exercise(mode, Path(directory), report, attempts)
    except (OSError, Failure, subprocess.SubprocessError) as exc:
        report["error"] = str(exc) if isinstance(exc, Failure) else type(exc).__name__
        report["validation"] = "INCONCLUSIVE"
        report["stage"] = "running" if rows else "startup"
        if mode == "ipv6" and isinstance(exc, OSError) and exc.errno in (
                errno.EAFNOSUPPORT, errno.EADDRNOTAVAIL):
            report["validation"] = "UNSUPPORTED"
    else:
        report["validation"] = "PASS" if rows and all(r["matched"] for r in rows) else "FAIL"
    for row in rows:
        row["transport_owner"] = OWNERS[mode]
    if mode != "lifecycle":
        report["summary"] = summarize(rows)
        report["controls"] = summarize([r for r in rows if r["expected_failure"] is None])
        report["controls_by_attempt"] = [
            summarize([r for r in rows if r["attempt"] == i and r["expected_failure"] is None])
            for i in range(1, attempts + 1)]
    if mode in ("direct", "native") and rows:
        # Per-request attribution is only meaningful for one recorded success per trial.
        aligned = (report.get("ani_ok_total") == len(rows)
                   and all(r.get("ani_ok_delta") == 1 for r in rows))
        report["ani_comparison"] = dict(
            result="PASS" if aligned else "INCONCLUSIVE",
            recorded_without_transfer=sum(not r["verified"] for r in rows) if aligned else None)
    if report.get("dialer", {}).get("forced_kill") or (
            "dialer" in report and report["dialer"].get("exit_code") != 0) or (
            report.get("server", {}).get("forced_kill")):
        report["validation"] = "INCONCLUSIVE"
    for metrics in (report.get("dialer", {}), report.get("server", {})):
        if metrics.get("before_stop") and metrics.get("shutdown_ms") is not None:
            metrics["mean_cpu_percent_one_core"] = round(
                metrics["before_stop"]["cpu_s"] * 100000 / max(1, metrics["lifetime_ms"]), 3)
    report["duration_ms"] = elapsed(start)
    report["runner_after"] = sample(os.getpid())
    report["runner_cpu_s"] = time.process_time() - cpu
    return report


def authorized_run(host, network, attempts, proxy=None):
    """Explicit public HTTPS contract, independent of any running desktop profile."""
    context = ssl.create_default_context()
    rows = []
    report = dict(schema=1, environment="real-network", network=network,
                  os=platform.platform(), python=platform.python_version(),
                  backend=ssl.OPENSSL_VERSION, config_id="https-v1", observations=rows)

    def deadline(*_):
        raise TimeoutError("total deadline")

    previous = signal.signal(signal.SIGALRM, deadline)
    try:
        for attempt in range(attempts):
            for case in ("https", "upload"):
                signal.alarm(15)
                try:
                    row = probe(case, host, 443, proxy, context, authorized=True)
                finally:
                    signal.alarm(0)
                row.update(attempt=attempt + 1, transport_owner="client TLS via local SOCKS" if proxy else "client TLS via OS route")
                rows.append(row)
    except KeyboardInterrupt:
        report["cancelled"] = True
    finally:
        signal.signal(signal.SIGALRM, previous)
    report["summary"] = summarize(rows)
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode", choices=[*OWNERS, "all"], default="plain")
    parser.add_argument("--repeat", type=int, default=1)
    parser.add_argument("--authorized-https", metavar="HOST",
                        help="Only an authorized fixture host. Sends GET and POST via system routes.")
    parser.add_argument("--network-id", help="Non-sensitive label for authorized runs")
    parser.add_argument("--socks-port", type=int, help="Local SOCKS5 listener for authorized HTTPS only")
    args = parser.parse_args()
    if args.socks_port is not None and (not args.authorized_https or not 1 <= args.socks_port <= 65535):
        parser.error("supply --authorized-https and a valid local SOCKS port")
    if not 1 <= args.repeat <= 20:
        parser.error("repeat must be 1..20")
    if args.authorized_https is not None or args.network_id is not None:
        host = args.authorized_https or ""
        if (args.mode != "plain" or not re.fullmatch(r"[a-zA-Z0-9_-]{1,40}", args.network_id or "")
                or len(host) > 253 or "." not in host
                or not all(re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9-]{0,62}", part)
                           for part in host.split("."))):
            parser.error("authorized mode requires a DNS hostname and network ID, without lab modes")
        report = authorized_run(host, args.network_id, args.repeat, args.socks_port)
        print(json.dumps(report, indent=2))
        return 130 if report.get("cancelled") else int(report["summary"]["verified"] != 2 * args.repeat)
    modes = list(OWNERS) if args.mode == "all" else [args.mode]
    report = dict(schema=1, environment="laboratory", network="loopback",
                  os=platform.platform(), python=platform.python_version(), tls=ssl.OPENSSL_VERSION, runs=[])
    try:
        for mode in modes:
            report["runs"].append(run(mode, args.repeat))
    except KeyboardInterrupt:
        report["cancelled"] = True
    print(json.dumps(report, indent=2))
    return 130 if report.get("cancelled") else int(
        any(r["validation"] != "PASS" for r in report["runs"]))


if __name__ == "__main__":
    sys.exit(main())

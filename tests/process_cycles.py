"""Linux loopback lifecycle samples, no TUN or external endpoints."""
import concurrent.futures as futures
import contextlib
import collections
import json
import os
from pathlib import Path
import select
import socket
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path.cwd() / "tests"))
import diagnostics as lab
from lab_http import negotiate, digest
from lab_support import local, certificate, server_config, client_profile

binary = Path(os.environ.get("DIALER", lab.DIALER)).resolve()
assert digest(lab.XRAY.read_bytes()) == lab.XRAY_SHA
clock = time.monotonic


def counts(pid):
    result = collections.Counter()
    for fd in Path(f"/proc/{pid}/fd").iterdir():
        try:
            name = os.readlink(fd)
            category = name.split(":")[0]
            result[category if category in ("socket", "pipe", "anon_inode") else "other"] += 1
        except FileNotFoundError:
            pass
    return dict(result, total=sum(result.values()))


def wait_for(check, limit=8):
    end = clock() + limit
    while not (result := check()):
        if clock() > end:
            raise TimeoutError()
        time.sleep(.005)
    return result


def cycle(spec):
    mode, policy, number = spec
    direct = mode not in ("managed", "native")
    with tempfile.TemporaryDirectory() as tmp, contextlib.ExitStack() as stack:
        root = Path(tmp)
        folder = root / "native-dialer"
        folder.mkdir(mode=0o700)
        env = dict(os.environ, XDG_CONFIG_HOME=tmp, SSL_CERT_FILE=str(cert / "cert"),
                   NATIVE_LAB_TRACE="1")
        env.pop("XRAY", None)
        listener = stack.enter_context(socket.create_server((local, 0)))
        listener.settimeout(5)
        target = listener.getsockname()[1]
        port = lab.free_port()
        if direct:
            lab.save(folder / "ani.json", dict(version=1, direct=dict(
                socks5=f"{local}:{port}", hosts={local: [local]}, system_dns=False)))
        else:
            upstream = lab.free_port()
            uid, srv = server_config(cert, upstream, target, True)
            lab.save(root / "server.json", srv)
            remote = lab.launch(stack, {}, [lab.XRAY, "run", "-c", "server.json"], root)
            def listening():
                with socket.socket() as s:
                    return s.connect_ex((local, upstream)) == 0
            wait_for(listening)
            profile = client_profile(uid, upstream, port, str(lab.XRAY), True)
            if mode == "managed":
                profile["pcs"] = digest(lab.ssl.PEM_cert_to_DER_cert((cert / "cert").read_text()))
            lab.save(folder / "profile.json", profile)
            lab.save(folder / "ani.json", dict(version=1, recovery=True))
        trace = stack.enter_context(tempfile.TemporaryFile())
        start = clock()
        row = dict(mode=mode, policy=policy, cycle=number, forced=False, incomplete=False)
        def mark(key):
            row[key] = round(1000*(clock()-start), 3)
        child = subprocess.Popen([binary, "direct", "--desktop"] if direct else [binary,"serve"],
                                 env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=trace)
        def cleanup():
            if child.poll() is None:
                child.kill()
                child.wait(5)
            child.stdout.close()
            child.stdin.close()
        stack.callback(cleanup)
        row["cold"] = counts(child.pid)
        if direct:
            assert select.select([child.stdout], [], [], 8)[0]
            assert child.stdout.readline() == b"ready\n"
        else:
            cold_children = {}
            def ready():
                path = Path(f"/proc/{child.pid}/task/{child.pid}/children")
                for pid in path.read_text().split():
                    if int(pid) not in cold_children:
                        with contextlib.suppress(FileNotFoundError):
                            cold_children[int(pid)] = counts(pid)
                return (folder / "control").exists()
            wait_for(ready)
        mark("ready_ms")
        def metrics():
            with socket.socket(socket.AF_UNIX) as s:
                s.settimeout(3)
                s.connect(str(folder / "control"))
                s.sendall(b"m")
                return json.loads(s.recv(65536))
        if not direct:
            xpid = metrics()["connection"]["pid"]
            row["xray_cold"] = cold_children.get(xpid)
        def snap():
            return dict(dialer=counts(child.pid), **({} if direct else {"xray": counts(xpid)}))
        row["ready"] = snap()
        peers = []
        for kind in (["healthy"]*4 if not direct else
                     ["healthy","stall","idle"] if mode == "mixed" else [mode]):
            client = stack.enter_context(socket.create_connection((local,port),timeout=5))
            negotiate(client,target)
            client.sendall(b"x")
            peer = stack.enter_context(listener.accept()[0])
            peer.settimeout(5)
            assert peer.recv(1)==b"x"
            peer.sendall(b"y")
            assert client.recv(1)==b"y"
            mark("last_byte_ms")
            peers.append((kind,client,peer))
        row["held"] = snap()
        def finish(kind, client, peer):
            with contextlib.suppress(OSError):
                peer.shutdown(socket.SHUT_WR)
                mark("peer_fin_ms")
                client.shutdown(socket.SHUT_WR)
            client.close()
            peer.close()
        for kind,client,peer in peers:
            if kind=="healthy":
                finish(kind,client,peer)
        if direct and mode in ("stall","mixed"):
            time.sleep(.6)
        if policy!="immediate":
            if mode in ("stall","mixed"):
                time.sleep(.9)
            for pair in peers:
                if pair[0]!="healthy":
                    finish(*pair)
        if policy=="zero":
            if direct:
                wait_for(lambda: counts(child.pid).get('socket',0)<=row['ready']['dialer'].get('socket',0))
            else:
                wait_for(lambda: metrics()["active"]==0)
            mark("zero_ms")
            row["zero"] = snap()
            time.sleep(.15)
            row["quiet"] = snap()
        mark("stop_ms")
        if direct:
            child.stdin.close()
        else:
            child.terminate()
        mark("delivered_ms")
        if policy=="immediate" and mode in ("stall","mixed"):
            time.sleep(.9)
            for pair in peers:
                if pair[0]=="stall":
                    finish(*pair)
        if hasattr(os,"pidfd_open"):
            fd=os.pidfd_open(child.pid)
            try:
                if select.select([fd],[],[],5)[0]:
                    mark("exit_ms")
            finally:
                os.close(fd)
        try:
            child.wait(5)
        except subprocess.TimeoutExpired:
            row["forced"]=True
            child.kill()
            child.wait(5)
        mark("reap_ms")
        row["shutdown_ms"]=round(row["reap_ms"]-row["stop_ms"],3)
        row["incomplete"]=child.returncode!=0 or (folder/"control").exists()
        row["released"]=not Path(f"/proc/{child.pid}").exists()
        if not direct:
            row["xray_released"]=not Path(f"/proc/{xpid}").exists()
        trace.seek(0)
        log=trace.read().decode(errors="replace")
        row["deadline"]="ANI shutdown deadline reached" in log
        row["events"]=[[x.split()[1],round(int(x.split()[2])/1000-start*1000,3)]
                       for x in log.splitlines() if x.startswith("lab-event ")]
        return row


if __name__=="__main__":
    with tempfile.TemporaryDirectory() as tmp, futures.ThreadPoolExecutor(4) as pool:
        cert=Path(tmp)
        certificate(cert)
        specs=[(m,p,i) for i in range(3) for m in ("healthy","idle","stall","mixed")
               for p in ("immediate","complete","zero")]
        specs.extend((m,"zero",i) for i in range(30) for m in ("native","managed"))
        for row in pool.map(cycle,specs):
            print(json.dumps(row),flush=True)

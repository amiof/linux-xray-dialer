"""Optional, loopback-only TLS record observation for the benchmark."""

import socket
import socketserver
import subprocess
import threading
import select
import struct


def inspect(record, server=False):
    # Feed the observed TLS record to tshark with synthetic TCP headers.
    dump = "\n".join(
        f"{i:06x} " + record[i : i + 16].hex(" ") for i in range(0, len(record), 16)
    )
    subprocess.run(
        [
            "text2pcap",
            "-q",
            "-T",
            "443,49152" if server else "49152,443",
            "-",
            "hello.pcapng",
        ],
        input=dump + "\n",
        text=True,
        check=True,
    )
    fields = [
        "handshake.ciphersuite",
        "handshake.extension.type",
        "handshake.extensions_supported_group",
        "handshake.sig_hash_alg",
        "handshake.extensions_alpn_str",
        "handshake.extensions.supported_version",
    ]
    if server:
        fields = [fields[0], fields[-1]]
        print("ServerHello")
    cmd = ["tshark", "-r", "hello.pcapng", "-T", "fields"]
    for field in fields:
        cmd.extend(["-e", "tls." + field])
    output = subprocess.check_output(cmd, text=True).strip().split("\t")
    for name, value in zip(fields, output):
        print(name, value, flush=True)


def check_oob(peer):
    assert select.select([], [], [peer], 3)[2], "missing TCP urgent data"
    assert peer.recv(1, socket.MSG_OOB) == b"a"


def observe(stack, port, reset=False, oob=False):
    seen = threading.Event()

    class Proxy(socketserver.BaseRequestHandler):
        def handle(self):
            if reset and not seen.is_set():
                seen.set()
                assert self.request.recv(1) == b"\x16"
                self.request.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER, struct.pack("ii", 1, 0))
                self.request.close()
                return
            if reset and oob:
                check_oob(self.request)
            with socket.create_connection(("127.0.0.1", port)) as upstream:
                if not seen.is_set():
                    seen.set()
                    header = self.request.recv(5, socket.MSG_WAITALL)
                    record = header + self.request.recv(
                        int.from_bytes(header[3:], "big"), socket.MSG_WAITALL
                    )
                    inspect(record)
                    upstream.sendall(record)
                    header = upstream.recv(5, socket.MSG_WAITALL)
                    record = header + upstream.recv(
                        int.from_bytes(header[3:], "big"), socket.MSG_WAITALL
                    )
                    inspect(record, True)
                    self.request.sendall(record)
                peers = {self.request: upstream, upstream: self.request}
                while True:
                    for src in select.select(list(peers), [], [])[0]:
                        data = src.recv(65536)
                        if not data:
                            return
                        peers[src].sendall(data)

    proxy = stack.enter_context(
        socketserver.ThreadingTCPServer(("127.0.0.1", 0), Proxy)
    )
    threading.Thread(target=proxy.serve_forever, daemon=True).start()
    stack.callback(proxy.shutdown)
    return proxy.server_address[1], seen.clear

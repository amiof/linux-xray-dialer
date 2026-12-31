"""Shared, temporary loopback TLS and Xray fixtures."""
import subprocess as sp
import uuid

local = "127.0.0.1"


def certificate(root):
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
        cwd=root, timeout=10, check=True,
        stderr=sp.DEVNULL,
    )


def server_config(root, port, target, xhttp):
    uid = str(uuid.uuid4())
    ws = dict(
        network="ws", security="tls", wsSettings=dict(host="localhost", path="/test")
    )
    if xhttp:
        ws = dict(network="xhttp", security="tls",
                  xhttpSettings=dict(host="localhost", path="/test", mode="packet-up"))
    server = dict(
        ws,
        tlsSettings=dict(
            certificates=[
                dict(
                    certificateFile=str(root / "cert"),
                    keyFile=str(root / "key"),
                )
            ]
        ),
    )
    return uid, dict(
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
                            action="allow", ip=[local], port=target
                        ),
                        dict(action="block"),
                    ]
                ),
            )
        ],
    )


def client_profile(uid, port, socks, xray, xhttp):
    return dict(
        xhttp=xhttp, performance=False, backend="openssl", address=local,
        host="localhost", port=port, path="/test", id=uid, encryption="none",
        early=2048, xray=xray, socks=socks,
    )

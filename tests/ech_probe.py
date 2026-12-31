"""Standalone ECH handshake check using OpenSSL and Cloudflare HTTPS DNS."""
import argparse
import base64
import json
import re
import subprocess


def handshake(host, config, port=443, proxy=None, ca=None):
    args = ["openssl", "s_client", "-connect", f"{host}:{port}", "-servername", host,
            "-verify_hostname", host, "-verify_return_error", "-ech_config_list", config]
    if proxy:
        args += ["-proxy", f"127.0.0.1:{proxy}"]
    if ca:
        args += ["-CAfile", str(ca)]
    run = subprocess.run(args, input=b"", capture_output=True, timeout=12)
    log = run.stdout + run.stderr
    if run.returncode == 0 and b"ECH: success:" in log and b"Verify return code: 0 (ok)" in log:
        return "ECH_VERIFIED"
    return "HANDSHAKE_FAILED" if run.returncode else "ECH_UNCONFIRMED"


def probe(host, proxy):
    args = ["curl", "-q", "-fsS", "--max-time", "10", "--max-filesize", "65536",
            "-H", "accept: application/dns-json"]
    if proxy:
        args += ["--noproxy", "", "--proxy", f"http://127.0.0.1:{proxy}"]
    else:
        args += ["--noproxy", "*"]
    url = f"https://cloudflare-dns.com/dns-query?name={host}&type=65"
    reply = json.loads(subprocess.check_output(args + [url], stderr=subprocess.DEVNULL, timeout=12))
    if reply.get("Status") != 0 or reply.get("TC"):
        return "DNS_INCONCLUSIVE"
    for answer in reply.get("Answer", []):
        if answer.get("type") == 65:
            match = re.search(r'(?:^|\s)ech="?([A-Za-z0-9+/]+=*)', answer["data"])
            if match:
                config = match[1]
                base64.b64decode(config, validate=True)
                return handshake(host, config, proxy=proxy)
    return "NO_ECH_IN_ANSWER"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("host", nargs="+")
    parser.add_argument("--http-port", type=int, help="local HTTP CONNECT proxy for both steps")
    args = parser.parse_args()
    for name in args.host:
        if not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9.-]{0,252}", name):
            parser.error("expected a hostname")
        try:
            status = probe(name, args.http_port)
        except (OSError, subprocess.SubprocessError, ValueError, KeyError) as exc:
            status = "INCONCLUSIVE_" + type(exc).__name__
        print(json.dumps({"host": name, "status": status}))

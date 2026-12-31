"""Run from the repository root with a trusted local XRAY and built DIALER."""
import os
from pathlib import Path
import subprocess
import sys


def main():
    env = os.environ.copy()
    for key in ("ANI_RESET", "ANI_OOB", "ANI_XHTTP", "UNTRUSTED", "BULK", "INSPECT_HELLO"):
        env.pop(key, None)
    env["ANI_RECOVERY"] = "1"
    for backend in ("openssl", "rustls"):
        for size, flags in [(16, {}), (8, {"ANI_XHTTP": "1"}), (32, {"UNTRUSTED": "1"})]:
            print(backend, size, flags, flush=True)
            subprocess.run(
                [sys.executable, str(Path(__file__).with_name("loopback.py"))],
                env=dict(env, BACKEND=backend, ANI_METHOD=f"multi-record:{size}", **flags),
                check=True, timeout=120,
            )


if __name__ == "__main__":
    main()

"""Run from repo root after cargo build --release --locked. No external servers."""
import os
import statistics
import subprocess
import sys
from pathlib import Path

binary = Path("target/release/native-dialer").resolve(strict=True)
base = {k:v for k,v in os.environ.items() if not k.startswith("ANI_") and k not in
        ("INSPECT_HELLO","HOLD_SECONDS","HOLD_CONNECTIONS","UNTRUSTED","EARLY","PERFORMANCE")}
for case, clients, mib in [("off",4,1),("healthy",4,1),("concurrent",16,1),("large",4,4),("reset",1,1)]:
    rows = []
    for _ in range(int(os.getenv("ANI_RUNS","3"))):
        env = dict(base, DIALER=str(binary), BACKEND="openssl", BULK="1",
                   CLIENTS=str(clients), MIB=str(mib), ANI_BENCH="1")
        if case != "off":
            env["ANI_RECOVERY"]="1"
        if case=="reset":
            env["ANI_RESET"]="1"
        out=subprocess.check_output([sys.executable,"tests/loopback.py"],env=env,text=True,timeout=90)
        if case=="reset":
            rows.append([float(x) for x in out.split("reset_ms ")[1].splitlines()[0].split()])
        else:
            rows.append([float(out.split(label)[1].split()[0]) for label in
                         ("median ms ","MiB/s ","cpu s ","peak KiB ")])
    print(case, [round(statistics.median(col),3) for col in zip(*rows)],flush=True)

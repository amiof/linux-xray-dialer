"""Phase 3 tests use loopback or mocks only."""
import contextlib
import errno
import json
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import diagnostics as lab
from lab_http import BODY, UPLOAD, Endpoint, Failure, attribution, classify, digest, negotiate


class OracleTests(unittest.TestCase):
    def test_unknown_is_not_interference(self):
        self.assertEqual(classify(OSError(), "tcp"), "UNKNOWN")
        self.assertEqual(classify(TimeoutError(), "body"), "BODY_TIMEOUT")
        self.assertEqual(classify(OSError(errno.ENETUNREACH, ""), "tcp"), "UNREACHABLE")
        for symptom in ("UNREACHABLE", "RESET", "TCP_TIMEOUT", "REFUSED"):
            self.assertEqual(attribution(symptom), "UNKNOWN")
        self.assertEqual(attribution("RESET", "matched_local_drop_log"), "LOCAL_FIREWALL")
        self.assertEqual(attribution("UNREACHABLE", "no_matching_route"), "ROUTING")
        self.assertEqual(attribution("RESET", "repeated_path_differential_with_controls"),
                         "SUSPECTED_INTERFERENCE")

    def test_proxy_mismatch(self):
        a, b = socket.socketpair()
        with a, b:
            b.sendall(b"\x05\xff")
            with self.assertRaisesRegex(Failure, "PROXY_CONFIG"):
                negotiate(a, 443)

    def test_inconclusive_is_not_counted_as_failure_or_success(self):
        report = lab.summarize([dict(verified=False, setup_ok=True, result="INCONCLUSIVE")])
        self.assertEqual(report["inconclusive"], 1)
        self.assertEqual(report["failure_rate"], 0)
        self.assertEqual(report["success_rate"], 0)

    def test_unverified_core_never_launched(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.ExitStack() as stack:
            path = Path(tmp) / "fake"
            path.write_bytes(b"fixture")
            with patch.object(lab, "XRAY", path), patch.object(lab, "launch") as launch:
                with self.assertRaisesRegex(Failure, "UNVERIFIED_XRAY"):
                    lab.backend(stack, Path(tmp), "native", 1, {})
                launch.assert_not_called()


class IntegrationTests(unittest.TestCase):
    def test_cli_fault_matrix(self):
        result = subprocess.run([sys.executable, "tests/diagnostics.py"],
                                capture_output=True, timeout=20, check=True)
        data = json.loads(result.stdout)
        self.assertEqual(data["environment"], "laboratory")
        run = data["runs"][0]
        rows = {r["case"]: r for r in run["observations"]}
        self.assertEqual(rows.keys(), lab.CASES.keys())
        self.assertTrue(all(r["matched"] for r in rows.values()))
        self.assertEqual(rows["https"]["sha256"], digest(BODY))
        self.assertEqual(rows["upload"]["receipt"]["received"], len(UPLOAD))
        self.assertTrue(rows["upload"]["receipt"]["digest_matches"])
        self.assertEqual(rows["upload_short"]["receipt"]["received"], 4096)
        self.assertEqual(rows["stall"]["received_bytes"], 65536)
        self.assertEqual(rows["truncate"]["result"], "PARTIAL")
        self.assertFalse(rows["corrupt"]["verified"])
        self.assertFalse(rows["certificate"]["setup_ok"])
        self.assertEqual(run["controls"]["success_rate"], 1)

    def test_remote_contract_using_local_fixture_only(self):
        # Substitute the port and trust store. Never resolve an external hostname.
        with tempfile.TemporaryDirectory() as tmp, contextlib.ExitStack() as stack:
            root = Path(tmp)
            lab.certificate(root)
            port = lab.endpoint(stack, root, lab.local, Endpoint)
            ctx = lab.ssl.create_default_context(cafile=str(root / "cert"))
            lookup = socket.getaddrinfo

            def local_lookup(host, _, **kwargs):
                self.assertEqual(host, "localhost")
                return lookup(lab.local, port, **kwargs)

            with patch.object(socket, "getaddrinfo", local_lookup), patch.object(
                lab.ssl, "create_default_context", return_value=ctx
            ):
                report = lab.authorized_run("localhost", "unit", 1)
            self.assertEqual(report["summary"]["verified"], 2)
            self.assertEqual(report["environment"], "real-network")
            self.assertNotIn("runs", report)

    def test_lifecycle_reaps_children(self):
        with patch.object(lab, "launch", wraps=lab.launch) as launch:
            report = lab.run("lifecycle", 1)
            self.assertEqual(launch.call_count, 3)
        self.assertEqual(report["validation"], "PASS")
        for row in report["observations"]:
            if row["case"] == "BACKEND_EXIT":
                self.assertEqual(row["failure_stage"], "running")
                self.assertEqual(row["metrics"]["exit_code"], 17)
            self.assertIsNotNone(row["metrics"]["exit_code"])
            self.assertNotIn("forced_kill", row["metrics"])

    def test_cleanup_closes_pipes_after_exit(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.ExitStack() as stack:
            child = lab.launch(stack, {}, [sys.executable, "-I", "-c", "pass"],
                               Path(tmp), pipe=True)
            child.wait(timeout=3)
        self.assertTrue(child.stdin.closed)
        self.assertTrue(child.stdout.closed)

    def test_direct_counters_do_not_prove_delivery(self):
        report = lab.run("direct", 1)
        self.assertEqual(report["validation"], "PASS")
        self.assertEqual(report["ani_ok_total"], len(lab.TRANSFER))
        self.assertEqual(report["ani_comparison"]["recorded_without_transfer"], 10)
        self.assertEqual(report["dialer"]["exit_code"], 0)


if __name__ == "__main__":
    unittest.main()

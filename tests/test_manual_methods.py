"""Manual method checks against local fixtures only."""
import contextlib
import os
from pathlib import Path
import select
import subprocess
import tempfile
import unittest
from unittest.mock import patch
import diagnostics as lab
from lab_http import Endpoint


class Methods(unittest.TestCase):
    def test_field_contract_via_local_direct(self):
        from itertools import product
        for method, prefix in product(("default", "split", "sni-record", "sni-write", "multi"), (False, True)):
            with tempfile.TemporaryDirectory() as tmp, contextlib.ExitStack() as stack:
                root = Path(tmp)
                lab.certificate(root)
                port = lab.endpoint(stack, root, lab.local, Endpoint)
                socks = lab.free_port()
                folder = root / "native-dialer"
                folder.mkdir(mode=0o700)
                lab.save(folder / "ani.json", dict(version=1, direct=dict(
                    system_dns=False, split_prefix=prefix, split_hello=method in ("split", "multi"), multi_record=method == "multi",
                    record_size=8 if method == "multi" else None,
                    socks5=f"127.0.0.1:{socks}", hosts={"localhost": [lab.local]})))
                with patch.dict(os.environ, ANI_METHOD=method):
                    if method in ("default", "split", "multi"):
                        del os.environ["ANI_METHOD"]
                    child = lab.launch(stack, {}, [lab.DIALER, "direct", "--desktop"], root, True)
                self.assertTrue(select.select([child.stdout], [], [], 5)[0])
                self.assertEqual(child.stdout.readline(), b"ready\n")
                ctx = lab.ssl.create_default_context(cafile=str(root / "cert"))
                for case in ("https", "upload"):
                    row = lab.probe(case, "localhost", port, socks, ctx, authorized=True)
                    self.assertTrue(row["verified"], row)
            self.assertEqual(child.returncode, 0)

    def test_unsupported_fails_before_start(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            folder = root / "native-dialer"
            folder.mkdir(mode=0o700)
            lab.save(folder / "ani.json", dict(version=1, direct=dict(
                system_dns=False, socks5="127.0.0.1:10808", split_hello=True, hosts={"localhost": [lab.local]})))
            for value in ("sni-record", "unknown"):
                result = subprocess.run([lab.DIALER, "direct", "--desktop"], timeout=5,
                                        env=dict(os.environ, XDG_CONFIG_HOME=tmp, ANI_METHOD=value),
                                        capture_output=True)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(b"ANI_METHOD", result.stderr)
                self.assertFalse(result.stdout)


if __name__ == "__main__":
    unittest.main()

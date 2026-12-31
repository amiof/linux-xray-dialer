"""Linux handoff tests. Only the local build and pinned Xray run."""
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import unittest
import uuid

from diagnostics import DIALER, XRAY, XRAY_SHA, digest, free_port, save
from lab_support import client_profile


def receive(peer, size):
    result = peer.recv(size, socket.MSG_WAITALL)
    if len(result) != size:
        raise EOFError("agent closed the startup channel")
    return result


class Launch(unittest.TestCase):
    def setUp(self):
        self.assertEqual(digest(XRAY.read_bytes()), XRAY_SHA)
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.env = dict(os.environ, XDG_CONFIG_HOME=tmp.name)
        self.env.pop("XRAY", None)
        self.folder = Path(tmp.name) / "native-dialer"
        self.folder.mkdir(mode=0o700)
        self.control = self.folder / "control"
        profile = client_profile(str(uuid.uuid4()), free_port(), free_port(), str(XRAY), False)
        save(self.folder / "profile.json", profile)

    def spawn(self):
        parent, child = socket.socketpair()
        self.addCleanup(parent.close)
        parent.settimeout(10)
        with child:
            proc = subprocess.Popen([DIALER, "serve", "--handoff"], stdin=child,
                                    env=self.env, stderr=subprocess.DEVNULL)
        def cleanup():
            parent.close()
            if proc.poll() is None:
                proc.terminate()
                proc.wait(10)
        self.addCleanup(cleanup)
        token = os.urandom(32) + proc.pid.to_bytes(4, "big")
        return proc, parent, token

    def ready(self):
        proc, peer, challenge = self.spawn()
        peer.sendall(challenge)
        self.assertEqual(receive(peer, 36), challenge)
        size = int.from_bytes(receive(peer, 2), "big")
        self.assertIn(b"Control ready", receive(peer, size))
        self.assertTrue(self.control.is_socket())
        return proc, peer

    def test_cancel_before_challenge_and_reject_wrong_child(self):
        for wrong in (False, True):
            proc, peer, token = self.spawn()
            if wrong:
                peer.sendall(token[:32] + bytes(4))
            peer.close()
            self.assertNotEqual(proc.wait(10), 0)
            self.assertFalse(self.control.exists())

    def test_disconnect_after_bind_or_ack(self):
        for commit in (False, True):
            proc, peer = self.ready()
            if commit:
                peer.sendall(b"C")
                self.assertEqual(receive(peer, 1), b"A")
            peer.close()
            self.assertNotEqual(proc.wait(10), 0)
            self.assertFalse(self.control.exists())
            self.assertEqual(list(self.folder.glob("*.json")), [self.folder / "profile.json"])
            self.assertIn("Released", (self.folder / "lock").read_text())

    def test_owned_stale_socket_recovery(self):
        with socket.socket(socket.AF_UNIX) as stale:
            stale.bind(str(self.control))
            stat = self.control.stat()
        (self.folder / "lock").write_text(
            f"{uuid.uuid4()} Running {stat.st_dev}-{stat.st_ino}")
        proc, peer = self.ready()
        peer.sendall(b"C")
        self.assertEqual(receive(peer, 1), b"A")
        peer.sendall(b"R")
        peer.close()
        result = subprocess.run([DIALER, "stop"], env=self.env, capture_output=True,
                                check=True, timeout=10)
        self.assertEqual(result.stdout, b"Stopped\n")
        self.assertEqual(proc.wait(10), 0)
        self.assertFalse(self.control.exists())

    def test_unrelated_socket_survives(self):
        with socket.socket(socket.AF_UNIX) as other:
            other.bind(str(self.control))
            before = self.control.stat()
            proc, peer, challenge = self.spawn()
            peer.sendall(challenge)
            self.assertNotEqual(proc.wait(10), 0)
            self.assertTrue(os.path.samestat(before, self.control.stat()))


if __name__ == "__main__":
    unittest.main()

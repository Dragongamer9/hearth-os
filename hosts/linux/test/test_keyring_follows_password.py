"""A new sign-in password is given to the saved passwords too (hearth-admin's keyring_follow), over GNOME Keyring's own
control socket; and a refusal is said, never hidden."""
import importlib.machinery
import importlib.util
import json
import os
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
ADMIN = os.path.join(HERE, '..', '..', '..', 'os', 'system_files', 'usr', 'libexec', 'nimbus', 'hearth-admin')


def load():
    loader = importlib.machinery.SourceFileLoader('hearth_admin_keyring', ADMIN)
    m = importlib.util.module_from_spec(importlib.util.spec_from_loader(loader.name, loader))
    loader.exec_module(m)
    return m


class Follow(unittest.TestCase):
    def ask(self, result):
        """What the keyring was told, and how the question ended."""
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, 'control')
            srv = socket.socket(socket.AF_UNIX)
            srv.bind(path)
            srv.listen(1)
            seen = []

            def answer():
                c, _ = srv.accept()
                f = c.makefile('rb')
                self.assertEqual(f.read(1), b'\0')
                n = struct.unpack('>I', f.read(4))[0]
                seen.append(f.read(n - 4))
                c.sendall(struct.pack('>II', 8, result))
                f.close()
                c.close()
            t = threading.Thread(target=answer)
            t.start()
            r = subprocess.run([sys.executable, '-I', '-c', load().KEYRING_CHANGE],
                               input=json.dumps([path, 'old one', 'nëw']).encode(), capture_output=True, timeout=20)
            t.join(20)
            srv.close()
            return seen[0], r

    def test_the_old_and_the_new_password_are_told(self):
        body, r = self.ask(0)
        new = 'nëw'.encode()
        self.assertEqual(body, struct.pack('>II', 2, 7) + b'old one' + struct.pack('>I', len(new)) + new)
        self.assertEqual((r.returncode, r.stdout, r.stderr), (0, b'', b''))

    def test_a_refusal_is_told(self):
        self.assertNotEqual(self.ask(1)[1].returncode, 0)


if __name__ == '__main__':
    unittest.main()

"""hearth-input as a service with real (made) controllers, as root where /dev/uinput works: its own end-to-end test (tools/e2e-hearth-input.py)
against the Python one and the Rust one, then the Rust one killed in the middle of a game."""
import json
import os
import shutil
import signal
import socket
import subprocess
import tempfile
import time
import unittest

import evdev
from evdev import ecodes as e

from devices_pad import FakePad, until
from pair import BIN, ROOT, SHELL

NOTES = '/run/hearth-helpers-rust'
KEYBOARD = 'Hearth Input keyboard'


def find(name):
    for p in evdev.list_devices():
        try:
            d = evdev.InputDevice(p)
        except OSError:
            continue
        if d.name == name:
            return d
        d.close()


class EndToEnd(unittest.TestCase):
    def test_its_own_test_both_ways(self):
        for way in ('python', 'rust'):
            shutil.rmtree(NOTES, ignore_errors=True)
            r = subprocess.run(['/usr/bin/python3', os.path.join(ROOT, 'tools', 'e2e-hearth-input.py')], env=dict(os.environ, HEARTH_HELPERS=way, HEARTH_HELPERS_BIN=BIN), capture_output=True, text=True, timeout=400)
            lines = r.stdout.splitlines()
            print('::notice title=hearth-input end to end::%s: %s' % (way, next((l for l in lines if ' checks, ' in l), 'no answer')))
            self.assertEqual(r.returncode, 0, '\n'.join([l for l in lines if l.startswith('FAIL') or 'log' in l] + lines[-40:]) + r.stderr[-1500:])
            if way == 'rust':
                self.assertTrue(os.path.exists(os.path.join(NOTES, 'checked')), 'the Rust one ran')
                self.assertFalse(os.path.exists(os.path.join(NOTES, 'hearth-input.failed')))


class KilledInAGame(unittest.TestCase):
    LAYOUT = {'version': 2, 'name': 'T', 'buttons': {'a': 'key:SPACE', 'b': 'key:B'}, 'sticks': {'ls': {'mode': 'keys', 'up': 'key:W', 'down': 'key:S', 'left': 'key:A', 'right': 'key:D'}}}

    def say(self, path):
        def connected():
            s = socket.socket(socket.AF_UNIX)
            try:
                s.connect(path)
                return s
            except OSError:
                s.close()
        s = until(connected, 3)
        s.sendall((json.dumps({'cmd': 'state', 'game': 'g', 'front': True, 'overlay': False, 'layout': self.LAYOUT}) + '\n').encode())
        return s

    def test_everything_is_let_go_and_the_python_one_goes_on(self):
        run = tempfile.mkdtemp(prefix='hh-')
        shutil.rmtree(NOTES, ignore_errors=True)
        base = '/run/user/0' if os.path.isdir('/run/user/0') else run
        sock = os.path.join(base, 'hearth', 'input.sock')
        pad = FakePad('ROG Ally (Handheld Daemon)')
        p = subprocess.Popen(['python3', os.path.join(SHELL, 'hearth-input'), 'serve'], env=dict(os.environ, XDG_RUNTIME_DIR=run, HEARTH_HELPERS_BIN=BIN), stderr=subprocess.PIPE, text=True)
        game = evdev.InputDevice(pad.ui.device.path)
        try:
            time.sleep(0.5)
            s = self.say(sock)
            kb = until(lambda: find(KEYBOARD), 3)
            time.sleep(0.3)
            pad.set('a', True)
            pad.stick('left', 0, -1)
            held = lambda: {k for k in kb.active_keys()}
            until(lambda: held() == {e.KEY_SPACE, e.KEY_W}, 2, held)
            self.assertRaises(OSError, game.grab)
            with open('/proc/%d/task/%d/children' % (p.pid, p.pid)) as f:
                worker = int(f.read().split()[0])
            t = time.monotonic()
            os.kill(worker, signal.SIGKILL)
            last = {}

            def drained():
                try:
                    for ev in kb.read():
                        if ev.type == e.EV_KEY:
                            last[ev.code] = ev.value
                except BlockingIOError:
                    return False
                except OSError:
                    return True
            until(drained, 1)
            self.assertEqual({k for k, v in last.items() if v}, set(), 'each key was let go')
            s.close()
            s = self.say(sock)                                 # Hearth says it again about once a second
            back = time.monotonic() - t
            self.assertLess(back, 1.0)
            kb = until(lambda: find(KEYBOARD), 3)
            self.assertIn('python', os.readlink('/proc/%d/exe' % p.pid))
            pad.set('a', False)                                # held since before: nothing until it's let go
            time.sleep(0.4)
            pad.set('b', True)
            until(lambda: e.KEY_B in kb.active_keys(), 2)
            pad.set('b', False)
            until(lambda: e.KEY_B not in kb.active_keys(), 2)
            print('::notice title=hearth-input::killed with two keys held: let go, and the Python one answered %d ms later' % (back * 1000))
            p.terminate()
            self.assertEqual(p.wait(3), 0)
            game.grab()                                        # given back
            self.assertFalse(os.path.exists(sock))
        finally:
            p.poll() is None and p.kill()
            p.wait()
            p.stderr.close()
            game.close()
            pad.close()
            shutil.rmtree(run, ignore_errors=True)

    def test_stopped_and_the_session_gone(self):
        """Asked to stop with keys held; and ended with the session that started it."""
        run = tempfile.mkdtemp(prefix='hh-')
        shutil.rmtree(NOTES, ignore_errors=True)
        env = dict(os.environ, XDG_RUNTIME_DIR=run, HEARTH_HELPERS_BIN=BIN)
        try:
            r = subprocess.run(['python3', '-c', 'import subprocess,sys,time,os\np=subprocess.Popen(["python3",sys.argv[1],"serve"],stderr=subprocess.DEVNULL)\ntime.sleep(1.2)\nprint(p.pid)\n'
                                'print(open("/proc/%d/task/%d/children"%(p.pid,p.pid)).read())\nsys.stdout.flush()\nos.kill(os.getpid(),9)', os.path.join(SHELL, 'hearth-input')], env=env, capture_output=True, text=True, timeout=20)
            pids = [int(x) for x in r.stdout.split()]
            self.assertEqual(len(pids), 2)
            until(lambda: not any(os.path.exists('/proc/%d/exe' % x) and os.path.exists('/proc/%d/fd/0' % x) for x in pids), 2)
        finally:
            shutil.rmtree(run, ignore_errors=True)


if __name__ == '__main__':
    unittest.main()

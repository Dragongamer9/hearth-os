"""hearth-on-controller: a controller that's turned on does what was chosen, one that was there already does nothing, and a game or a movie isn't interrupted."""
import sys
sys.dont_write_bytecode = True
import importlib.machinery
import importlib.util
import os
import pathlib
import subprocess
import tempfile
import time
import unittest

WHERE = pathlib.Path(__file__).resolve().parents[1] / 'desktop/shell/hearth-on-controller'
PAD, KEYS = '7cdb000000000000 0 0 0 0', '1000000000007 ff9f207ac14057ff febeffdfffefffff fffffffffffffffe'


def load():
    l = importlib.machinery.SourceFileLoader('on_controller_t', str(WHERE))
    m = importlib.util.module_from_spec(importlib.util.spec_from_loader(l.name, l))
    l.exec_module(m)
    return m


class OnController(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.d = pathlib.Path(t.name)
        self.m = load()
        self.m.SYS, self.m.CONF = str(self.d / 'sys'), str(self.d / 'session.conf')
        self.did = []
        self.m.go, self.m.ask, self.m.busy = lambda: self.did.append('game'), lambda: self.did.append('ask'), lambda: False

    def device(self, event, name='Xbox Wireless Controller', key=PAD, ev='20000b'):
        d = self.d / 'sys' / event / 'device/capabilities'
        d.mkdir(parents=True)
        (d.parent / 'name').write_text(name + '\n')
        (d / 'key').write_text(key + '\n')
        (d / 'ev').write_text(ev + '\n')

    def chose(self, what):
        (self.d / 'session.conf').write_text('NIMBUS_START_MODE=desktop\nHEARTH_ON_CONTROLLER="%s"\n' % what)

    def test_only_what_was_chosen(self):
        self.device('event5')
        self.m.came('event5', -99, 0)
        self.assertEqual(self.did, [], 'no choice was made: nothing')
        for what, did in (('nothing', []), ('ask', ['ask']), ('game', ['game']), ('rubbish', [])):
            self.did.clear()
            self.chose(what)
            self.m.came('event5', -99, 0)
            self.assertEqual(self.did, did, what)

    def test_only_a_controller_counts_and_only_once(self):
        self.chose('ask')
        self.device('event5')
        self.device('event6', 'Keyboard', KEYS, '120013')
        self.device('event7', 'Hearth virtual pad')
        for e in ('event6', 'event7', 'event99'):
            self.m.came(e, -99, 0)
        self.assertEqual(self.did, [])
        self.m.came('event5', 90, 100)
        self.assertEqual(self.did, [], 'the same controller is several devices')

    def test_a_game_or_a_movie_isnt_interrupted(self):
        self.chose('game')
        self.device('event5')
        self.m.busy = lambda: True
        self.m.came('event5', -99, 0)
        self.assertEqual(self.did, [])

    def test_for_real_one_that_was_there_says_nothing_and_a_new_one_asks(self):
        import json, socket, threading
        self.chose('ask')
        dev, rt, bin = self.d / 'dev', self.d / 'rt', self.d / 'bin'
        for p in (dev, rt, bin):
            p.mkdir()
        (dev / 'event4').touch()
        for e in ('event4', 'event5'):
            self.device(e)
        (bin / 'notify-send').write_text('#!/bin/sh\necho "$@" > %s/asked\necho go\n' % self.d)
        (bin / 'nimbus-mode').write_text('#!/bin/sh\necho "$@" > %s/went\n' % self.d)
        for p in bin.iterdir():
            p.chmod(0o755)
        s = socket.socket(socket.AF_UNIX)
        s.bind(str(rt / 'brackhorn-w.settings'))
        s.listen()
        def answer():
            c, _ = s.accept()
            c.recv(99)
            c.sendall(json.dumps({'busy': False}).encode() + b'\n')
            c.close()
        threading.Thread(target=answer, daemon=True).start()
        (self.d / 'nimbus').mkdir()
        os.rename(self.d / 'session.conf', self.d / 'nimbus/session.conf')
        p = subprocess.Popen([sys.executable, str(WHERE)], stdout=subprocess.DEVNULL,
                             env=dict(os.environ, HEARTH_PAD_DEV=str(dev), HEARTH_PAD_SYS=str(self.d / 'sys'), XDG_CONFIG_HOME=str(self.d), XDG_RUNTIME_DIR=str(rt), WAYLAND_DISPLAY='w', PATH='%s:%s' % (bin, os.environ['PATH'])))
        try:
            time.sleep(1)
            self.assertFalse((self.d / 'asked').exists())
            (dev / 'event5').touch()
            for _ in range(80):
                if (self.d / 'went').exists():
                    break
                time.sleep(0.1)
            self.assertIn('Go to Game Mode', (self.d / 'asked').read_text())
            time.sleep(0.1)
            self.assertEqual((self.d / 'went').read_text(), 'game\n')
        finally:
            p.kill()
            p.wait()
            s.close()


if __name__ == '__main__':
    unittest.main()

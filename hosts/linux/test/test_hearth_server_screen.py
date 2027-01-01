"""What the server screen shows: the boxes, the lines, what happened lately, and a controller's buttons."""
import importlib.machinery
import importlib.util
import json
import os
import struct
import subprocess
import sys
import tempfile
import threading
import time
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOOL = os.path.join(HERE, '..', 'desktop', 'shell', 'hearth-server-screen')
DASH = os.path.join(HERE, 'fixtures', 'server-dash.json')


def load():
    l = importlib.machinery.SourceFileLoader('server_screen', TOOL)
    m = importlib.util.module_from_spec(importlib.util.spec_from_loader('server_screen', l))
    l.exec_module(m)
    return m


class ServerScreen(unittest.TestCase):
    def setUp(self):
        self.m = load()
        with open(DASH) as f:
            self.d = json.load(f)

    def boxes(self):
        return {b['name']: b for b in self.m.boxes(self.d)}

    def test_the_boxes_say_what_is_on(self):
        b = self.boxes()
        self.assertEqual(b['Movies and shows']['big'], '1 watching')
        self.assertEqual(b['Movies and shows']['sub'], 'ROG Ally')
        self.assertIn('folder', b['Files']['big'])
        self.assertLessEqual(len(b), 8)

    def test_what_stopped_comes_first_and_says_so(self):
        next(t for t in self.d['tiles'] if t['id'] == 'voices')['state'] = 'stopped'
        first = self.m.boxes(self.d)[0]
        self.assertEqual((first['name'], first['big'], first['ok']), ('Voice Studio', 'Stopped', False))

    def test_what_is_off_has_no_box(self):
        next(t for t in self.d['tiles'] if t['id'] == 'media')['state'] = 'off'
        self.assertNotIn('Movies and shows', self.boxes())

    def test_a_server_app_runs_in_either_word(self):
        """hearth-server-apps says systemd's word (active), and the box said Starting for good."""
        for word, says, ok in (('active', 'Running', True), ('running', 'Running', True), ('activating', 'Starting', True), ('failed', 'Stopped', False)):
            self.d['apps'] = {'apps': [{'id': 'minecraft', 'name': 'Minecraft', 'kind': 'game', 'state': word, 'reach': 'home'}]}
            b = self.boxes()['Minecraft']
            self.assertEqual((b['big'], b['ok'], b['icon']), (says, ok, 'game'))

    def test_the_lines_are_in_fahrenheit(self):
        l = {x['name']: x for x in self.m.lines(self.d, 61)}
        self.assertEqual(l['Main drive'], {'name': 'Main drive', 'at': 0.61, 'says': '61% full'})
        self.assertRegex(l['Processor']['says'], r'^\d+%, \d+ °F$')
        self.assertRegex(l['Memory']['says'], r'^\d+ of \d+ GB$')

    def test_lately_is_what_changed(self):
        now = self.m.seen(self.d)
        self.assertEqual(self.m.lately(None, now, [], 5), [], 'what was there already is not news')
        gone = {k: v for k, v in now.items() if 'Media' not in k}
        self.assertEqual(self.m.lately(now, gone, [], 9), [{'at': 9, 'text': 'ROG Ally stopped watching'}])
        self.assertEqual(self.m.lately(gone, now, [], 9), [{'at': 9, 'text': 'ROG Ally started a movie'}])

    def test_the_sentence(self):
        on = {'on': True, 'since': time.time() - 3 * 86400 - 60}
        self.assertEqual(self.m.page({**self.d, 'status': {}}, on, [])['sub'], 'On for 3 days. Nothing needs you.')
        bad = self.m.page({**self.d, 'status': {'problems': ['Backups']}}, on, [])
        self.assertEqual((bad['sub'], bad['ok']), ('On for 3 days. Needs a look: Backups.', False))
        self.assertEqual(self.m.page(self.d, {'on': False}, [])['sub'].strip(), 'Nothing is turned on.')
        self.assertEqual(self.m.page(self.d, {'on': False, 'held': True}, [])['sub'].strip(), 'Everything is paused.')
        self.assertEqual(self.m.page({}, {}, [])['sub'], 'The home server didn\'t answer')

    def test_nothing_answers_and_it_still_says_something(self):
        with tempfile.TemporaryDirectory() as d:
            bare = os.path.join(d, 'hearth-server-screen')
            with open(TOOL) as f, open(bare, 'w') as g:
                g.write(f.read())
            out = subprocess.run([sys.executable, bare, 'once'], capture_output=True, text=True, timeout=60, env={**os.environ, 'XDG_RUNTIME_DIR': d})
            v = json.loads(out.stdout)
            self.assertEqual((v['on'], v['boxes']), (False, []))

    def test_a_controllers_buttons(self):
        with tempfile.TemporaryDirectory() as d:
            dev, sys_ = os.path.join(d, 'dev'), os.path.join(d, 'sys')
            for n, keys in (('event1', '7fdb000000000000 0 0 0 0'), ('event2', 'fffffffffffffffe')):
                os.makedirs(os.path.join(sys_, n, 'device/capabilities'))
                with open(os.path.join(sys_, n, 'device/capabilities/key'), 'w') as f:
                    f.write(keys + '\n')
            os.makedirs(dev)
            os.mkfifo(os.path.join(dev, 'event1'))
            os.mkfifo(os.path.join(dev, 'event2'))
            self.m.DEV, self.m.SYS = dev, sys_
            said, went = [], threading.Event()
            threading.Thread(target=self.m.pads, args=(lambda v: (said.append(v), went.set() if len(said) == 3 else None),), daemon=True).start()
            fd = None
            for _ in range(50):
                try:
                    fd = os.open(os.path.join(dev, 'event1'), os.O_WRONLY | os.O_NONBLOCK)
                    break
                except OSError:
                    time.sleep(0.1)
            self.assertIsNotNone(fd, 'the controller is listened to')
            with self.assertRaises(OSError, msg='a keyboard is not'):
                os.open(os.path.join(dev, 'event2'), os.O_WRONLY | os.O_NONBLOCK)
            e = lambda kind, code, value: struct.pack('qqHHi', 0, 0, kind, code, value)
            os.write(fd, e(1, 0x130, 1) + e(1, 0x130, 0) + e(3, 0x10, -1) + e(3, 0x10, 0) + e(1, 0x131, 1))
            self.assertTrue(went.wait(10))
            self.assertEqual(said, [{'pad': 'ok'}, {'pad': 'left'}, {'pad': 'back'}])


if __name__ == '__main__':
    unittest.main()

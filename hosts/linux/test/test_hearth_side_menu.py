"""Brackhorn's page in Game Mode's side menu: what it shows and what each thing does, with stand-ins for the programs it asks."""
import importlib.machinery
import importlib.util
import json
import os
import tempfile
import unittest
from unittest import mock

TOOL = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'desktop', 'shell', 'hearth-side-menu')
MAIN = 'a' * 32


class SideMenu(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.TemporaryDirectory()
        self.addCleanup(self.d.cleanup)
        l = importlib.machinery.SourceFileLoader('side_menu', TOOL)
        self.m = importlib.util.module_from_spec(importlib.util.spec_from_loader('side_menu', l))
        l.exec_module(self.m)
        self.m.CONF = os.path.join(self.d.name, 'session.conf')
        self.m.OVERLAY = os.path.join(self.d.name, 'overlay.conf')
        self.m.POWER = os.path.join(self.d.name, 'power')
        self.ran, self.fails = [], ''
        self.says = {
            'hearth-remote-desktop status': {'installed': True, 'on': True, 'stream': {'on': True, 'who': 'Living room TV'}},
            'hearth-link-settings saves-status': {'on': True},
            'hearth-gamemode-display get': {'limit': 120, 'r': 120, 'has': {'limit': True}},
            'hearth-fans status': {'mode': 'balanced', 'fans': [{'id': 'a'}]},
            'hearth-link-settings status': {'peers': [{'id': 'b' * 32, 'name': 'Old PC', 'relation': 'mine', 'online': False}, {'id': MAIN, 'name': 'Main PC', 'relation': 'mine', 'online': True}, {'id': 'c' * 32, 'name': 'A friend', 'relation': 'friend', 'online': True}]},
            'hearth-link local.games': {'games': [{'id': 'steam:1', 'title': 'Portal 2', 'store': 'steam'}]},
            'hearth-link games': {'games': [{'id': 'gog:9', 'title': 'PORTAL™ 2', 'store': 'gog'}, {'id': 'gog:3', 'title': 'Tunic', 'store': 'gog'}, {'id': 'epic:2', 'title': 'Control', 'store': 'epic'}, {'id': 'share:x', 'title': 'Movies', 'store': 'share'}]},
            'hearth-link get': {'id': 'job1'},
            'hearth-home-panel show': {'on': True, 'running': 4, 'pause': {'on': True}},
        }
        self.out = {'wpctl get-volume': 'Volume: 0.55\n', 'wpctl inspect': '  * node.description = "Built-in"\n    node.nick = "Headphones"\n'}
        mock.patch.object(self.m, 'run', self.run_).start()
        mock.patch.object(self.m.subprocess, 'Popen', lambda c, **k: self.ran.append(c)).start()
        mock.patch.object(self.m, 'fixer_app', lambda: '/x/hearth-game-fixer').start()
        mock.patch.object(self.m.shutil, 'which', lambda n, **k: '/usr/bin/' + n).start()
        self.addCleanup(mock.patch.stopall)

    def run_(self, cmd, seconds=20):
        words = [os.path.basename(c) for c in cmd if not c.startswith(self.m.sys.executable) and c != 'call']
        self.ran.append(cmd)
        if self.fails and self.fails in ' '.join(words):
            return 1, 'error: It said no\n', ''
        if 'hearth_settings_io.py' in words:
            with open(self.m.CONF, 'a') as f:
                f.write('%s=%s\n' % (cmd[-2], cmd[-1]))
        for k, v in {**self.says, **self.out}.items():
            if words[:2] == k.split(' '):
                return 0, v if isinstance(v, str) else json.dumps(v), ''
        return 0, '', ''

    def test_everything_is_there(self):
        v = self.m.show()
        self.assertEqual(v['remote'], {'on': True, 'says': 'Living room TV'})
        self.assertEqual((v['saves'], v['over'], v['limit'], v['fans'], v['fixer'], v['battery']), ({'on': True}, 'off', {'at': 120, 'top': 120}, {'mode': 'balanced'}, True, None))
        self.assertEqual([(d['name'], d['says'], d['more']) for d in v['devices']], [('Main PC', 'On. Has 2 games this one doesn\'t.', 2), ('Old PC', 'Not on right now.', 0)], 'a friend is not one of your devices')
        self.assertEqual(v['server'], {'on': True, 'says': '4 things running. Heavy jobs wait while you play.'})
        self.assertEqual(v['sound'], {'at': 55, 'off': False, 'name': 'Built-in'})

    def test_what_this_pc_does_not_have_is_not_there(self):
        self.says.clear()
        self.out.clear()
        v = self.m.show()
        self.assertEqual({k for k in ('remote', 'saves', 'limit', 'fans', 'devices', 'server', 'sound') if v[k] is not None}, set())
        self.assertTrue(v['on'])

    def test_turned_off_in_settings_it_asks_nobody(self):
        with open(self.m.CONF, 'w') as f:
            f.write('HEARTH_SIDE_MENU=off\n')
        self.assertFalse(self.m.show()['on'])
        self.assertEqual(self.ran, [])

    def test_the_battery_is_the_pcs_and_not_a_controllers(self):
        for n, scope, much in (('pad', 'Device', 20), ('BAT0', '', 64)):
            os.makedirs(os.path.join(self.m.POWER, n))
            for k, v in (('type', 'Battery'), ('scope', scope), ('capacity', str(much))):
                if v:
                    with open(os.path.join(self.m.POWER, n, k), 'w') as f:
                        f.write(v + '\n')
        self.assertEqual(self.m.battery(), 64)

    def test_over_the_game_is_saved_and_shown_at_once(self):
        open(self.m.OVERLAY, 'w').close()
        same = os.stat(self.m.OVERLAY).st_ino
        self.m.do('over', 'small')
        self.assertEqual(self.m.over(), 'small')
        with open(self.m.OVERLAY) as f:
            said = f.read()
        self.assertIn('temp_fahrenheit', said)
        self.assertIn('fps\n', said)
        self.assertEqual(os.stat(self.m.OVERLAY).st_ino, same, 'the same file: it is watched')
        self.m.do('over', 'off')
        with open(self.m.OVERLAY) as f:
            self.assertEqual(f.read(), 'no_display\n')

    def test_what_each_thing_asks_for(self):
        for what, value, words in (('remote', 'off', 'hearth-remote-desktop set on off'), ('saves', 'on', 'hearth-link-settings saves-set on'), ('server', 'off', 'hearth-home-panel all off'), ('desktop', 'now', 'nimbus-mode desktop'),
                                   ('fix', 'now', 'hearth-game-fixer'), ('limit', '60', 'hearth-gamemode-display set {"limit": 60}'), ('fans', 'quiet', 'hearth-admin fans {"mode": "quiet"}'), ('volume', '40', 'wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ 40%')):
            self.ran.clear()
            self.m.do(what, value)
            self.assertIn(words, [' '.join(os.path.basename(c) if c.startswith('/') else c for c in r if c not in (self.m.sys.executable, 'pkexec')) for r in self.ran], what)

    def test_a_game_from_another_device(self):
        self.assertEqual(self.m.games(MAIN), [{'id': 'epic:2', 'title': 'Control'}, {'id': 'gog:3', 'title': 'Tunic'}])
        self.m.do('get', MAIN + '/gog:3')
        self.assertEqual(json.loads(self.ran[-1][-1]), {'peer': MAIN, 'game': 'gog:3', 'title': 'Tunic'})
        with self.assertRaises(self.m.Fail):
            self.m.do('get', MAIN + '/gog:nothing')

    def test_what_goes_wrong_is_said(self):
        self.fails = 'hearth-remote-desktop set'
        with self.assertRaisesRegex(self.m.Fail, 'It said no'):
            self.m.do('remote', 'on')

    def test_nothing_else_can_be_asked(self):
        for what, value in (('remote', 'x'), ('limit', '9999'), ('limit', '-1'), ('volume', '150'), ('fans', 'own'), ('over', '../x'), ('desktop', 'on'), ('rm', 'now'), ('get', 'a')):
            self.ran.clear()
            with self.assertRaises(self.m.Fail):
                self.m.do(what, value)
            self.assertEqual(self.ran, [], what)


if __name__ == '__main__':
    unittest.main()

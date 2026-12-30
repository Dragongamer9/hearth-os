"""hearth-home-panel: Settings › Home server on one page. Everything off at once is remembered and comes back as it was; a service that can't be
turned on says why; "pause the heavy ones" is only on when they all pause."""
import sys
sys.dont_write_bytecode = True
import importlib.machinery
import importlib.util
import io
import json
import os
import pathlib
import tempfile
import unittest
from contextlib import redirect_stdout
from unittest import mock

SHELL = pathlib.Path(__file__).resolve().parents[1] / 'desktop' / 'shell'


class Panel(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        env = mock.patch.dict(os.environ, {'XDG_CONFIG_HOME': d.name + '/c', 'XDG_STATE_HOME': d.name + '/s', 'HOME': d.name})
        env.start()
        self.addCleanup(env.stop)
        loader = importlib.machinery.SourceFileLoader('hearth_home_panel_t', str(SHELL / 'hearth-home-panel'))
        self.p = importlib.util.module_from_spec(importlib.util.spec_from_loader(loader.name, loader))
        loader.exec_module(self.p)
        self.did, self.photos, self.refuse = [], {'id': 'immich', 'on': False, 'installed': True, 'running': False, 'failed': False}, None

        def apps(*a):
            if a[0] == 'set':
                self.photos['on'] = self.photos['running'] = a[2] == 'on'
                return {}
            return {'apps': [self.photos]}

        def effect(key, on):
            if self.refuse == key:
                raise self.p.HS.Fail('The disk is full')
            self.did.append((key, on))
        self.p.apps = apps
        self.p.HS.side_effect = effect
        self.p.HS.user_app_precheck = lambda k, raw: None
        self.p.HS.apply_now = lambda: self.did.append('apply')
        self.p.HS.unit_active = lambda *a, **k: False

    def do(self, *a):
        out = io.StringIO()
        with redirect_stdout(out):
            code = self.p.main(['x', *a])
        return code, json.loads(out.getvalue())

    def test_all_off_is_remembered_and_only_that_comes_back(self):
        for s in ('movies', 'photos'):
            self.assertEqual(self.do('set', s, 'on')[0], 0)
        self.assertTrue(self.do('show')[1]['on'])
        self.assertEqual(self.do('all', 'off'), (0, {'error': ''}))
        v = self.do('show')[1]
        self.assertEqual((v['on'], v['held'], [s['id'] for s in v['services'] if s['on']]), (False, True, []))
        self.assertEqual(self.do('all', 'off')[0], 0, 'off twice forgets nothing')
        self.assertEqual(self.do('all', 'on')[0], 0)
        v = self.do('show')[1]
        self.assertEqual((v['held'], [s['id'] for s in v['services'] if s['on']]), (False, ['movies', 'photos']))

    def test_nothing_to_bring_back_is_said(self):
        code, v = self.do('all', 'on')
        self.assertEqual(code, 1)
        self.assertIn('Turn on a service below', v['error'])

    def test_what_didnt_come_back_is_said_and_still_remembered(self):
        for s in ('movies', 'files'):
            self.do('set', s, 'on')
        self.do('all', 'off')
        self.refuse = 'mediaOn'
        code, v = self.do('all', 'on')
        self.assertEqual((code, v['error']), (1, 'The disk is full'))
        self.assertIn(('webOn', True), self.did, 'the other one still came back')
        self.assertTrue(self.do('show')[1]['held'])

    def test_the_heavy_ones_pause_together(self):
        self.assertFalse(self.do('show')[1]['pause']['on'])
        self.do('pause', 'on')
        self.assertTrue(self.do('show')[1]['pause']['on'])
        self.assertIn('apply', self.did)
        self.do('pause', 'off')
        self.assertFalse(self.do('show')[1]['pause']['on'])

    def test_no_backup_isnt_a_backup_that_ran(self):
        self.assertEqual(self.do('backup')[0], 1)


if __name__ == '__main__':
    unittest.main()

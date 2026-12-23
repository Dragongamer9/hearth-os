"""HDR, variable refresh and tearing on Firebox (hearth_firebox_display.py, through hearth-screens): what's on is what
Firebox says; a change is tried first and Firebox goes back by itself; only Keep saves it; KWin's old settings never turn
HDR on; a screen that didn't take it isn't kept; without Firebox it says why. With a stand-in for Firebox that reads the
same files and writes the same state (the real one: .github/scripts/firebox-display-test.sh)."""
import json
import os
import pathlib
import re
import sys
import tempfile
import time
import unittest
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from test_hearth_screens import WLR, FakeRun, hs  # noqa: E402

fbd = hs.fbd
SHELL = pathlib.Path(__file__).resolve().parents[1] / 'desktop' / 'shell'
SETTINGS = pathlib.Path(__file__).resolve().parents[2] / 'hearth-ui' / 'apps' / 'settings' / 'src' / 'cats'


class Display(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.TemporaryDirectory()
        d = self.d.name
        self.run_dir = os.path.join(d, 'run')
        os.makedirs(self.run_dir)
        n = os.path.join(d, 'nimbus')
        self.can = {'DP-1': 'off', 'eDP-1': 'screen-cant'}
        self.refuses = False
        self.now = {}
        self.p = [mock.patch.dict(os.environ, {'XDG_RUNTIME_DIR': self.run_dir, 'XDG_CONFIG_HOME': os.path.join(d, 'config'), 'HEARTH_WM': 'firebox'}),
                  mock.patch.object(hs, 'NIMBUS', n), mock.patch.object(hs, 'SAVED', os.path.join(n, 'screens.json')),
                  mock.patch.object(hs, 'DISPLAY_SH', os.path.join(n, 'display.sh')), mock.patch.object(hs, 'KWINRC', os.path.join(d, 'kwinrc')),
                  mock.patch.object(hs, 'DESKTOP_JSON', os.path.join(d, 'desktop.json')), mock.patch.object(hs, 'SYS_DRM', os.path.join(d, 'drm')),
                  mock.patch.object(hs.io, 'log_event'), mock.patch.object(hs.io, 'notice'), mock.patch.object(hs, '_gio', return_value=(None, None)),
                  mock.patch.object(hs, 'RUN', FakeRun(wlr=WLR)), mock.patch.object(fbd, '_is_firebox', lambda pid: pid == 4242),
                  mock.patch.object(fbd.os, 'kill', self.firebox)]
        for x in self.p:
            x.start()
        self.firebox(4242, 1)

    def tearDown(self):
        for x in reversed(self.p):
            x.stop()
        self.d.cleanup()

    def firebox(self, pid, sig):
        """What Firebox does on SIGHUP (display.c): the trial if it's still on, else what's kept."""
        self.assertEqual(pid, 4242)
        text = ''
        for f, trial in ((os.path.join(self.run_dir, 'firebox-display.try'), True), (fbd.conf_path(), False)):
            if os.path.exists(f):
                text = pathlib.Path(f).read_text()
                until = re.search(r'^until=(\d+)$', text, re.M)
                if not trial or int(until.group(1)) > time.time():
                    break
                os.unlink(f)
                text = ''
        rev = re.search(r'^rev=([0-9A-Za-z.-]{1,47})$', text, re.M)
        screens = {}
        for name, can in self.can.items():
            m = re.search(r'^screen %s hdr=(on|off) sdr=(\d+) vrr=(\w+)$' % re.escape(name), text, re.M)
            want = bool(m) and m.group(1) == 'on'
            word = can if can != 'off' or not want else 'failed' if self.refuses else 'on'
            screens[name] = {'hdr': word, 'sdr': int(m.group(2)) if m else 203, 'vrrCan': name == 'DP-1',
                             'vrr': {'games': 'automatic'}.get(m.group(3), m.group(3)) if m else 'automatic', 'vrrNow': False, 'game': self.now.get(name, '')}
        self.text = text
        pathlib.Path(self.run_dir, 'firebox-display.json').write_text(json.dumps({
            'pid': 4242, 'rev': rev.group(1) if rev else '', 'screens': screens, 'seen': [{'id': 'steam_app_1', 'title': 'A "Game"'}]}))

    def screen(self, name='DP-1'):
        return next(o for o in hs.read('labwc') if o['name'] == name)

    def saved(self):
        return fbd.kept(hs.SAVED)

    def test_what_firebox_says_is_what_is_shown(self):
        o = self.screen()
        self.assertEqual((o['hdr']['capable'], o['hdr']['on'], o['sdrBrightness'], o['vrr']['capable'], o['vrr']['policy']), (True, False, 203, True, 'automatic'))
        e = self.screen('eDP-1')
        self.assertEqual((e['hdr']['capable'], e['hdr']['why'], e['vrr']['capable']), (False, "This screen can't show HDR", False))
        self.assertTrue(hs.info('labwc')['firebox'])

    def test_a_change_is_tried_and_not_kept_until_keep(self):
        live, problem = hs.apply({'outputs': {'DP-1': {'hdr': True}}}, 'labwc')
        self.assertEqual((problem, live[0]['hdr']['on']), ('', True))
        self.assertFalse(os.path.exists(hs.SAVED))
        self.assertFalse(os.path.exists(fbd.conf_path()))
        left = int(re.search(r'^until=(\d+)$', self.text, re.M).group(1)) - time.time()
        self.assertTrue(15 < left <= 60, left)              # past Settings' own 15 s, within what Firebox allows
        hs.keep(['DP-1'], 'labwc')
        self.assertTrue(self.saved()['screens']['DP-1']['hdr'])
        self.assertIn('screen DP-1 hdr=on sdr=203 vrr=games\n', pathlib.Path(fbd.conf_path()).read_text())
        self.assertFalse(os.path.exists(os.path.join(self.run_dir, 'firebox-display.try')))
        self.assertTrue(self.screen()['hdr']['on'])

    def test_going_back_leaves_nothing(self):
        hs.apply({'outputs': {'DP-1': {'hdr': True}}}, 'labwc')
        live, problem = hs.apply({'outputs': {'DP-1': {'hdr': False, 'scale': 1}}}, 'labwc')
        self.assertEqual((problem, live[0]['hdr']['on']), ('', False))
        self.assertFalse(os.path.exists(os.path.join(self.run_dir, 'firebox-display.try')))
        self.assertFalse(os.path.exists(hs.SAVED))

    def test_settings_gone_firebox_goes_back_by_itself(self):
        hs.apply({'outputs': {'DP-1': {'hdr': True}}}, 'labwc')
        with mock.patch.object(time, 'time', return_value=time.time() + 61):
            self.firebox(4242, 1)
            self.assertFalse(self.screen()['hdr']['on'])
            hs.keep(['DP-1'], 'labwc')                      # too late: it isn't on, so it isn't kept
        self.assertFalse(self.saved()['screens'].get('DP-1', {}).get('hdr'))

    def test_a_screen_that_does_not_take_it_says_so_and_is_not_kept(self):
        self.refuses = True
        live, problem = hs.apply({'outputs': {'DP-1': {'hdr': True}}}, 'labwc')
        self.assertIn("didn't take the HDR picture", problem)
        self.assertFalse(live[0]['hdr']['on'])
        hs.keep(['DP-1'], 'labwc')
        self.assertFalse(self.saved()['screens']['DP-1']['hdr'])

    def test_a_screen_without_hdr_is_refused_in_plain_words(self):
        with self.assertRaises(hs.Refused) as e:
            hs.apply({'outputs': {'eDP-1': {'hdr': True}}}, 'labwc')
        self.assertEqual(str(e.exception), "HDR: This screen can't show HDR.")

    def test_kwins_old_settings_turn_nothing_on(self):
        os.makedirs(hs.NIMBUS)
        pathlib.Path(hs.SAVED).write_text(json.dumps({'version': 1, 'outputs': {'DP-1': {'hdr': True, 'vrr': 'always'}}, 'tearing': False}))
        fbd.at_start(hs.SAVED)
        self.assertFalse(os.path.exists(fbd.conf_path()))
        hs.apply({'outputs': {'DP-1': {'sdrBrightness': 250}}}, 'labwc')
        hs.keep(['DP-1'], 'labwc')
        self.assertIn('screen DP-1 hdr=off sdr=250 vrr=games\n', pathlib.Path(fbd.conf_path()).read_text())

    def test_other_screens_and_games_stay_as_they_are(self):
        fbd.set_game('steam_app_1', 'fast', 'A Game', hs.SAVED)
        fbd.set_tearing(False, hs.SAVED)
        hs.apply({'outputs': {'DP-1': {'vrr': 'never'}}}, 'labwc')
        self.assertIn('game=fast steam_app_1\n', self.text)      # a trial has everything in it
        self.assertIn('tearing=off\n', self.text)
        hs.keep(['DP-1'], 'labwc')
        k = self.saved()
        self.assertEqual((k['tearing'], k['games']['steam_app_1']['mode'], k['screens']['DP-1']['vrr']), (False, 'fast', 'never'))

    def test_games_list_and_choices(self):
        self.now = {'DP-1': 'steam_app_1'}
        self.firebox(4242, 1)
        g = hs.info('labwc')['fullScreen']
        self.assertEqual((g['capable'], g['tearing']), (True, True))
        self.assertEqual(g['games'], [{'id': 'steam_app_1', 'title': 'A "Game"', 'choice': 'auto', 'now': True}])
        fbd.set_game('Some Game.exe', 'smooth', '', hs.SAVED)
        self.assertIn('game=smooth Some Game.exe\n', self.text)
        self.assertEqual([x['choice'] for x in hs.info('labwc')['fullScreen']['games']], ['auto', 'smooth'])
        fbd.set_game('Some Game.exe', 'auto', '', hs.SAVED)
        self.assertNotIn('Some Game', self.text)
        for bad in (('', 'fast'), ('a\nscreen DP-1 hdr=on', 'fast'), ('x', 'quick')):
            with self.assertRaises(ValueError):
                fbd.set_game(bad[0], bad[1], '', hs.SAVED)

    def test_without_firebox_it_says_what_it_needs(self):
        os.unlink(os.path.join(self.run_dir, 'firebox-display.json'))
        self.assertEqual(self.screen()['hdr']['why'], fbd.NEEDS_NEWER)       # an older Firebox
        with mock.patch.dict(os.environ, {'HEARTH_WM': 'labwc'}):
            self.assertEqual(self.screen()['hdr']['why'], fbd.NEEDS)
            i = hs.info('labwc')
            self.assertEqual((i['firebox'], i['tearing']['capable'], i['tearing']['why']), (False, False, fbd.NEEDS))
            with self.assertRaises(hs.Refused):
                hs.apply({'outputs': {'DP-1': {'hdr': True}}}, 'labwc')

    def test_a_state_file_left_by_a_firebox_that_is_gone_counts_for_nothing(self):
        with mock.patch.object(fbd, '_is_firebox', return_value=False):
            self.assertIsNone(fbd.state())

    def test_both_settings_apps_show_it(self):
        q = (SHELL / 'SetDisplay.qml').read_text()
        r = (SETTINGS / 'system_display.rs').read_text()
        for t in (q, r):
            for s in ('HDR on the desktop', 'Brightness of everything else', 'Variable refresh rate (VRR / FreeSync)', 'Allow tearing in full-screen games'):
                self.assertIn(s, t)
        self.assertIn('hdr.why', q)
        self.assertIn('"hdr.why"', r)
        for t in ((SHELL / 'SetGamePerf.qml').read_text(), (SETTINGS / 'gaming' / 'perf.rs').read_text()):
            for s in ('Full-screen games on the desktop', 'Smooth', 'Fastest response', 'fullScreen'):
                self.assertIn(s, t)


if __name__ == '__main__':
    unittest.main()

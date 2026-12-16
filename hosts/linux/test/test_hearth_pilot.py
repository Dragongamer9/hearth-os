"""Hearth Pilot (docs/mockups/hearth-pilot, checklist docs/mockups/checklists/hearth-pilot.md): a Hearth Store app,
never built in (red flags 13, 15); Super+Space talks to it only when it's there and its switch is on, and opens the
launcher otherwise, as before; its own section under Hearth in both Settings apps (red flag 24)."""
import importlib.machinery
import importlib.util
import json
import os
import pathlib
import re
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
KEY = SHELL / 'hearth-pilot-key'
QML = (SHELL / 'SetHearthPilot.qml').read_text()
RUST = (ROOT / 'hosts/hearth-ui/apps/settings/src/cats/pilot.rs').read_text()
PAGES = (SHELL / 'settings-pages.js').read_text()
LIST = (ROOT / 'hosts/hearth-ui/apps/settings/src/pages_list.rs').read_text()
APP = ROOT / 'hosts/hearth-ui/apps/pilot'


def load(name, path):
    loader = importlib.machinery.SourceFileLoader(name, str(path))
    spec = importlib.util.spec_from_loader(name, loader)
    mod = importlib.util.module_from_spec(spec)
    loader.exec_module(mod)
    return mod


class TalkKey(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.hs = load('hearth_system_pilot', SHELL / 'hearth-system')
        cls.rc = (ROOT / 'hosts/linux/desktop/labwc/rc.xml').read_text()

    def test_super_space_goes_through_the_key_script(self):
        out = self.hs.rc_with_pilot_key(self.rc, str(SHELL))
        line = next(l for l in out.splitlines() if 'key="W-space"' in l)
        self.assertIn(str(KEY), line)
        # the launcher is still the way out when the script is gone
        self.assertIn('[ -f $k ] &amp;&amp; exec sh $k; hearth-mantel-ipc call launcher toggle', line)
        self.assertEqual(out.count('key="W-space"'), 1)
        # everything else is left as it was
        self.assertEqual(out.replace(line, ''), self.rc.replace(next(l for l in self.rc.splitlines() if 'key="W-space"' in l), ''))

    def test_unchanged_without_the_script_or_with_an_odd_folder(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertEqual(self.hs.rc_with_pilot_key(self.rc, d), self.rc)
            odd = os.path.join(d, "it's here")
            os.makedirs(odd)
            pathlib.Path(odd, 'hearth-pilot-key').write_text('#!/bin/sh\n')
            self.assertEqual(self.hs.rc_with_pilot_key(self.rc, odd), self.rc)

    def test_labwc_config_uses_it(self):
        src = (SHELL / 'hearth-system').read_text()
        self.assertIn('rc = rc_with_pilot_key(rc)', src)

    def run_key(self, pilot=None, cfg=None):
        with tempfile.TemporaryDirectory() as home:
            bin_ = pathlib.Path(home, 'bin'); bin_.mkdir()
            log = pathlib.Path(home, 'log')
            ipc = bin_ / 'hearth-mantel-ipc'
            ipc.write_text('#!/bin/sh\necho "launcher $*" >> %s\n' % log); ipc.chmod(0o755)
            if pilot is not None:
                p = pathlib.Path(home, '.local/bin'); p.mkdir(parents=True)
                (p / 'hearth-pilot').write_text('#!/bin/sh\necho "pilot $*" >> %s\nexit %d\n' % (log, pilot)); (p / 'hearth-pilot').chmod(0o755)
            if cfg is not None:
                c = pathlib.Path(home, '.config/nimbus'); c.mkdir(parents=True)
                (c / 'pilot.json').write_text(cfg)
            env = {'HOME': home, 'PATH': '%s:/usr/bin:/bin' % bin_}
            subprocess.run(['sh', str(KEY)], env=env, check=True, timeout=10)
            return log.read_text().split('\n')[:-1] if log.exists() else []

    def test_without_pilot_the_launcher_opens(self):
        self.assertEqual(self.run_key(), ['launcher call launcher toggle'])

    def test_with_pilot_it_talks(self):
        self.assertEqual(self.run_key(pilot=0), ['pilot talk'])
        self.assertEqual(self.run_key(pilot=0, cfg='{"talkKey": true}'), ['pilot talk'])
        self.assertEqual(self.run_key(pilot=0, cfg='not json'), ['pilot talk'])

    def test_switched_off_or_failing_the_launcher_opens(self):
        self.assertEqual(self.run_key(pilot=0, cfg='{"speed": "fastest", "talkKey" : false}'), ['launcher call launcher toggle'])
        self.assertEqual(self.run_key(pilot=1), ['pilot talk', 'launcher call launcher toggle'])


class StoreApp(unittest.TestCase):
    def test_a_store_app_on_main_and_test_never_built_in(self):
        qu = (ROOT / '.github/workflows/quick-update.yml').read_text()
        self.assertGreaterEqual(qu.count('hearth-pilot'), 3)
        self.assertIn('"hearth-pilot": "Hearth Pilot"', qu)
        build = (ROOT / 'os-bases/peppermint/build.sh').read_text()
        self.assertRegex(build, r'STORE_ONLY_APPS=[^\n]*hearth-pilot')
        for f in ('.github/scripts/hearth-ui-build.sh', '.github/workflows/hearth-apps-rust.yml'):
            self.assertIn('hearth-pilot', (ROOT / f).read_text(), f)
        self.assertIn('"apps/pilot"', (ROOT / 'hosts/hearth-ui/Cargo.toml').read_text())

    def test_no_version_chosen_for_it(self):
        # rule 1: the owner picks it
        self.assertNotRegex((APP / 'Cargo.toml').read_text(), r'(?m)^version\s*=')

    def test_launcher_entry_and_icon(self):
        d = (ROOT / 'os/system_files/usr/share/applications/hearth-pilot.desktop').read_text()
        for k in ('Name=Hearth Pilot', 'Exec=/usr/bin/hearth-pilot', 'TryExec=/usr/bin/hearth-pilot', 'Icon=hearth-pilot', 'StartupWMClass=hearth-pilot'):
            self.assertIn(k, d)
        self.assertTrue((ROOT / 'branding/icons/apps/hearth-pilot.svg').is_file())
        self.assertTrue((SHELL / 'images/glass-icons/hearth-pilot.svg').is_file())

    def test_pictures_of_every_board(self):
        shots = (ROOT / '.github/scripts/hearth-apps-rust-shots.d/pilot.sh').read_text()
        for name in ('pilot-1-home', 'pilot-2-games', 'pilot-3-settings', 'pilot-4-damaged-history'):
            self.assertIn(name, shots)
        for b in ('talk', 'listen', 'see', 'ask', 'game'):
            self.assertIn(b, re.search(r'for b in ([^;]*);', shots).group(1))
        self.assertIn('hearth-pilot', (ROOT / '.github/scripts/hearth-apps-rust-shots.d/zz-scale.sh').read_text())

    def test_checklist(self):
        c = (ROOT / 'docs/mockups/checklists/hearth-pilot.md').read_text()
        self.assertRegex(c, r'(?m)^Release: ')
        for board in ('talk', 'see', 'ask', 'game', 'games', 'home', 'settings', 'hh'):
            self.assertTrue((ROOT / ('docs/mockups/hearth-pilot/%s.png' % board)).is_file(), board)


class OwnSection(unittest.TestCase):
    def test_its_own_section_under_hearth_in_both(self):
        self.assertIn('{ id: "pilot", icon: "mic", label: "Hearth Pilot", landing: "hearth-pilot", group: "hearth" }', PAGES)
        self.assertIn('id: "hearth-pilot", file: "SetHearthPilot.qml", cat: "pilot"', PAGES)
        self.assertRegex(PAGES, r'cats: \[[^\]]*"pilot"')
        self.assertIn('("pilot", "Hearth Pilot", "hearth-pilot")', LIST)
        self.assertRegex(LIST, r'HEARTH_CATS: &\[&str\] = &\[[^\]]*"pilot"')
        self.assertIn('hearth-pilot', (SHELL / 'settings-index.js').read_text())

    def test_a_store_app_never_assumed_to_be_there(self):
        for text in (QML, RUST):
            self.assertIn("Hearth Pilot isn't on this PC", text)
            self.assertIn('"hearth-store-app", "--app", "part-hearth-pilot"', text)
            self.assertIn('hearth-part path hearth-pilot', text)

    def test_the_two_apps_save_the_same_keys_with_the_same_defaults(self):
        prefs = (APP / 'src/prefs.rs').read_text()
        for key, d in (('speed', '"balanced"'), ('talkKey', 'true'), ('padChord', 'true'), ('hearing', '"accurate"'),
                       ('sayDone', 'false'), ('showNumbers', 'false'), ('quickModel', '"haiku"'), ('planModel', '"opus"'),
                       ('games', 'true'), ('wakeWord', 'false')):
            self.assertIn(key, prefs, key)
            self.assertIn('"%s"' % key, RUST, key)
            self.assertRegex(QML, r'page\.(pick|on)\("%s", [^)]*%s\)' % (key, re.escape(d)), key)
            self.assertIn('page.set("%s"' % key, QML)

    def test_the_two_apps_say_the_same_words(self):
        for words in ("Talking to it", "Speed", "Talk with Super + Space", "On a controller", "Wake word",
                      "Hearing", "Show what it reads on screen", "Its brain", "Quick steps", "Plans for bigger jobs",
                      "Claude account and hearing downloads", "Play games", "Game brain", "Always ask before",
                      ", then what to do. Off by default: while it's on the microphone stays open, and what's heard stays on this PC",
                      "NVIDIA's model for real time play, downloaded to this PC for your own use (about 5 GB with what runs it). ",
                      "Agree and download", "Read the license", "Not now", "Remove",
                      "non-commercial purposes only"):
            self.assertIn(words, QML, words)
            self.assertIn(words, RUST, words)

    def test_saved_through_the_settings_helpers(self):
        # red flag 9: merged, atomic, a .bak; a file that can't be read is repaired, never saved over
        self.assertIn('SettingsWriter { id: writer; path: page.file; history: true }', QML)
        self.assertIn('writer.merge(m)', QML)
        self.assertIn('catch (e) { writer.repair(); }', QML)
        self.assertIn('sh.json_cmd(&file(), json!', RUST)

    def test_the_game_brain_is_real_in_both_apps(self):
        # red flag 18: its state is Hearth Pilot's own, read live (hearth-pilot brain-state), never a saved guess;
        # red flag 17: Get is off only while it can't work (no card it runs on, an older Hearth Pilot), and says why
        for cmd in ('brain-state', 'brain-start', 'brain-cancel', 'brain-remove'):
            self.assertIn(cmd, QML, cmd)
            self.assertIn('"%s"' % cmd, RUST, cmd)
            self.assertIn('Some("%s")' % cmd, (APP / 'src/main.rs').read_text(), cmd)
        self.assertIn('Downloaded \u2713', QML)
        self.assertIn('Downloaded \\u{2713}', RUST)
        # NVIDIA's license is shown before anything is downloaded
        self.assertIn('onActivated: { page.brainAsk = false; page.brainRun("brain-start"); }', QML)
        self.assertIn('Msg::BrainAgree => {', RUST)
        # a timer only while it downloads (red flag 19)
        self.assertIn('running: page.brainIs === "getting"', QML)
        self.assertIn('v["state"] == "getting"', RUST)
        self.assertNotIn('enabled: false', QML)

    def test_the_wake_word_is_opt_in_and_starts_with_desktop_mode(self):
        wake = (APP / 'src/wake.rs').read_text()
        # it listens only while the setting is on, and checks it again every few seconds
        self.assertIn('if !p.wake_word {', wake)
        self.assertIn('if !crate::prefs::load().wake_word {', wake)
        # nothing heard is kept: the short bits and the recording are deleted
        self.assertIn('let _ = std::fs::remove_file(&clip);', wake)
        # startup follows the setting, in the app and in both Settings apps
        self.assertIn('.config/autostart/hearth-pilot.desktop', wake)
        self.assertIn('X-Hearth-Pilot=wake', wake)
        self.assertIn('crate::wake::sync(Some(a.prefs.wake_word))', (APP / 'src/window.rs').read_text())
        self.assertIn('wake-sync " + want', QML)
        self.assertIn('pilot_cmd(&["wake-sync"', RUST)
        # Desktop Mode starts ~/.config/autostart apps when you sign in
        autostart = (ROOT / 'hosts/linux/desktop/labwc/autostart').read_text()
        self.assertIn('hearth-tasks" autostart-run', autostart)

    def test_two_columns_like_the_board_when_wide(self):
        # the settings board: talking on the left; its brain, games and Always ask before on the right
        self.assertIn('if two_columns(a.sh.width)', RUST)
        self.assertIn('Some(c.push(row![l, r]', RUST)
        brain = RUST.index('r = r.push(head(&p, "Its brain"))')
        self.assertLess(RUST.index('l = l.push(srow(&p, G::Grid, "Show what it reads'), brain)
        self.assertGreater(RUST.index('r = r.push(srow(&p, G::Shield, "Always ask before"'), brain)
        main = (ROOT / 'hosts/hearth-ui/apps/settings/src/main.rs').read_text()
        self.assertIn('window::Event::Resized(size)) => Some(Msg::Width(size.width))', main)
        self.assertIn('columns: page.width >= 1250 ? 2 : 1', QML)
        # the CI picture at 1280 squeezed each row's words to a word a line: two columns only from 1500
        self.assertIn('width >= 1500.0', RUST)
        self.assertLess(QML.index('title: "Show what it reads on screen"'), QML.index('SetHeader { text: "Its brain" }'))


class GamesPageLikeTheBoard(unittest.TestCase):
    # board "Games": rough real-time games read "Real time + coach" once the game brain is here, coach every 5 s
    def test_rough_games_go_real_time_with_the_coach(self):
        game = (APP / 'src/game.rs').read_text()
        self.assertIn('unwrap_or(default_mode(level, ready))', game)
        self.assertIn('level == Level::Roughly && brain_ready', game)
        win = (APP / 'src/window.rs').read_text()
        self.assertIn('"Real time + coach"', win)
        self.assertIn('mode_words(g.mode)', win)
        self.assertIn('"Coach: Claude Haiku, every 5 s"', win)

    # board "Ask": the keys are white caps beside the words, and what it stops before are rounded labels, not buttons
    def test_ask_card_keys_and_labels_like_the_board(self):
        bar = (APP / 'src/bar.rs').read_text()
        self.assertIn('key_chip(p, r.yes.clone(), "Enter", true', bar)
        self.assertIn('key_chip(p, r.no.clone(), "Esc", false', bar)
        self.assertNotIn('"{}  Enter"', bar)
        self.assertEqual(bar.count('pill(p, *w)'), 2)


class StartsBeforeYouLetGo(unittest.TestCase):
    # the owner, Dec 16: start early, safe steps only
    def test_only_safe_steps_start_early(self):
        src = (APP / 'src/reflex.rs').read_text()
        body = src[src.index('pub fn early_ok'):src.index('/// In words')]
        for safe in ('Reflex::Open(_)', 'Reflex::SwitchTo(_)', 'Reflex::Scroll(..)'):
            self.assertIn(safe, body)
        for risky in ('Type', 'Keys', 'PressNumber', 'PressNamed', 'Stop', 'Undo', 'Again', '"close"', '"mute"'):
            self.assertNotIn(risky, body[body.index('matches!'):])
        eng = (APP / 'src/engine.rs').read_text()
        step = eng[eng.index('fn early_step('):eng.index('/// The talk key came up')]
        # never while an ask card is up or a job runs, and once per talk
        self.assertIn('self.answering.load(Ordering::SeqCst) || self.busy.load(Ordering::SeqCst)', step)
        self.assertIn('if early.is_some()', step)
        self.assertIn('.filter(Reflex::early_ok)', step)
        self.assertIn('reflex::after_early(done, asked)', eng)


class BoxesOnTheScreen(unittest.TestCase):
    """Line 37: every box exactly over its button. On Wayland apps say where a button is inside its window, and the
    window says 0,0, so Firebox says where each window is (src/hearth-windows.c) and the boxes are moved by it."""
    @classmethod
    def setUpClass(cls):
        cls.see = load('pilot_see', APP / 'src/see.py')

    WINS = [{"app": "foot", "title": "Terminal", "front": False, "x": 40, "y": 30, "width": 800, "height": 600},
            {"app": "org.gnome.Nautilus", "title": "Videos", "front": True, "x": 300, "y": 120, "width": 900, "height": 700}]

    def test_an_app_that_says_its_place_on_the_screen_is_left_alone(self):
        self.assertEqual(self.see.placing([300, 120, 900, 700], "Videos", self.WINS), (0, 0, "screen"))

    def test_moved_by_where_firebox_says_its_window_is(self):
        self.assertEqual(self.see.placing([0, 0, 900, 700], "Videos", self.WINS), (300, 120, "firebox"))
        self.assertEqual(self.see.placing(None, "Terminal", self.WINS), (40, 30, "firebox"))

    def test_the_front_one_when_two_share_a_title(self):
        two = self.WINS + [{"title": "Videos", "front": False, "x": 5, "y": 5}]
        self.assertEqual(self.see.placing([0, 0, 1, 1], "Videos", two), (300, 120, "firebox"))

    def test_the_front_one_when_the_title_isnt_listed(self):
        self.assertEqual(self.see.placing([0, 0, 1, 1], "", self.WINS), (300, 120, "firebox"))

    def test_unsure_without_firebox_or_with_a_different_window(self):
        self.assertEqual(self.see.placing([0, 0, 1, 1], "Videos", []), (0, 0, "window"))
        other = [{"title": "Videos", "front": False, "x": 1, "y": 1}, {"title": "Mail", "front": True, "x": 9, "y": 9}]
        self.assertEqual(self.see.placing([0, 0, 1, 1], "Notes", [{"title": "Notes 2", "front": False}]), (0, 0, "window"))
        self.assertEqual(self.see.placing([0, 0, 1, 1], "Videos", other), (1, 1, "firebox"))
        self.assertEqual(self.see.placing([0, 0, 1, 1], "Videos", [{"title": "Videos", "x": "odd"}]), (0, 0, "window"))

    def test_a_missing_or_broken_file_is_no_windows(self):
        with tempfile.TemporaryDirectory() as d:
            old = os.environ.get('XDG_RUNTIME_DIR')
            os.environ['XDG_RUNTIME_DIR'] = d
            try:
                self.assertEqual(self.see.firebox_windows(), [])
                pathlib.Path(d, 'firebox-windows.json').write_text('{not json')
                self.assertEqual(self.see.firebox_windows(), [])
                pathlib.Path(d, 'firebox-windows.json').write_text(json.dumps({"version": 1, "windows": self.WINS + [3]}))
                self.assertEqual(len(self.see.firebox_windows()), 2)
            finally:
                if old is None:
                    os.environ.pop('XDG_RUNTIME_DIR')
                else:
                    os.environ['XDG_RUNTIME_DIR'] = old

    def test_a_hearth_apps_own_map_moved_to_where_its_window_is(self):
        # line 36: Hearth's apps tell Hearth Pilot what they show (hearth_ui::appmap), matched by Firebox's pid
        with tempfile.TemporaryDirectory() as d:
            old = os.environ.get('XDG_RUNTIME_DIR')
            os.environ['XDG_RUNTIME_DIR'] = d
            try:
                pid = os.getpid()
                wins = [{"app": "hearth-files", "title": "Videos", "front": True, "x": 300, "y": 120, "pid": pid}]
                self.assertIsNone(self.see.hearth_app_map(wins), 'no map written: the screen reader is used')
                os.makedirs(os.path.join(d, 'hearth-apps'))
                m = {"version": 1, "pid": pid, "elements": [
                    {"role": "button", "name": "New folder", "box": [10, 50, 120, 36], "can_press": True},
                    {"role": "entry", "name": "", "value": "holiday", "box": [400, 8, 300, 32], "focused": True},
                    {"role": "label", "name": "Videos", "box": [20, 100, 80, 20]}, 7]}
                pathlib.Path(d, 'hearth-apps', '%d.json' % pid).write_text(json.dumps(m))
                got = self.see.hearth_app_map(wins)
                self.assertEqual(got['placed'], 'firebox')
                self.assertEqual([e['role'] for e in got['elements']], ['push button', 'entry', 'label'])
                self.assertEqual(got['elements'][0]['box'], [310, 170, 120, 36])
                self.assertTrue(got['elements'][0]['can_press'] and got['elements'][1]['can_type'])
                self.assertEqual(got['elements'][1]['value'], 'holiday')
                # another window in front, or a map from another process: not used
                self.assertIsNone(self.see.hearth_app_map([dict(wins[0], front=False)]))
                self.assertIsNone(self.see.hearth_app_map([dict(wins[0], pid=pid + 999999)]))
                fb = {"screen": {"x": -1920, "y": 0, "width": 3840, "height": 1080}}
                self.assertEqual(self.see.firebox_screen(fb), [-1920, 0, 3840, 1080])
                self.assertIsNone(self.see.firebox_screen({"screen": {"x": 0}}))
            finally:
                if old is None:
                    os.environ.pop('XDG_RUNTIME_DIR')
                else:
                    os.environ['XDG_RUNTIME_DIR'] = old

    def test_every_hearth_app_tells_pilot_what_it_shows(self):
        ui = ROOT / 'hosts/hearth-ui'
        self.assertIn('crate::appmap::mapped(', (ui / 'src/describe.rs').read_text())
        apps = []
        for main in sorted(ui.glob('apps/*/src')):
            name = main.parent.name
            text = ''.join(f.read_text() for f in main.rglob('*.rs'))
            if 'iced::application(' not in text or name in ('pilot',):
                continue
            if 'with_bar(' not in text and 'appmap::mapped(' not in text:
                apps.append(name)
        self.assertEqual(apps, [], 'these apps don\'t tell Hearth Pilot what they show')
        app = (ui / 'src/appmap.rs').read_text()
        self.assertIn('pilot_running()', app, 'nothing is written while Hearth Pilot isn\'t running')
        self.assertIn('RedrawRequested', app, 'only after the window is drawn, never on a timer')

    def test_esc_twice_or_your_own_mouse_stops_it(self):
        # lines 25 and 26: Firebox sees real keys and moves and writes the stop while Hearth Pilot's mark is there
        fb = ROOT / 'hosts/firebox'
        c = (fb / 'src/hearth-windows.c').read_text()
        self.assertIn('hearth-pilot-working', c)
        self.assertIn('hearth-pilot-stop', c)
        self.assertIn('is_virtual ||', c, 'its own keys (a virtual keyboard) never stop it')
        self.assertIn('hearth_pilot_key(event->keycode', (fb / 'src/input/keyboard.c').read_text())
        cur = (fb / 'src/input/cursor.c').read_text()
        # only in the relative-motion handler: Hearth Pilot's own pointer is absolute
        rel = cur[cur.index('handle_motion(struct wl_listener'):cur.index('handle_motion_absolute(struct wl_listener')]
        self.assertIn('hearth_pilot_motion(', rel)
        self.assertNotIn('hearth_pilot_motion(', cur[cur.index('handle_motion_absolute(struct wl_listener'):])
        eng = (APP / 'src/engine.rs').read_text()
        self.assertEqual(eng.count('crate::hands::start(self.stop.clone())'), 2, 'for a job and for a game')
        self.assertIn('crate::hands::end()', eng)

    def test_firebox_writes_the_file_as_windows_change(self):
        fb = ROOT / 'hosts/firebox'
        c = (fb / 'src/hearth-windows.c').read_text()
        self.assertIn('firebox-windows.json', c)
        self.assertIn('rename(', c, 'written whole, never half a file')
        for f, call in (('src/view.c', 3), ('src/view-impl-common.c', 2)):
            self.assertGreaterEqual((fb / f).read_text().count('hearth_windows_changed();'), call, f)
        self.assertIn("src/hearth-windows.c", (fb / 'meson.build').read_text())


if __name__ == '__main__':
    unittest.main()

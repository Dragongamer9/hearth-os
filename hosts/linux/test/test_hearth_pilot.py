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
                      "NVIDIA's game model for real time play: not available yet"):
            self.assertIn(words, QML, words)
            self.assertIn(words, RUST, words)

    def test_saved_through_the_settings_helpers(self):
        # red flag 9: merged, atomic, a .bak; a file that can't be read is repaired, never saved over
        self.assertIn('SettingsWriter { id: writer; path: page.file; history: true }', QML)
        self.assertIn('writer.merge(m)', QML)
        self.assertIn('catch (e) { writer.repair(); }', QML)
        self.assertIn('sh.json_cmd(&file(), json!', RUST)

    def test_what_cant_work_yet_is_disabled(self):
        # red flag 17
        self.assertEqual(QML.count('enabled: false'), 1)
        self.assertEqual(RUST.count('None::<Msg>'), 1)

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


if __name__ == '__main__':
    unittest.main()

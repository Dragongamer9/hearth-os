"""The cooler's screen in Steam's Game Mode (Hearth Cooler Screen; the owner approved it Dec 18, 2026;
hosts/gamescope-hearth). Red flag 2: Game Mode must always come up. nimbus-session's run_steam_mode runs for real here
(its >>> steam game mode block, with the >>> cooler in game mode block before it), with stand-ins for both gamescopes
and Steam, and these are checked:

* everything there (the app on, the switch not off, a cooler connected, Hearth's gamescope, reaper and helper, its
  --version runs): Hearth's gamescope, told which screen to lease and which helper to start;
* Hearth's gamescope ending with an error right away: marked failed and Steam Game Mode at once with the system's
  gamescope (same start), and the next start uses the system's without trying it; a crash later is marked too; a newer
  copy (another folder) is tried again; a normal end marks nothing;
* each missing piece (the helper, the reaper, gamescope itself, a --version that fails, no cooler connected, the app off,
  the switch off, Safe graphics, an extra player): the system's gamescope, exactly as before;
* the Session part carries Hearth's gamescope, and the switch is in the app and both Settings apps (red flag 24).
Nothing here starts a real gamescope or Steam."""
import sys
sys.dont_write_bytecode = True
import json
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SESSION = ROOT / 'hosts/linux/session/nimbus-session'
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from test_main_screen import edid  # noqa: E402


def blocks():
    text = SESSION.read_text()
    c = re.search(r'# >>> cooler in game mode\n(.*?)# <<< cooler in game mode', text, re.S)
    s = re.search(r'# >>> steam game mode\n(.*?)# <<< steam game mode', text, re.S)
    assert c and s
    return c.group(1), s.group(1)


class CoolerGameMode(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix='hearth-cooler-gm-')
        self.run_dir = os.path.join(self.tmp, 'run')
        self.bin = os.path.join(self.tmp, 'bin')
        self.home = os.path.join(self.tmp, 'home')
        self.gs = os.path.join(self.tmp, 'part', 'gamescope')
        self.sys = os.path.join(self.tmp, 'sys')
        for d in (self.run_dir, self.bin, self.gs, self.sys, os.path.join(self.home, '.config', 'nimbus')):
            os.makedirs(d)
        for tool in ('sh', 'cat', 'date', 'mkdir', 'chmod', 'rm', 'printf', 'env', 'echo', 'sleep', 'timeout', 'true',
                     'grep', 'kill', 'dirname', 'wc', 'mv', 'readlink', 'head', 'sed', 'tail', 'tr', 'cut', 'python3', 'id'):
            p = shutil.which(tool)
            if p and not os.path.exists(os.path.join(self.bin, tool)):
                os.symlink(p, os.path.join(self.bin, tool))
        # Steam set up before (its launcher has run), so Steam Game Mode starts
        steam = os.path.join(self.home, '.local', 'share', 'Steam')
        os.makedirs(steam)
        open(os.path.join(steam, 'steam.sh'), 'w').close()
        self.fake(os.path.join(self.bin, 'steam'), 'exit 0')
        self.calls = os.path.join(self.tmp, 'calls')
        # The system's gamescope: always works
        self.fake(os.path.join(self.bin, 'gamescope'), 'echo "system lease=${HEARTH_GAMESCOPE_LEASE:-none}" >>%s; exit 0' % self.calls)
        self.hearth(rc=0)
        self.cooler('Nautilus LCD', 'connected')
        self.conf({'on': True})

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def fake(self, path, body):
        with open(path, 'w') as f:
            f.write('#!/bin/sh\n' + body + '\n')
        os.chmod(path, 0o755)

    def hearth(self, rc=0, version_rc=0, sleep=0, folder=None):
        d = folder or self.gs
        os.makedirs(d, exist_ok=True)
        self.fake(os.path.join(d, 'gamescope'),
                  '[ "$1" = --version ] && exit %d\n'
                  'echo "hearth lease=$HEARTH_GAMESCOPE_LEASE cmd=$HEARTH_GAMESCOPE_LEASE_CMD reaper=$(command -v gamescopereaper)" >>%s\n'
                  'sleep %d\nexit %d' % (version_rc, self.calls, sleep, rc))
        self.fake(os.path.join(d, 'gamescopereaper'), 'exit 0')
        self.fake(os.path.join(d, 'hearth-cooler-kms'), 'exit 0')

    def cooler(self, model, status):
        c = os.path.join(self.sys, 'card1-DP-3')
        os.makedirs(c, exist_ok=True)
        open(os.path.join(c, 'status'), 'w').write(status + '\n')
        open(os.path.join(c, 'edid'), 'wb').write(edid(model, '0001'))
        tv = os.path.join(self.sys, 'card1-HDMI-A-1')
        os.makedirs(tv, exist_ok=True)
        open(os.path.join(tv, 'status'), 'w').write('connected\n')
        open(os.path.join(tv, 'edid'), 'wb').write(edid('TCL 55S455', 'ABC123'))

    def conf(self, v):
        with open(os.path.join(self.home, '.config', 'nimbus', 'cooler-screen.json'), 'w') as f:
            json.dump(v, f)

    def run_mode(self, extra_env=None, min_secs='20'):
        cool, steam = blocks()
        script = os.path.join(self.tmp, 'run.sh')
        with open(script, 'w') as f:
            f.write('RUN=%s\nNEXT="$RUN/nimbus-next"\nLOG=%s\nSESSION_CONF=%s\nENV_GAMESCOPE_ARGS=""\n'
                    % (self.run_dir, os.path.join(self.tmp, 'session.log'), os.path.join(self.tmp, 'session.conf')))
            f.write('log() { echo "$*" >>"$LOG"; }\nhave() { command -v "$1" >/dev/null 2>&1; }\n')
            f.write(cool + '\n' + steam + '\nrun_steam_mode\necho "rc=$?"\n')
        env = {'PATH': self.bin, 'HOME': self.home, 'STEAM_MODE_MIN_SECS': min_secs, 'USER': 'player',
               'HEARTH_DECKY_UNIT': os.path.join(self.tmp, 'no-decky.service'),
               'HEARTH_DECKY_BUILTIN': os.path.join(self.tmp, 'no-decky@.service'),
               'HEARTH_STEAM_FIRSTRUN_LAUNCHERS': os.path.join(self.bin, 'steam'),
               'HEARTH_SYS_DRM': self.sys, 'HEARTH_COOLER_GS_DIR': self.gs,
               'HEARTH_SAFE_GRAPHICS': os.path.join(self.tmp, 'no-safe-graphics'),
               'XDG_STATE_HOME': os.path.join(self.home, '.local', 'state')}
        env.update(extra_env or {})
        if os.path.exists(self.calls):
            os.remove(self.calls)
        r = subprocess.run(['/bin/sh', script], env=env, capture_output=True, text=True, timeout=90)
        self.assertIn('rc=0', r.stdout, r.stderr)
        return r

    def ran(self):
        try:
            return open(self.calls).read().strip().splitlines()
        except OSError:
            return []

    def log(self):
        try:
            return open(os.path.join(self.tmp, 'session.log')).read()
        except OSError:
            return ''

    def failed_mark(self):
        p = os.path.join(self.home, '.local', 'state', 'hearth', 'cooler-gamescope-failed')
        return open(p).read() if os.path.exists(p) else None

    # ---- everything there

    def test_everything_there_uses_hearths_gamescope_with_the_cooler_leased(self):
        self.run_mode()
        calls = self.ran()
        self.assertEqual(len(calls), 1, calls)
        self.assertTrue(calls[0].startswith('hearth lease=DP-3 cmd=%s/hearth-cooler-kms' % self.gs), calls)
        self.assertIn('reaper=%s/gamescopereaper' % self.gs, calls[0], "its own reaper, from the same folder")
        self.assertIn("Hearth's gamescope, with DP-3 leased", self.log())
        self.assertIsNone(self.failed_mark(), 'a normal end marks nothing')

    def test_the_switch_on_by_default(self):
        self.conf({'on': True})  # no "gameMode": the board's default (board 4: Game Mode games on the cooler)
        self.run_mode()
        self.assertTrue(self.ran()[0].startswith('hearth'))

    # ---- the guard: Game Mode always comes up

    def test_failing_right_away_marks_it_and_starts_game_mode_with_the_systems_gamescope_at_once(self):
        self.hearth(rc=1)
        self.run_mode()
        calls = self.ran()
        self.assertEqual(len(calls), 2, calls)
        self.assertTrue(calls[0].startswith('hearth'))
        self.assertEqual(calls[1], 'system lease=none', 'the same start goes on with the system gamescope, nothing leased')
        mark = self.failed_mark()
        self.assertTrue(mark and mark.splitlines()[0] == os.path.join(self.gs, 'gamescope'), mark)
        self.assertIn('ended right after starting (code 1)', mark)
        # the next start doesn't try it again
        self.run_mode()
        self.assertEqual(self.ran(), ['system lease=none'])
        self.assertIn('stopped Game Mode before', self.log())

    def test_a_crash_later_is_marked(self):
        self.hearth(rc=139)
        self.run_mode(min_secs='0')
        self.assertTrue(self.ran()[0].startswith('hearth'))
        self.assertIn('crashed (code 139)', self.failed_mark() or '')
        self.run_mode(min_secs='0')
        self.assertEqual(self.ran(), ['system lease=none'])

    def test_a_newer_copy_is_tried_again(self):
        self.hearth(rc=1)
        self.run_mode()
        newer = os.path.join(self.tmp, 'part2', 'gamescope')
        self.hearth(rc=0, folder=newer)
        self.run_mode({'HEARTH_COOLER_GS_DIR': newer})
        self.assertTrue(self.ran()[0].startswith('hearth lease=DP-3 cmd=%s' % newer), self.ran())

    def test_try_again_removing_the_mark_uses_it_again(self):
        self.hearth(rc=1)
        self.run_mode()
        os.remove(os.path.join(self.home, '.local', 'state', 'hearth', 'cooler-gamescope-failed'))
        self.hearth(rc=0)
        self.run_mode()
        self.assertTrue(self.ran()[0].startswith('hearth'))

    def test_a_version_that_doesnt_run_isnt_used(self):
        self.hearth(version_rc=127)
        self.run_mode()
        self.assertEqual(self.ran(), ['system lease=none'])
        self.assertIn("doesn't run on this PC", self.log())

    def test_each_missing_piece_means_the_systems_gamescope(self):
        for name in ('hearth-cooler-kms', 'gamescopereaper', 'gamescope'):
            with self.subTest(missing=name):
                self.hearth(rc=0)
                os.remove(os.path.join(self.gs, name))
                self.run_mode()
                self.assertEqual(self.ran(), ['system lease=none'])
                self.assertIn("Hearth's gamescope isn't here yet", self.log())

    def test_no_part_folder_at_all(self):
        self.run_mode({'HEARTH_COOLER_GS_DIR': os.path.join(self.tmp, 'nowhere')})
        self.assertEqual(self.ran(), ['system lease=none'])

    def test_no_cooler_connected_or_not_a_cooler(self):
        self.cooler('Nautilus LCD', 'disconnected')
        self.run_mode()
        self.assertEqual(self.ran(), ['system lease=none'])
        self.cooler('DELL U2723QE', 'connected')
        self.run_mode()
        self.assertEqual(self.ran(), ['system lease=none'])

    def test_the_app_off_or_the_switch_off_or_a_broken_file(self):
        for conf in ({'on': False}, {}, {'on': True, 'gameMode': False}, None):
            with self.subTest(conf=conf):
                if conf is None:
                    with open(os.path.join(self.home, '.config', 'nimbus', 'cooler-screen.json'), 'w') as f:
                        f.write('{broken')
                else:
                    self.conf(conf)
                self.run_mode()
                self.assertEqual(self.ran(), ['system lease=none'])

    def test_safe_graphics_and_an_extra_player(self):
        safe = os.path.join(self.tmp, 'safe')
        open(safe, 'w').close()
        self.run_mode({'HEARTH_SAFE_GRAPHICS': safe})
        self.assertEqual(self.ran(), ['system lease=none'])

    def test_settings_are_never_written(self):
        p = os.path.join(self.home, '.config', 'nimbus', 'cooler-screen.json')
        before = open(p).read()
        self.hearth(rc=1)
        self.run_mode()
        self.assertEqual(open(p).read(), before, 'the session marks a failure in its own state, never in the settings')

    # ---- where it lives

    def test_the_built_in_session_never_finds_one(self):
        # The image's /usr/bin/nimbus-session has no gamescope/ beside it: Hearth's gamescope only comes from the Store.
        cool, _ = blocks()
        self.assertIn('echo "$here/gamescope"', cool)
        self.assertNotIn('/usr/', re.sub(r'#.*', '', cool.split('cooler_gs_output()')[0]))

    # ---- gamescope stopping on a window that has gone (Dec 24, 2026): Hearth's goes on, the system's doesn't
    ASSERT = "gamescope: ../types/seat/wlr_seat_keyboard.c:407: wlr_seat_keyboard_notify_enter: Assertion \\`surface' failed."

    def system(self, body):
        self.fake(os.path.join(self.bin, 'gamescope'), 'echo "system lease=${HEARTH_GAMESCOPE_LEASE:-none}" >>%s\n%s' % (self.calls, body))

    def start(self, **k):
        nxt = os.path.join(self.run_dir, 'nimbus-next')  # (the session reads what's next and takes it away)
        if os.path.exists(nxt):
            os.remove(nxt)
        self.run_mode(**k)

    def fixed(self):
        return os.path.exists(os.path.join(self.home, '.local', 'state', 'hearth', 'gamescope-no-surface'))

    def who(self):
        return [l.split()[0] + ' ' + l.split()[1] for l in open(self.calls).read().splitlines()]

    def test_the_no_surface_crash_moves_this_pc_to_hearths_gamescope(self):
        self.cooler('Nautilus LCD', 'disconnected')
        self.start()
        self.assertEqual(self.who(), ['system lease=none'], 'nothing changes on a PC it never happened to')
        self.assertFalse(self.fixed())
        self.system('echo "%s" >&2\nexit 134' % self.ASSERT)
        self.start()
        self.assertEqual(self.who(), ['system lease=none', 'hearth lease='], 'at once, with nothing leased')
        self.assertTrue(self.fixed())
        self.start()
        self.assertEqual(self.who(), ['hearth lease='], 'and from then on')

    def test_a_no_surface_crash_later_counts_for_the_next_start(self):
        self.cooler('Nautilus LCD', 'disconnected')
        self.system('echo "%s" >&2\nexit 134' % self.ASSERT)
        self.start(min_secs='0')
        self.assertEqual(self.who(), ['system lease=none'])
        self.start()
        self.assertEqual(self.who(), ['hearth lease='])

    def test_other_crashes_and_old_words_change_nothing(self):
        self.cooler('Nautilus LCD', 'disconnected')
        for body in ('echo "vulkan: device lost" >&2\nexit 134', 'echo "%s" >&2\nexit 1' % self.ASSERT, 'exit 134'):
            # (the last one: the words are still in the log, from the run before)
            self.system(body)
            self.start()
            self.assertFalse(self.fixed(), body)
            self.assertNotIn('hearth', ' '.join(self.who()))

    def test_hearths_failing_there_brings_the_systems_back(self):
        self.cooler('Nautilus LCD', 'disconnected')
        self.system('echo "%s" >&2\nexit 134' % self.ASSERT)
        self.start()
        self.system('exit 0')
        self.hearth(rc=1)
        self.start()
        self.assertEqual(self.who(), ['hearth lease=', 'system lease=none'])
        self.start()
        self.assertEqual(self.who(), ['system lease=none'], 'that copy is never tried again')

    def test_the_fix_is_in_hearths_gamescope(self):
        patch = (ROOT / 'hosts/gamescope-hearth/gamescope-no-surface.patch').read_text()
        self.assertEqual(patch.count('notify_clear_focus( wlserver.wlr.seat )'), 2)
        build = (ROOT / '.github/scripts/gamescope-hearth-build.sh').read_text()
        self.assertIn('gamescope-no-surface.patch', build)

    def test_the_session_part_carries_it(self):
        qu = (ROOT / '.github/workflows/quick-update.yml').read_text()
        self.assertIn('gamescope-hearth-build.sh', qu)
        self.assertIn('/tmp/part/gamescope/', qu)

    def test_the_switch_is_in_the_app_and_both_settings(self):
        for f in ('hosts/hearth-ui/apps/cooler-screen/src/view.rs', 'hosts/hearth-ui/apps/settings/src/cats/cooler.rs',
                  'hosts/linux/desktop/shell/SetCoolerScreen.qml', 'hosts/linux/desktop/shell/settings-index.js'):
            self.assertIn('Show the cooler screen in Game Mode', (ROOT / f).read_text(), f)
        for f in ('hosts/hearth-ui/apps/cooler-screen/src/conf.rs', 'hosts/hearth-ui/apps/settings/src/cats/cooler.rs',
                  'hosts/linux/desktop/shell/SetCoolerScreen.qml'):
            self.assertIn('"gameMode"' if not f.endswith('.qml') else 'gameMode', (ROOT / f).read_text(), f)


if __name__ == '__main__':
    unittest.main()

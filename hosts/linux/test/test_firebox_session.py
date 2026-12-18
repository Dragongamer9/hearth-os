"""Mantel on Firebox (hosts/firebox: Hearth's own labwc with SceneFX's Liquid Glass), THE compositor (the owner, Dec 18,
2026: "firebox needs to replace Labwc", "all firebox is is just labwc"). No "Use Firebox" switch: an old HEARTH_FIREBOX
line is left as it is, no longer applies and is told once (red flag 9: the session never writes the setting). The safe
start, in steps: Firebox with its effects; Firebox in safe mode (FIREBOX_SAFE=1, effects off) when the effects didn't
start (counted; twice in a row → safe mode until Try Firebox again), crashed twice within a few minutes, or the graphics
run them badly (only a software renderer, no render node, an old Nvidia driver, a check that hangs) or it's safe
graphics; stock labwc, the hidden last resort, only when Firebox is missing, SceneFX can't run at all (firebox
--check-gpu says no), or Firebox didn't start even in safe mode. Each told with a plain notice; "Try Firebox again"
(hearth-your-desktop firebox retry) forgets the counts without writing a setting. Weaker graphics get the light blur.
The session runs for real with stand-ins (test_kwin_session.py's), and broken Fireboxes."""
import sys
sys.dont_write_bytecode = True
import os
import pathlib
import shutil
import subprocess
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from test_kwin_session import Base  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parents[3]
SESSION = ROOT / 'hosts/linux/session/nimbus-session'
SHELL = ROOT / 'hosts/linux/desktop/shell'

# `firebox --check-gpu`, as the real one answers on a PC whose graphics can run SceneFX
CHECK_OK = ('case "$1" in --check-gpu) echo "[render/fx_renderer/fx_renderer.c:476] GL renderer: AMD Radeon 780M (radeonsi)" >&2; '
            'echo "firebox-check: ok"; exit 0;; esac\n')


def fb(body, check=CHECK_OK):
    return '#!/bin/sh\n' + check + body


WORKS = fb('''{ echo "args=$*"; echo "pid=$$ desktop_pid=$HEARTH_DESKTOP_PID wm=$HEARTH_WM light=$FIREBOX_LIGHT_AUTO safe=$FIREBOX_SAFE"; } >> "$HOME/fb-ran"
: > "$XDG_RUNTIME_DIR/hearth-shell-up"
sleep 3
exit 0
''')
BROKEN = fb('echo "args=$* safe=$FIREBOX_SAFE" >> "$HOME/fb-ran"\necho "ERROR: no GLES2 here" >&2\nexit 1\n')
# its effects can't start, but it runs in safe mode (FIREBOX_SAFE=1)
EFFECTS_BROKEN = fb('''echo "safe=$FIREBOX_SAFE" >> "$HOME/fb-ran"
[ "$FIREBOX_SAFE" = 1 ] || { echo "ERROR: blur shaders failed" >&2; exit 1; }
: > "$XDG_RUNTIME_DIR/hearth-shell-up"
sleep 3
exit 0
''')
# the owner's NVIDIA PC, Dec 12, 2026: up, then ended cleanly three seconds later; its log's last error line was a
# deprecation. Now Firebox says why it stops, and a deprecation is a warning, never "why".
DEPRECATION_THEN_STOP = fb('''echo x >> "$HOME/fb-ran"
echo "00:00:00.010 [ERROR] [src/config/rcxml.c:1400] <windowSwitcher allWorkspaces=\\"\\" /> is deprecated. Use <action name=\\"NextWindow\\" workspace=\\"\\"> instead." >&2
: > "$XDG_RUNTIME_DIR/hearth-shell-up"
sleep 1
echo "00:00:03.000 [ERROR] [src/main.c:340] firebox: stopping: it was asked to stop (SIGTERM: a sign-out, a switch to Game Mode, or \\`labwc --exit\\`)" >&2
exit 0
''')
# up, then quits cleanly at once (the owner's NVIDIA PC, Dec 12, 2026: code 0 three seconds after Mantel was up)
UP_THEN_QUITS = fb('echo x >> "$HOME/fb-ran"\n: > "$XDG_RUNTIME_DIR/hearth-shell-up"\nsleep 1\necho "wlr: the GPU went away" >&2\nexit 0\n')
NO_SHELL = fb('echo "args=$*" >> "$HOME/fb-ran"\nexec sleep 60\n')
# up, then stops by itself after a while (past FIREBOX_EARLY_SECS), every time
CRASHES = fb('echo x >> "$HOME/fb-ran"\n: > "$XDG_RUNTIME_DIR/hearth-shell-up"\nsleep 3\necho "ERROR: lost the GPU" >&2\nexit 134\n')
# crashes the first time only, then runs until the person signs out
CRASHES_ONCE = fb('''echo x >> "$HOME/fb-ran"
: > "$XDG_RUNTIME_DIR/hearth-shell-up"
sleep 3
[ "$(wc -l < "$HOME/fb-ran")" -ge 2 ] && exit 0
exit 134
''')
CANT = ('case "$1" in --check-gpu) echo "[render/fx_renderer/fx_renderer.c:494] GL_EXT_unpack_subimage not supported" >&2; '
        'echo "firebox-check: no: this graphics driver can\'t run SceneFX (GLES2 with effects)"; exit 1;; esac\n')
SOFTWARE = ('case "$1" in --check-gpu) echo "GL renderer: llvmpipe (LLVM 19.1.7, 256 bits)" >&2; echo "firebox-check: ok"; '
            'exit 0;; esac\n')
ON = 'NIMBUS_START_MODE=desktop\nHEARTH_FIREBOX=on\n'
OFF = 'NIMBUS_START_MODE=desktop\nHEARTH_FIREBOX=off\n'
DEFAULT = 'NIMBUS_START_MODE=desktop\n'


class Firebox(Base):
    def setUp(self):
        super().setUp()
        # This suite's own Firebox notices: nothing told yet (Base marks "missing" as told for the other suites).
        try:
            os.remove(os.path.join(self.state, 'firebox-told'))
        except OSError:
            pass
        # A PC whose graphics has a render node and no battery (a desktop PC with an AMD card).
        self.sys = os.path.join(self.tmp, 'sys')
        self.card('card0', '0x1002', '0x15bf')
        os.makedirs(os.path.join(self.sys, 'class/drm/renderD128'))
        os.makedirs(os.path.join(self.sys, 'class/power_supply'))

    def card(self, name, vendor, device):
        d = os.path.join(self.sys, 'class/drm', name, 'device')
        os.makedirs(d, exist_ok=True)
        for k, v in (('vendor', vendor), ('device', device)):
            with open(os.path.join(d, k), 'w') as f:
                f.write(v + '\n')

    def battery(self):
        d = os.path.join(self.sys, 'class/power_supply/BAT0')
        os.makedirs(d)
        for k, v in (('type', 'Battery'), ('scope', 'System')):
            with open(os.path.join(d, k), 'w') as f:
                f.write(v + '\n')

    def env(self, **kw):
        e = super().env(**kw)
        e.setdefault('FIREBOX_UP_SECS', '3')
        e.setdefault('FIREBOX_EARLY_SECS', '2')
        e.setdefault('FIREBOX_CRASH_WINDOW', '300')
        e.setdefault('FIREBOX_BIN', os.path.join(self.bin, 'firebox'))
        e.setdefault('FIREBOX_SYS', self.sys)
        e.setdefault('HEARTH_PART_TOOL', os.path.join(self.tmp, 'no-part-tool'))
        return e

    def fallback(self):
        p = os.path.join(self.run_dir, 'firebox-fallback')
        return open(p).read().split(' ', 1)[0] if os.path.exists(p) else ''

    def same_conf(self, conf):
        self.assertEqual(pathlib.Path(self.conf).read_text(), conf, 'the session never writes the setting (red flag 9)')

    def safe_runs(self):
        return [l for l in self.lines('fb-ran') if 'safe=1' in l]

    # ---- the default

    def test_firebox_by_default_and_the_file_is_never_written(self):
        self.write_bin('firebox', WORKS)
        r, log = self.session(DEFAULT)
        self.assertIn('desktop mode: Mantel on Firebox (Liquid Glass behind windows)', log)
        self.assertIn('firebox: Mantel up after', log)
        self.assertEqual(self.lines('labwc-ran'), [], log)
        ran = '\n'.join(self.lines('fb-ran'))
        self.assertIn('args=-C %s/desktop/labwc' % self.share, ran)
        self.assertIn('wm=firebox', ran)
        self.assertIn('safe=0', ran, 'its effects on')
        pid = [l for l in self.lines('fb-ran') if l.startswith('pid=')][0].split()
        self.assertEqual(pid[0][4:], pid[1][len('desktop_pid='):], 'HEARTH_DESKTOP_PID is Firebox itself')
        self.assertEqual(self.fails(), '')
        self.assertEqual(self.notice(), [])
        self.assertEqual(self.fallback(), '')
        self.assertEqual(open(os.path.join(self.run_dir, 'firebox-mode')).read().strip(), 'full')
        self.same_conf(DEFAULT)
        st = self.helper('status')
        self.assertEqual((st['firebox'], st['fireboxPref'], st['fireboxHere'], st['fireboxPaused']), (True, 'default', True, False))
        self.assertEqual(pathlib.Path(self.conf).read_text(), DEFAULT, 'reading the status writes nothing')

    def test_the_old_off_setting_no_longer_applies_is_told_once_and_never_rewritten(self):
        # The owner, Dec 18, 2026: no "labwc vs Firebox" choice; the old saved value just becomes irrelevant, with
        # nothing flipped silently (red flag 9): left in the file, and the person told once.
        self.write_bin('firebox', WORKS)
        r, log = self.session(OFF)
        self.assertIn('the old "Use Firebox: off" setting no longer applies', log)
        self.assertIn('desktop mode: Mantel on Firebox (Liquid Glass behind windows)', log)
        self.assertEqual(self.lines('labwc-ran'), [])
        self.assertEqual(self.notice(), ['firebox', 'setting'])
        n = self.helper('notice')
        self.assertIn("Firebox is now Hearth's compositor", n['title'])
        self.same_conf(OFF)
        r, log = self.session(OFF)
        self.assertNotIn('no longer applies', log, 'told once')
        self.same_conf(OFF)
        st = self.helper('status')
        self.assertEqual((st['firebox'], st['fireboxPref']), (True, 'off'))

    # ---- the safe start

    def test_missing_opens_the_last_resort_says_why_once_and_writes_nothing(self):
        r, log = self.session(DEFAULT, FIREBOX_BIN=os.path.join(self.bin, 'no-firebox-here'))
        self.assertIn("Firebox isn't installed; stock labwc (the emergency fallback)", log)
        self.assertIn('desktop mode: Mantel on labwc', log)
        self.assertTrue(self.lines('labwc-ran'))
        self.assertEqual(self.notice(), ['firebox', 'missing'])
        self.assertEqual(self.helper('status')['fireboxFallback']['kind'], 'missing')
        n = self.helper('notice')
        self.assertIn("isn't on this PC yet", n['title'])
        self.assertIn('emergency fallback', n['sub'])
        self.assertNotIn('labwc', n['title'] + n['sub'], 'the person reads Firebox, never labwc (Dec 18, 2026)')
        os.remove(os.path.join(self.run_dir, 'firebox-missing-told'))
        r, log = self.session(DEFAULT, FIREBOX_BIN=os.path.join(self.bin, 'no-firebox-here'))
        self.assertEqual(self.helper('notice'), {})
        self.same_conf(DEFAULT)

    def test_effects_that_dont_start_give_firebox_in_safe_mode(self):
        self.write_bin('firebox', EFFECTS_BROKEN)
        r, log = self.session(DEFAULT)
        self.assertIn("desktop: Firebox's effects didn't start; Firebox in safe mode", log)
        self.assertIn('desktop mode: Mantel on Firebox in safe mode (effects off', log)
        self.assertEqual(self.lines('labwc-ran'), [], 'never the last resort when safe mode works')
        self.assertEqual(self.lines('fb-ran'), ['safe=0', 'safe=1'])
        self.assertEqual(self.fallback(), 'failed')
        self.assertEqual(open(os.path.join(self.run_dir, 'firebox-mode')).read().strip(), 'safe')
        self.assertEqual(self.notice(), ['firebox', 'failed'])
        n = self.helper('notice')
        self.assertEqual(n['title'], 'Firebox is in safe mode')
        self.assertIn('blur shaders failed', n['sub'])                    # why, from its own log
        self.assertIn('wallpaper', n['sub'])
        self.assertNotIn('labwc', n['title'] + n['sub'])
        # the same sign-in: safe mode straight away
        r, log = self.session(DEFAULT)
        self.assertIn("Firebox's effects didn't start earlier this sign-in: Firebox in safe mode", log)
        self.assertEqual(self.lines('fb-ran')[-1], 'safe=1')
        self.same_conf(DEFAULT)

    def test_not_even_safe_mode_opens_the_last_resort_counts_and_twice_stays_until_try_again(self):
        self.write_bin('firebox', BROKEN)
        r, log = self.session(DEFAULT)
        self.assertIn('firebox ended before Mantel came up (code 1)', log)
        self.assertIn("Firebox didn't start even in safe mode; stock labwc (the emergency fallback) for this sign-in", log)
        self.assertIn('desktop mode: Mantel on labwc', log)
        self.assertEqual(len(self.lines('fb-ran')), 2, log)
        self.assertEqual(len(self.safe_runs()), 1)
        self.assertEqual(len(self.lines('labwc-ran')), 1, log)
        self.assertEqual(self.notice(), ['firebox', 'lastresort'])
        st = self.helper('status')
        self.assertEqual((st['fireboxFails'], st['fireboxSafeFails']), (1, 1))
        self.assertEqual(st['fireboxFallback']['kind'], 'lastresort')
        n = self.helper('notice')
        self.assertIn('emergency fallback', n['title'])
        self.assertIn('no GLES2 here', n['sub'])
        self.assertNotIn('labwc', n['title'] + n['sub'])
        # the same sign-in: the last resort straight away
        r, log = self.session(DEFAULT)
        self.assertIn("Firebox didn't start even in safe mode earlier this sign-in", log)
        self.assertEqual(len(self.lines('fb-ran')), 2)
        # a new sign-in: fails again (both) → twice → the last resort until Try Firebox again
        for f in ('firebox-failed', 'firebox-safe-failed'):
            os.remove(os.path.join(self.run_dir, f))
        r, log = self.session(DEFAULT)
        self.assertEqual(len(self.lines('fb-ran')), 4, log)
        for f in ('firebox-failed', 'firebox-safe-failed'):
            os.remove(os.path.join(self.run_dir, f))
        r, log = self.session(DEFAULT)
        self.assertIn("Firebox didn't start even in safe mode twice in a row; stock labwc until you choose Try Firebox again", log)
        self.assertEqual(len(self.lines('fb-ran')), 4, log)
        self.assertTrue(self.helper('status')['fireboxPaused'])
        self.same_conf(DEFAULT)
        # Try Firebox again: the counts start over, and no setting is written.
        st = self.helper('firebox', 'retry')
        self.assertEqual((st['fireboxFails'], st['fireboxSafeFails'], st['fireboxPaused']), (0, 0, False))
        self.same_conf(DEFAULT)
        self.write_bin('firebox', WORKS)
        r, log = self.session(DEFAULT)
        self.assertIn('desktop mode: Mantel on Firebox (Liquid Glass behind windows)', log)

    def test_firebox_own_lines_reach_the_session_log(self):
        # Send logs on a 1.18.0 image has session.log, not firebox.log: a failed start copies Firebox's own lines in.
        self.write_bin('firebox', BROKEN)
        r, log = self.session(DEFAULT)
        self.assertIn('firebox| ERROR: no GLES2 here', log)
        for f in ('firebox-failed', 'firebox-safe-failed'):
            os.remove(os.path.join(self.run_dir, f))
        self.write_bin('firebox', UP_THEN_QUITS)
        r, log = self.session(DEFAULT)
        self.assertTrue('firebox ended right after starting (code 0)' in log or 'firebox ended before Mantel came up (code 0)' in log, log)
        self.assertIn('firebox| wlr: the GPU went away', log)
        self.assertNotIn('firebox| ERROR: no GLES2 here', log.split('Mantel on Firebox')[-1], 'only this start')
        self.same_conf(DEFAULT)

    def test_why_it_stopped_is_its_own_word_never_a_deprecation(self):
        # The owner's NVIDIA PC, Dec 12, 2026: firebox-why said the allWorkspaces deprecation, which was only a warning.
        self.write_bin('firebox', DEPRECATION_THEN_STOP)
        r, log = self.session(DEFAULT)
        why = open(os.path.join(self.state, 'firebox-why')).read()
        self.assertIn('firebox: stopping: it was asked to stop (SIGTERM', why)
        self.assertNotIn('deprecated', why)

    def test_try_again_in_the_same_sign_in(self):
        self.write_bin('firebox', BROKEN)
        self.session(DEFAULT)
        self.helper('firebox', 'retry')
        self.write_bin('firebox', WORKS)
        r, log = self.session(DEFAULT)                                     # Desktop Mode started again
        self.assertIn('desktop mode: Mantel on Firebox (Liquid Glass behind windows)', log)
        self.assertEqual(self.fallback(), '', 'on Firebox now: no reason left behind')

    def test_mantel_never_up_ends_it_tries_safe_mode_then_the_last_resort(self):
        self.write_bin('firebox', NO_SHELL)
        r, log = self.session(DEFAULT)
        self.assertEqual(log.count("firebox: Mantel didn't say it's up after 3s; ending it"), 2, log)
        self.assertIn('desktop mode: Mantel on labwc', log)
        self.assertEqual(self.notice(), ['firebox', 'lastresort'])

    def test_one_crash_starts_firebox_again(self):
        self.write_bin('firebox', CRASHES_ONCE)
        r, log = self.session(DEFAULT)
        self.assertIn('firebox crashed after', log)
        self.assertIn('starting it again', log)
        self.assertEqual(len(self.lines('fb-ran')), 2, log)
        self.assertEqual(self.lines('labwc-ran'), [], log)
        self.assertEqual(self.notice(), ['firebox', 'restarted'])
        self.assertIn('stopped and started again', self.helper('notice')['title'])
        self.assertEqual(self.fails(), '')
        self.same_conf(DEFAULT)

    def test_a_crash_loop_goes_to_safe_mode_then_the_last_resort_and_never_ends_the_sign_in(self):
        self.write_bin('firebox', CRASHES)
        r, log = self.session(DEFAULT)
        self.assertIn('Firebox crashed twice within 5 minutes; Firebox in safe mode for the rest of this sign-in', log)
        self.assertIn('desktop mode: Mantel on Firebox in safe mode', log)
        self.assertEqual(len(self.lines('fb-ran')), 4, log)                 # twice with its effects, twice without
        self.assertIn('desktop mode: Mantel on labwc', log)
        self.assertTrue(self.lines('labwc-ran'), log)
        self.assertEqual(self.fallback(), 'lastresort')
        titles = [n['title'] for n in self.helper('status')['notices']]
        self.assertIn('Desktop Mode is on its emergency fallback', titles)
        self.same_conf(DEFAULT)

    def test_crashes_far_apart_each_start_it_again(self):
        self.write_bin('firebox', CRASHES_ONCE)
        with open(os.path.join(self.run_dir, 'firebox-crashes'), 'w') as f:
            f.write('1000\n')                                              # a crash long ago in this sign-in
        r, log = self.session(DEFAULT)
        self.assertIn('starting it again', log)
        self.assertEqual(self.lines('labwc-ran'), [], log)

    # ---- graphics

    def test_graphics_that_cant_run_scenefx_at_all_open_the_last_resort_told_once_never_counted(self):
        self.write_bin('firebox', fb('echo ran >> "$HOME/fb-ran"\n', check=CANT))
        r, log = self.session(DEFAULT)
        self.assertIn("Firebox can't run on this graphics at all (this graphics driver can't run SceneFX (GLES2 with effects)); stock labwc (the emergency fallback)", log)
        self.assertEqual(self.lines('fb-ran'), [], 'only its check ran')
        self.assertTrue(self.lines('labwc-ran'))
        self.assertEqual(self.notice(), ['firebox', 'nogl'])
        self.assertEqual(self.helper('status')['fireboxFallback']['kind'], 'nogl')
        n = self.helper('notice')
        self.assertIn("can't run Firebox at all", n['sub'])
        self.assertIn("can't run SceneFX", n['sub'])
        self.assertEqual(self.fails(), '')
        r, log = self.session(DEFAULT)                                     # told once
        self.assertEqual(self.helper('notice'), {})
        self.same_conf(DEFAULT)

    def test_a_check_that_hangs_gives_safe_mode(self):
        self.write_bin('timeout', '#!/bin/sh\nexit 124\n')
        self.write_bin('firebox', WORKS)
        r, log = self.session(DEFAULT)
        self.assertIn("the graphics check didn't answer in 10 seconds", log)
        self.assertIn('desktop mode: Mantel on Firebox in safe mode', log)
        self.assertEqual(self.lines('labwc-ran'), [])

    def test_only_software_drawing_gives_safe_mode(self):
        self.write_bin('firebox', WORKS.replace(CHECK_OK, SOFTWARE))
        r, log = self.session(DEFAULT)
        self.assertIn('only software drawing (llvmpipe', log)
        self.assertEqual(self.notice(), ['firebox', 'software'])
        self.assertEqual(len(self.safe_runs()), 1, self.lines('fb-ran'))
        self.assertEqual(self.lines('labwc-ran'), [])
        # CI's pictures run it on purpose with Mesa's software drawing
        r, log = self.session(DEFAULT, FIREBOX_ALLOW_SOFTWARE='1')
        self.assertIn('desktop mode: Mantel on Firebox (Liquid Glass behind windows)', log)

    def test_an_old_nvidia_driver_gives_safe_mode(self):
        os.makedirs(os.path.join(self.sys, 'module/nvidia'))
        with open(os.path.join(self.sys, 'module/nvidia/version'), 'w') as f:
            f.write('470.256.02\n')
        self.write_bin('firebox', WORKS)
        r, log = self.session(DEFAULT)
        self.assertIn('the Nvidia driver (470.256.02) is older than 535', log)
        self.assertEqual(self.notice(), ['firebox', 'gpu'])
        self.assertEqual(len(self.safe_runs()), 1)
        self.assertEqual(self.helper('notice')['title'], 'Firebox is in safe mode')
        with open(os.path.join(self.sys, 'module/nvidia/version'), 'w') as f:
            f.write('580.95.05\n')
        r, log = self.session(DEFAULT)
        self.assertIn('desktop mode: Mantel on Firebox (Liquid Glass behind windows)', log)

    def test_no_render_node_gives_safe_mode(self):
        if os.path.isdir('/dev/dri') and any(n.startswith('renderD') for n in os.listdir('/dev/dri')):
            self.skipTest('this machine has a real render node')
        os.rmdir(os.path.join(self.sys, 'class/drm/renderD128'))
        self.write_bin('firebox', WORKS)
        r, log = self.session(DEFAULT)
        self.assertIn('no graphics driver is running (no render node)', log)
        self.assertEqual(self.notice(), ['firebox', 'software'])
        self.assertEqual(len(self.safe_runs()), 1)

    def test_a_firebox_from_before_the_check_still_starts(self):
        old = 'case "$1" in --check-gpu) echo "Usage: labwc [options...]"; exit 0;; esac\n'
        self.write_bin('firebox', WORKS.replace(CHECK_OK, old))
        r, log = self.session(DEFAULT)
        self.assertIn('desktop mode: Mantel on Firebox', log)

    # ---- performance: the light blur on weaker graphics (red flag 19)

    def test_a_desktop_pc_gets_the_full_blur(self):
        self.write_bin('firebox', WORKS)
        self.session(DEFAULT)
        self.assertIn('light=0', '\n'.join(self.lines('fb-ran')))
        self.assertEqual(self.helper('status')['fireboxLight'], {'light': False, 'why': ''})

    def test_a_laptop_or_handheld_gets_the_light_blur(self):
        self.battery()
        self.write_bin('firebox', WORKS)
        r, log = self.session(DEFAULT)
        self.assertIn('light=1', '\n'.join(self.lines('fb-ran')))
        self.assertIn('weaker graphics (battery)', log)
        self.assertEqual(self.helper('status')['fireboxLight'], {'light': True, 'why': 'battery'})

    def test_intel_graphics_gets_the_light_blur_but_arc_doesnt(self):
        shutil.rmtree(os.path.join(self.sys, 'class/drm/card0'))
        self.card('card0', '0x8086', '0x46d0')                             # an i3-N305's UHD graphics
        self.write_bin('firebox', WORKS)
        self.session(DEFAULT)
        self.assertIn('light=1', self.lines('fb-ran')[-1])
        self.card('card1', '0x8086', '0x56a0')                             # an Arc A770 next to it
        self.session(DEFAULT)
        self.assertIn('light=0', self.lines('fb-ran')[-1])

    # ---- safe graphics

    def test_safe_graphics_gives_firebox_in_safe_mode(self):
        self.write_bin('firebox', WORKS)
        open(os.path.join(self.tmp, 'safe'), 'w').close()
        r, log = self.session(DEFAULT)
        self.assertIn('safe graphics this time: Firebox in safe mode', log)
        self.assertEqual(len(self.safe_runs()), 1, self.lines('fb-ran'))
        self.assertEqual(self.fallback(), 'safe')

    def test_it_comes_with_the_session_part_next_to_it(self):
        # The Hearth Store's Session part carries Firebox next to its nimbus-session: that copy finds it there.
        part = os.path.join(self.tmp, 'parts', 'hearth-session', '1.18.9')
        os.makedirs(part)
        shutil.copy(SESSION, os.path.join(part, 'nimbus-session'))
        with open(os.path.join(part, 'firebox'), 'w') as f:
            f.write(WORKS)
        os.chmod(os.path.join(part, 'firebox'), 0o755)
        with open(self.conf, 'w') as f:
            f.write(DEFAULT)
        env = self.env()
        env.pop('FIREBOX_BIN')
        subprocess.run(['sh', os.path.join(part, 'nimbus-session')], env=env, capture_output=True, text=True, timeout=90)
        log = pathlib.Path(self.home, '.local/share/nimbus/session.log').read_text()
        self.assertIn('desktop mode: Mantel on Firebox', log)
        self.assertTrue(self.lines('fb-ran'), log)
        # the built-in session (no Firebox next to it, none in the image): the last resort, and "not on this PC yet"
        r, log = self.session(DEFAULT, FIREBOX_BIN='')
        self.assertIn("Firebox isn't installed; stock labwc (the emergency fallback)", log)
        # the next image keeps it at /usr/bin/firebox (docs/FIREBOX-IMAGE.md)
        self.assertIn('"$here/firebox" /usr/bin/firebox /usr/libexec/hearth/firebox', SESSION.read_text())

    # ---- no switch

    def test_there_is_no_switch_and_retry_writes_nothing(self):
        text = 'NIMBUS_START_MODE=desktop\nHEARTH_MANTEL=mantel\n'
        with open(self.conf, 'w') as f:
            f.write(text)
        st = self.helper('status')
        self.assertEqual((st['firebox'], st['fireboxPref']), (True, 'default'))
        self.helper('firebox', 'retry')
        self.assertEqual(pathlib.Path(self.conf).read_text(), text, 'Try Firebox again writes no setting')
        for v in ('off', 'on'):
            r = subprocess.run([sys.executable, str(SHELL / 'hearth-your-desktop'), 'firebox', v], env=self.env(), capture_output=True, text=True, timeout=30)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn("no \"Use Firebox\" switch", r.stdout)
            self.assertEqual(pathlib.Path(self.conf).read_text(), text, 'nothing written')


class FireboxSettings(unittest.TestCase):
    """Both Settings apps: no "Use Firebox" switch (Firebox is THE compositor, Dec 18, 2026), Firebox's live state
    (full, safe mode or the emergency fallback, and why), Try Firebox again and Set up sign-in… wherever it fell back
    (no dead end), Firebox's own section under Hearth (red flag 24), and "labwc" only in its credits."""

    def test_mantels_settings(self):
        glass = (SHELL / 'SetGlass.qml').read_text()
        self.assertNotIn('title: "Use Firebox"', glass)
        self.assertNotIn('"firebox", v ? "on" : "off"', glass)
        status = (SHELL / 'FireboxStatus.qml').read_text()
        for want in ('"firebox", "retry"', 'wmNow', 'fireboxMode', 'Set up sign-in…', '"--show", "signin"', 'safe mode'):
            self.assertIn(want, status)
        page = (SHELL / 'SetFirebox.qml').read_text()
        for want in ('FireboxStatus', 'Blur quality', 'fireboxQuality', 'GPL', 'Based on labwc'):
            self.assertIn(want, page)
        self.assertNotIn('title: "Use Firebox"', page)
        pages = (SHELL / 'settings-pages.js').read_text()
        self.assertIn('{ id: "firebox", icon: "desktops", label: "Firebox", landing: "firebox", group: "hearth" }', pages)
        self.assertIn('file: "SetFirebox.qml", cat: "firebox"', pages)
        notice = (SHELL / 'DesktopNotice.qml').read_text()
        self.assertIn('Try Firebox again', notice)
        self.assertIn('"firebox", "retry"', notice)
        self.assertNotIn('Stay on labwc', notice)
        # the words people read: Firebox, never labwc (the credits row aside)
        import re
        for f in ('SetGlass.qml', 'FireboxStatus.qml', 'FireboxWatch.qml', 'DesktopNotice.qml', 'SetYourDesktop.qml'):
            for s in re.findall(r'(?:sub|title|label|body): *"([^"]*)"', (SHELL / f).read_text()):
                self.assertNotIn('labwc', s, '%s: %s' % (f, s))

    def test_rust_settings(self):
        src = ROOT / 'hosts/hearth-ui/apps/settings/src'
        self.assertIn('("firebox", "Firebox", "firebox")', (src / 'pages_list.rs').read_text())
        fbr = (src / 'cats/firebox.rs').read_text()
        for want in ('"retry"', 'Blur quality', 'fireboxQuality', 'GPL', 'wmNow', 'fireboxMode', 'Set up sign-in…'):
            self.assertIn(want, fbr)
        self.assertNotIn('"Use Firebox",', fbr)
        looks = (src / 'cats/pers/looks.rs').read_text()
        self.assertNotIn('"Use Firebox"', looks.replace('no "Use Firebox" switch', ''))
        self.assertNotIn('stock labwc', looks)

    def test_mantel_hands_the_blur_and_quality_to_firebox_and_solid_glass_turns_it_off(self):
        link = (SHELL / 'FireboxLink.qml').read_text()
        self.assertIn('Theme.glassOff', link)                              # Solid glass on battery, Reduce see-through
        self.assertIn('quality=', link)
        self.assertIn('HEARTH_DESKTOP_PID', link)                          # reloaded through Firebox's own process
        self.assertIn('fireboxQuality', (SHELL / 'Settings.qml').read_text())

    def test_safe_mode_glass_is_the_wallpaper_style(self):
        # The owner, Dec 18, 2026: in Firebox's safe mode the glass falls back to the wallpaper style.
        ds = (SHELL / 'DeskState.qml').read_text()
        self.assertIn('readonly property bool fireboxSafe: fireboxAny && Quickshell.env("FIREBOX_SAFE") === "1"', ds)
        self.assertIn('readonly property bool firebox: fireboxAny && !fireboxSafe', ds)
        self.assertIn('fn firebox_safe()', (ROOT / 'hosts/hearth-ui/src/theme.rs').read_text())


class SeeThrough(unittest.TestCase):
    """The owner, Dec 12, 2026: "need the full see-through like liquid glass lol, so one app can see the other app
    behind it, and in Settings a setting that lets you change the blur amount". On Firebox every Mantel surface and
    every Hearth app window shows the real windows behind it, blurred by Firebox; the Blur and See through settings
    drive it live; on stock labwc it's the wallpaper-only glass, and the Glass page says so."""

    def test_every_mantel_surface_asks_firebox_for_the_blur(self):
        for f in ('Islands.qml', 'Launcher.qml', 'QuickAccess.qml', 'PowerMenu.qml', 'Notifications.qml', 'Dock.qml',
                  'ActivitySwitcher.qml', 'SettingsApp.qml'):
            self.assertIn('source: "FireboxBlur.qml"', (SHELL / f).read_text(), f)
        theme = (SHELL / 'Theme.qml').read_text()
        self.assertIn('readonly property bool seeThrough: glassy && !glassOff && DeskState.firebox', theme)
        self.assertIn('Settings.glassClear', theme)                         # See through
        for f in ('Notifications.qml', 'Dock.qml', 'ActivitySwitcher.qml', 'SettingsApp.qml'):
            self.assertIn('Theme.seeThrough', (SHELL / f).read_text(), f)
        self.assertIn('Theme.seeThrough ? Qt.rgba(Theme.bg.r, Theme.bg.g, Theme.bg.b, Theme.seeAlpha) : Theme.bg', (SHELL / 'SettingsApp.qml').read_text())

    def test_hearths_apps_open_see_through_on_firebox(self):
        ui = ROOT / 'hosts/hearth-ui/src'
        theme = (ui / 'theme.rs').read_text()
        self.assertIn('pub fn see_through_alpha', theme)
        self.assertIn('firebox.pid', theme)                                 # checked live, not assumed
        self.assertIn('"reduceSeeThrough"', theme)
        self.assertIn('"glassBattery"', theme)
        app = (ui / 'app.rs').read_text()
        self.assertIn('transparent: see,', app)
        self.assertIn('HEARTH_SOFTBUFFER_ALPHA', app)
        fx = (ROOT / 'hosts/firebox/src/background-effect.c').read_text()
        self.assertIn('background_effect_auto(struct wlr_surface *surface, const char *app_id)', fx)
        self.assertIn('if (pixman_region32_not_empty(&surface->opaque_region)) {', fx)   # never a GTK window's shadow
        self.assertIn('es->auto_alpha = st == 1;', fx)   # kept while wlroots has let go of the committed buffer
        self.assertIn('background_effect_auto(view->surface, view->app_id);', (ROOT / 'hosts/firebox/src/xdg.c').read_text())

    def test_blur_and_see_through_on_the_glass_page_and_the_fallback_said(self):
        glass = (SHELL / 'SetGlass.qml').read_text()
        self.assertIn('title: "Blur"', glass)
        self.assertIn('title: "See through"', glass)
        self.assertIn("Firebox's effects are off right now", glass)
        looks = (ROOT / 'hosts/hearth-ui/apps/settings/src/cats/pers/looks.rs').read_text()
        self.assertIn('"See through"', looks)
        self.assertIn("Firebox's effects are off right now", looks)
        # the Blur reaches Firebox at once (no sign-out): written to firebox.conf and Firebox told to read it again
        link = (SHELL / 'FireboxLink.qml').read_text()
        self.assertIn('Settings.glassBlur', link)
        self.assertIn('kill -HUP "$HEARTH_DESKTOP_PID"', link)

    def test_pictures_of_one_app_over_another(self):
        wf = (ROOT / '.github/workflows/firebox.yml').read_text()
        self.assertIn('for b in 15 50 90; do', wf)
        self.assertIn('foot --app-id=hearth-glass-demo -o colors.alpha=0.45', wf)


class FireboxShips(unittest.TestCase):
    def test_the_session_part_carries_firebox_and_its_source(self):
        qu = (ROOT / '.github/workflows/quick-update.yml').read_text()
        sess = qu[qu.index('elif [ "$APP" = hearth-session ]'):qu.index('elif [ "$APP" = hearth-gamma ]')]
        self.assertIn('.github/scripts/firebox-build.sh /src /out/fb', sess)
        self.assertIn('install -m755 /tmp/out/fb/firebox /tmp/part/firebox', sess)
        self.assertIn('hosts/firebox/LICENSE /tmp/part/firebox-LICENSE', sess)   # GPL: its license and source go with it
        self.assertIn('firebox-SOURCE.txt', sess)
        # Firebox is the default now: a session without it is never sent (it would put everyone on the fallback)
        self.assertIn("Firebox didn't build: this session isn't sent", sess)
        # never an app of its own in the Store, never in the image (red flag 15)
        self.assertNotIn('firebox', (ROOT / 'os-bases/peppermint/build.sh').read_text().lower())
        self.assertNotIn('"firebox"', (ROOT / 'os/system_files/usr/share/hearth/store/catalog.json').read_text())
        # labwc's credits and license stay
        self.assertIn('GNU GENERAL PUBLIC LICENSE', (ROOT / 'hosts/firebox/LICENSE').read_text())
        self.assertIn('Firebox is based on [labwc]', (ROOT / 'hosts/firebox/README.md').read_text())

    def test_firebox_checks_the_graphics_and_has_a_light_blur(self):
        main = (ROOT / 'hosts/firebox/src/main.c').read_text()
        self.assertIn('{"check-gpu", no_argument, NULL, \'G\'}', main)
        self.assertIn('firebox-check: ok', main)
        fx = (ROOT / 'hosts/firebox/src/background-effect.c').read_text()
        self.assertIn('FIREBOX_LIGHT_AUTO', fx)
        self.assertIn('quality = %15[a-z]', fx)
        self.assertIn('// SPDX-License-Identifier: GPL-2.0-only', fx)


if __name__ == '__main__':
    unittest.main()

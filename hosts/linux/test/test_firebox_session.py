"""Mantel on Firebox (hosts/firebox, Hearth's compositor based on labwc: Liquid Glass behind windows). The owner, Dec 12,
2026: "the goal is to move away from labwc and have the default our version Firebox". Firebox by default: no
HEARTH_FIREBOX line (or "on") is Firebox, and only "off" (written only by hearth-your-desktop, when the person turns it
off) is stock labwc; the session never writes the setting. Safe start, stock labwc whenever: it's missing, the
graphics can't run it (firebox --check-gpu fails, only a software renderer, no render node, an Nvidia driver that's
too old), it ends right away or Mantel never comes up (counted; twice in a row → labwc until Try Firebox again), or
it crashes twice within a few minutes (one crash on its own: Firebox again). Each told with a plain notice; "Try
Firebox again" (hearth-your-desktop firebox retry) forgets the count without writing the setting. Weaker graphics (a
battery, or Intel graphics that isn't Arc) get the light blur. The session runs for real with stand-ins
(test_kwin_session.py's), and broken Fireboxes."""
import sys
sys.dont_write_bytecode = True
import json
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


WORKS = fb('''{ echo "args=$*"; echo "pid=$$ desktop_pid=$HEARTH_DESKTOP_PID wm=$HEARTH_WM light=$FIREBOX_LIGHT_AUTO"; } >> "$HOME/fb-ran"
: > "$XDG_RUNTIME_DIR/hearth-shell-up"
sleep 3
exit 0
''')
BROKEN = fb('echo "args=$*" >> "$HOME/fb-ran"\necho "ERROR: no GLES2 here" >&2\nexit 1\n')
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

    # ---- the default

    def test_firebox_by_default_and_the_file_is_never_written(self):
        self.write_bin('firebox', WORKS)
        r, log = self.session(DEFAULT)
        self.assertIn('desktop mode: Mantel on Firebox (Liquid Glass behind windows; the default)', log)
        self.assertIn('firebox: Mantel up after', log)
        self.assertEqual(self.lines('labwc-ran'), [], log)
        ran = '\n'.join(self.lines('fb-ran'))
        self.assertIn('args=-C %s/desktop/labwc' % self.share, ran)
        self.assertIn('wm=firebox', ran)
        pid = [l for l in self.lines('fb-ran') if l.startswith('pid=')][0].split()
        self.assertEqual(pid[0][4:], pid[1][len('desktop_pid='):], 'HEARTH_DESKTOP_PID is Firebox itself')
        self.assertEqual(self.fails(), '')
        self.assertEqual(self.notice(), [])
        self.assertEqual(self.fallback(), '')
        self.same_conf(DEFAULT)
        st = self.helper('status')
        self.assertEqual((st['firebox'], st['fireboxPref'], st['fireboxHere'], st['fireboxPaused']), (True, 'default', True, False))
        self.assertEqual(pathlib.Path(self.conf).read_text(), DEFAULT, 'reading the status writes nothing')

    def test_turned_on_is_firebox_too(self):
        self.write_bin('firebox', WORKS)
        r, log = self.session(ON)
        self.assertIn('desktop mode: Mantel on Firebox (Liquid Glass behind windows)', log)
        self.assertNotIn('the default', log)
        self.same_conf(ON)

    def test_turned_off_is_respected_and_never_flipped(self):
        self.write_bin('firebox', WORKS)
        for _ in range(2):
            r, log = self.session(OFF)
            self.assertIn('desktop: Firebox is off (you turned it off); labwc', log)
            self.assertIn('desktop mode: Mantel on labwc', log)
            self.assertEqual(self.lines('fb-ran'), [], 'not even its graphics check')
            self.assertEqual(self.notice(), [])
            self.same_conf(OFF)
        self.assertEqual(self.fallback(), 'off')
        st = self.helper('status')
        self.assertEqual((st['firebox'], st['fireboxPref']), (False, 'off'))
        self.assertEqual(st['fireboxFallback']['kind'], 'off')
        # an "off" written with quotes or export is still off
        r, log = self.session('NIMBUS_START_MODE=desktop\nexport HEARTH_FIREBOX="off"\n')
        self.assertIn('you turned it off', log)

    # ---- the safety net

    def test_missing_opens_labwc_says_why_once_and_writes_nothing(self):
        r, log = self.session(DEFAULT, FIREBOX_BIN=os.path.join(self.bin, 'no-firebox-here'))
        self.assertIn("Firebox isn't installed; labwc instead", log)
        self.assertIn('desktop mode: Mantel on labwc', log)
        self.assertTrue(self.lines('labwc-ran'))
        self.assertEqual(self.notice(), ['firebox', 'missing'])
        self.assertEqual(self.helper('status')['fireboxFallback']['kind'], 'missing')
        n = self.helper('notice')
        self.assertIn("isn't on this PC yet", n['title'])
        self.assertNotIn('You turned on', n['sub'])                         # the person never did: it's the default
        self.assertIn('stock labwc, the safe fallback', n['sub'])
        # another sign-in: not told again
        os.remove(os.path.join(self.run_dir, 'firebox-missing-told'))
        r, log = self.session(DEFAULT, FIREBOX_BIN=os.path.join(self.bin, 'no-firebox-here'))
        self.assertEqual(self.helper('notice'), {})
        self.same_conf(DEFAULT)

    def test_a_broken_firebox_opens_labwc_counts_and_twice_stays_on_labwc_until_try_again(self):
        self.write_bin('firebox', BROKEN)
        r, log = self.session(DEFAULT)
        self.assertIn('firebox ended before Mantel came up (code 1)', log)
        self.assertIn("desktop: Firebox didn't start; labwc for this sign-in", log)
        self.assertIn('desktop mode: Mantel on labwc', log)
        self.assertEqual(len(self.lines('labwc-ran')), 1, log)
        self.assertEqual(self.notice(), ['firebox', 'failed'])
        self.assertEqual(self.fails(), 'firebox 1\n')
        self.assertEqual(self.helper('status')['fireboxFallback']['kind'], 'failed')
        n = self.helper('notice')
        self.assertIn("Firebox couldn't start", n['title'])
        self.assertIn('no GLES2 here', n['sub'])                           # why, from its own log
        self.assertIn("settings weren't changed", n['sub'])
        # The same sign-in: labwc straight away, and still says why.
        r, log = self.session(DEFAULT)
        self.assertIn("Firebox didn't start earlier this sign-in, labwc instead", log)
        self.assertEqual(len(self.lines('fb-ran')), 1)
        self.assertEqual(self.fallback(), 'failed')
        # A new sign-in: tried again, fails again → twice → labwc until Try Firebox again.
        os.remove(os.path.join(self.run_dir, 'firebox-failed'))
        r, log = self.session(DEFAULT)
        self.assertIn("Firebox didn't start twice in a row", log)
        self.assertEqual(self.notice(), ['firebox', 'twice'])
        self.assertTrue(self.helper('status')['fireboxPaused'])
        os.remove(os.path.join(self.run_dir, 'firebox-failed'))
        r, log = self.session(DEFAULT)
        self.assertEqual(len(self.lines('fb-ran')), 2, log)
        self.assertIn('desktop mode: Mantel on labwc', log)
        self.assertEqual(self.fallback(), 'twice')
        self.same_conf(DEFAULT)
        # Try Firebox again: the count starts over, and the setting is still not written.
        st = self.helper('firebox', 'retry')
        self.assertEqual((st['firebox'], st['fireboxPref'], st['fireboxFails'], st['fireboxPaused']), (True, 'default', 0, False))
        self.same_conf(DEFAULT)
        self.write_bin('firebox', WORKS)
        r, log = self.session(DEFAULT)
        self.assertIn('desktop mode: Mantel on Firebox', log)

    def test_firebox_own_lines_reach_the_session_log(self):
        # Send logs on a 1.18.0 image has session.log, not firebox.log: a failed start copies Firebox's own lines in.
        self.write_bin('firebox', BROKEN)
        r, log = self.session(DEFAULT)
        self.assertIn('firebox| ERROR: no GLES2 here', log)
        os.remove(os.path.join(self.run_dir, 'firebox-failed'))
        self.write_bin('firebox', UP_THEN_QUITS)
        r, log = self.session(DEFAULT)
        # On a busy machine the quit can land before the session saw Mantel up; both are failed starts and both copy
        # Firebox's own lines (what this test is about).
        self.assertTrue('firebox ended right after starting (code 0)' in log or 'firebox ended before Mantel came up (code 0)' in log, log)
        self.assertIn('firebox| wlr: the GPU went away', log)
        self.assertNotIn('firebox| ERROR: no GLES2 here', log.split('Mantel on Firebox')[-1], 'only this start')
        self.same_conf(DEFAULT)

    def test_try_again_in_the_same_sign_in(self):
        self.write_bin('firebox', BROKEN)
        self.session(DEFAULT)
        self.helper('firebox', 'retry')
        self.write_bin('firebox', WORKS)
        r, log = self.session(DEFAULT)                                     # Desktop Mode started again
        self.assertIn('desktop mode: Mantel on Firebox', log)
        self.assertEqual(self.fallback(), '', 'on Firebox now: no reason left behind')

    def test_mantel_never_up_ends_it_and_opens_labwc(self):
        self.write_bin('firebox', NO_SHELL)
        r, log = self.session(DEFAULT)
        self.assertIn("firebox: Mantel didn't say it's up after 3s; ending it", log)
        self.assertIn('desktop mode: Mantel on labwc', log)
        self.assertEqual(self.notice(), ['firebox', 'failed'])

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

    def test_a_crash_loop_opens_labwc_and_never_ends_the_sign_in(self):
        self.write_bin('firebox', CRASHES)
        r, log = self.session(DEFAULT)
        self.assertIn('firebox crashed after', log)
        self.assertIn('firebox crashed again after', log)
        self.assertIn('Firebox crashed twice within 5 minutes; labwc for the rest of this sign-in', log)
        self.assertEqual(len(self.lines('fb-ran')), 2, log)
        self.assertIn('desktop mode: Mantel on labwc', log)
        self.assertTrue(self.lines('labwc-ran'), log)
        self.assertEqual(self.fallback(), 'crashed')
        notes = open(os.path.join(self.state, 'desktop-notice')).read()
        self.assertIn('firebox crashed', notes)
        titles = [n['title'] for n in self.helper('status')['notices']]
        self.assertIn('Firebox stopped twice', titles)
        self.same_conf(DEFAULT)

    def test_crashes_far_apart_each_start_it_again(self):
        self.write_bin('firebox', CRASHES_ONCE)
        with open(os.path.join(self.run_dir, 'firebox-crashes'), 'w') as f:
            f.write('1000\n')                                              # a crash long ago in this sign-in
        r, log = self.session(DEFAULT)
        self.assertIn('starting it again', log)
        self.assertEqual(self.lines('labwc-ran'), [], log)

    # ---- graphics that can't run it

    def test_graphics_that_cant_run_scenefx_opens_labwc_told_once_never_counted(self):
        self.write_bin('firebox', fb('echo ran >> "$HOME/fb-ran"\n', check=CANT))
        r, log = self.session(DEFAULT)
        self.assertIn("Firebox can't run on this graphics (this graphics driver can't run SceneFX (GLES2 with effects)); labwc instead", log)
        self.assertEqual(self.lines('fb-ran'), [], 'only its check ran')
        self.assertTrue(self.lines('labwc-ran'))
        self.assertEqual(self.notice(), ['firebox', 'gpu'])
        self.assertEqual(self.helper('status')['fireboxFallback']['kind'], 'gpu')
        n = self.helper('notice')
        self.assertIn("graphics can't run Firebox", n['sub'])
        self.assertIn("can't run SceneFX", n['sub'])
        self.assertEqual(self.fails(), '')
        r, log = self.session(DEFAULT)                                     # told once
        self.assertEqual(self.helper('notice'), {})
        self.same_conf(DEFAULT)

    def test_a_check_that_hangs_is_cut_off(self):
        # timeout's own answer when the check runs out of time: 124
        self.write_bin('timeout', '#!/bin/sh\nexit 124\n')
        self.write_bin('firebox', WORKS)
        r, log = self.session(DEFAULT)
        self.assertIn("the graphics check didn't answer in 10 seconds", log)
        self.assertIn('desktop mode: Mantel on labwc', log)

    def test_only_software_drawing_opens_labwc(self):
        self.write_bin('firebox', fb('echo ran >> "$HOME/fb-ran"\n: > "$XDG_RUNTIME_DIR/hearth-shell-up"\nsleep 3\n', check=SOFTWARE))
        r, log = self.session(DEFAULT)
        self.assertIn('only software drawing (llvmpipe', log)
        self.assertEqual(self.notice(), ['firebox', 'software'])
        self.assertEqual(self.lines('fb-ran'), [])
        # CI's pictures run it on purpose with Mesa's software drawing
        r, log = self.session(DEFAULT, FIREBOX_ALLOW_SOFTWARE='1')
        self.assertIn('desktop mode: Mantel on Firebox', log)

    def test_an_old_nvidia_driver_opens_labwc(self):
        os.makedirs(os.path.join(self.sys, 'module/nvidia'))
        with open(os.path.join(self.sys, 'module/nvidia/version'), 'w') as f:
            f.write('470.256.02\n')
        self.write_bin('firebox', WORKS)
        r, log = self.session(DEFAULT)
        self.assertIn('the Nvidia driver (470.256.02) is older than 535', log)
        self.assertEqual(self.notice(), ['firebox', 'gpu'])
        self.assertEqual(self.lines('fb-ran'), [])
        with open(os.path.join(self.sys, 'module/nvidia/version'), 'w') as f:
            f.write('580.95.05\n')
        r, log = self.session(DEFAULT)
        self.assertIn('desktop mode: Mantel on Firebox', log)

    def test_no_render_node_opens_labwc(self):
        if os.path.isdir('/dev/dri') and any(n.startswith('renderD') for n in os.listdir('/dev/dri')):
            self.skipTest('this machine has a real render node')
        os.rmdir(os.path.join(self.sys, 'class/drm/renderD128'))
        self.write_bin('firebox', WORKS)
        r, log = self.session(DEFAULT)
        self.assertIn('no graphics driver is running (no render node)', log)
        self.assertEqual(self.notice(), ['firebox', 'software'])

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

    # ---- never

    def test_safe_graphics_and_a_second_seat_never_use_it(self):
        self.write_bin('firebox', WORKS)
        open(os.path.join(self.tmp, 'safe'), 'w').close()
        r, log = self.session(DEFAULT)
        self.assertIn('safe graphics this time, labwc instead of Firebox', log)
        self.assertEqual(self.lines('fb-ran'), [])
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
        # the built-in session (no Firebox next to it, none in the image): labwc, and "not on this PC yet" once
        r, log = self.session(DEFAULT, FIREBOX_BIN='')
        self.assertIn("Firebox isn't installed; labwc instead", log)

    def test_a_store_session_that_waits_for_set_up_is_said(self):
        """An HP Chromebook, Dec 24, 2026: Session 1.18.14 got from the Store, never used, and nothing said why."""
        part = os.path.join(self.tmp, 'parts', 'hearth-session', '1.18.14', 'nimbus-session')
        tool, old, new, done, proc = (os.path.join(self.tmp, n) for n in ('tool', 'old', 'new', 'helper-in', 'proc'))
        with open(tool, 'w') as f:
            f.write('#!/bin/sh\necho %s\n' % part)
        os.chmod(tool, 0o755)
        pathlib.Path(old).write_text('#!/bin/sh\n')
        pathlib.Path(new).write_text('#!/bin/sh\nsession_part "$@"\n')
        os.makedirs(os.path.join(proc, '7'))
        pathlib.Path(proc, '7/comm').write_text('nimbus-session\n')
        pathlib.Path(proc, '7/cmdline').write_bytes(b'/bin/sh\0/usr/bin/nimbus-session\0')
        fb = os.path.join(self.run_dir, 'firebox-fallback')
        if os.path.exists(fb):
            os.remove(fb)

        def says(**kw):
            e = {'HEARTH_PART_TOOL': tool, 'HEARTH_BUILTIN_SESSION': old, 'HEARTH_SIGNIN_HELPER': done, 'HEARTH_PROC': proc, **kw}
            e = self.env(**e)
            r = subprocess.run([sys.executable, str(SHELL / 'hearth-your-desktop'), 'status'], env=e, capture_output=True, text=True, timeout=30)
            return json.loads(r.stdout)['sessionSetup']
        self.assertEqual(says(), 'setup')
        self.assertEqual(says(HEARTH_PART_TOOL='/none'), 'get')
        self.assertEqual(says(HEARTH_PART_TOOL='/none', HEARTH_BUILTIN_FIREBOX='/bin/sh'), '', 'Firebox is built in: nothing to get')
        self.assertEqual(says(HEARTH_BUILTIN_SESSION=new), '', 'that one starts the Store\'s by itself')
        self.assertEqual(says(HEARTH_SESSION_FROM_STORE='1'), '')
        pathlib.Path(done).write_text('')
        self.assertEqual(says(), '', 'set up')
        os.remove(done)
        pathlib.Path(proc, '7/cmdline').write_bytes(b'/bin/sh\0' + part.encode() + b'\0')
        self.assertEqual(says(), '', 'the Store\'s Session is what runs')

    # ---- the switch

    def test_the_switch_writes_only_its_line_and_retry_writes_nothing(self):
        text = 'NIMBUS_START_MODE=desktop\nHEARTH_MANTEL=mantel\n'
        with open(self.conf, 'w') as f:
            f.write(text)
        st = self.helper('status')
        self.assertEqual((st['firebox'], st['fireboxPref']), (True, 'default'))
        self.assertEqual(pathlib.Path(self.conf).read_text(), text, 'reading it writes nothing')
        self.helper('firebox', 'retry')
        self.assertEqual(pathlib.Path(self.conf).read_text(), text, 'Try Firebox again writes no setting')
        st = self.helper('firebox', 'off')
        self.assertFalse(st['firebox'])
        t = pathlib.Path(self.conf).read_text()
        self.assertIn('HEARTH_FIREBOX=off', t)
        self.assertIn('NIMBUS_START_MODE=desktop', t)
        self.assertIn('HEARTH_MANTEL=mantel', t)
        st = self.helper('firebox', 'on')
        self.assertEqual((st['firebox'], st['fireboxPref']), (True, 'on'))
        self.assertIn('HEARTH_FIREBOX=on', pathlib.Path(self.conf).read_text())


class FireboxSettings(unittest.TestCase):
    """Both Settings apps: Use Firebox on by default (shown from the helper's live status), stock labwc named as the
    safe fallback, Try Firebox again wherever it fell back (no dead end), and Firebox's own section under Hearth (red
    flag 24) with its live state."""

    def test_mantels_settings(self):
        glass = (SHELL / 'SetGlass.qml').read_text()
        self.assertIn('title: "Use Firebox"', glass)
        self.assertIn('stock labwc', glass)
        status = (SHELL / 'FireboxStatus.qml').read_text()
        self.assertIn('"firebox", "retry"', status)
        self.assertIn('wmNow', status)                                     # live: what Desktop Mode is on right now
        self.assertIn('"--show", "signin"', status)                        # Set up sign-in… opens the Store's question
        watch = (SHELL / 'FireboxWatch.qml').read_text()                    # and the notice a moment after signing in
        self.assertIn('setup === "setup"', watch)
        self.assertIn('"--show", "signin"', watch)
        page = (SHELL / 'SetFirebox.qml').read_text()
        for want in ('FireboxStatus', 'Blur quality', 'fireboxQuality', 'GPL', 'labwc'):
            self.assertIn(want, page)
        pages = (SHELL / 'settings-pages.js').read_text()
        self.assertIn('file: "SetFirebox.qml", cat: "pers"', pages)     # with Windows & desktops (settings-rework)
        notice = (SHELL / 'DesktopNotice.qml').read_text()
        self.assertIn('Try Firebox again', notice)
        self.assertIn('"firebox", "retry"', notice)

    def test_rust_settings(self):
        src = ROOT / 'hosts/hearth-ui/apps/settings/src'
        self.assertRegex((src / 'pages_list.rs').read_text(), r'Page \{ id: "firebox", cat: "pers", [^\n]*parent: "windows"')
        fbr = (src / 'cats/firebox.rs').read_text()
        for want in ('"retry"', 'Blur quality', 'fireboxQuality', 'stock labwc', 'GPL', 'wmNow'):
            self.assertIn(want, fbr)
        looks = (src / 'cats/pers/looks.rs').read_text()
        self.assertIn('"Use Firebox"', looks)
        self.assertIn('stock labwc', looks)

    def test_mantel_hands_the_blur_and_quality_to_firebox_and_solid_glass_turns_it_off(self):
        link = (SHELL / 'FireboxLink.qml').read_text()
        self.assertIn('Theme.glassOff', link)                              # Solid glass on battery, Reduce see-through
        self.assertIn('quality=', link)
        self.assertIn('HEARTH_DESKTOP_PID', link)                          # reloaded through Firebox's own process
        self.assertIn('fireboxQuality', (SHELL / 'Settings.qml').read_text())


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

    def test_blur_and_see_through_on_the_glass_page_and_the_labwc_fallback_said(self):
        glass = (SHELL / 'SetGlass.qml').read_text()
        self.assertIn('title: "Blur"', glass)
        self.assertIn('title: "See through"', glass)
        self.assertIn("Mantel isn't on Firebox right now", glass)
        looks = (ROOT / 'hosts/hearth-ui/apps/settings/src/cats/pers/looks.rs').read_text()
        self.assertIn('"See through"', looks)
        self.assertIn("Mantel isn't on Firebox right now", looks)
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

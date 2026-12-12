"""Mantel on Firebox (hosts/firebox, Hearth's compositor based on labwc: Liquid Glass behind windows). The owner, Dec 12,
2026: "it actually needs to be like liquid glass, should be able to see stuff behind it like other apps". Never by
default: only with "Use Firebox" on (session.conf HEARTH_FIREBOX=on, Settings › Personalization › Glass, through
hearth-your-desktop). Safe start: missing, ending right away, Mantel never up or a crash → stock labwc for that sign-in,
a notice once and a count; twice in a row → labwc until it's turned on again. The session runs for real with stand-ins
(test_kwin_session.py's), and a deliberately broken Firebox."""
import sys
sys.dont_write_bytecode = True
import os
import pathlib
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from test_kwin_session import Base  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parents[3]
SESSION = ROOT / 'hosts/linux/session/nimbus-session'

WORKS = '''#!/bin/sh
{ echo "args=$*"; echo "pid=$$ desktop_pid=$HEARTH_DESKTOP_PID wm=$HEARTH_WM"; } >> "$HOME/fb-ran"
: > "$XDG_RUNTIME_DIR/hearth-shell-up"
sleep 3
exit 0
'''
BROKEN = '#!/bin/sh\necho "args=$*" >> "$HOME/fb-ran"\necho "ERROR: no GLES2 here" >&2\nexit 1\n'
NO_SHELL = '#!/bin/sh\necho "args=$*" >> "$HOME/fb-ran"\nexec sleep 60\n'
ON = 'NIMBUS_START_MODE=desktop\nHEARTH_FIREBOX=on\n'


class Firebox(Base):
    def env(self, **kw):
        e = super().env(**kw)
        e.setdefault('FIREBOX_UP_SECS', '3')
        e.setdefault('FIREBOX_EARLY_SECS', '2')
        e.setdefault('FIREBOX_BIN', os.path.join(self.bin, 'firebox'))
        e.setdefault('HEARTH_PART_TOOL', os.path.join(self.tmp, 'no-part-tool'))
        return e

    def test_off_by_default_nothing_changes(self):
        self.write_bin('firebox', WORKS)
        r, log = self.session()
        self.assertIn('desktop mode: Mantel on labwc', log)
        self.assertEqual(self.lines('fb-ran'), [], log)
        self.assertNotIn('Firebox', log)
        st = self.helper('status')
        self.assertEqual((st['firebox'], st['fireboxHere'], st['fireboxPaused']), (False, True, False))

    def test_on_runs_firebox_with_labwcs_folder(self):
        self.write_bin('firebox', WORKS)
        r, log = self.session(ON)
        self.assertIn('desktop mode: Mantel on Firebox', log)
        self.assertIn('firebox: Mantel up after', log)
        self.assertEqual(self.lines('labwc-ran'), [], log)
        ran = '\n'.join(self.lines('fb-ran'))
        self.assertIn('args=-C %s/desktop/labwc' % self.share, ran)
        self.assertIn('wm=firebox', ran)
        pid = [l for l in self.lines('fb-ran') if l.startswith('pid=')][0].split()
        self.assertEqual(pid[0][4:], pid[1][len('desktop_pid='):], 'HEARTH_DESKTOP_PID is Firebox itself')
        self.assertEqual(self.fails(), '')
        self.assertEqual(self.notice(), [])
        self.assertEqual(pathlib.Path(self.conf).read_text(), ON)       # never rewritten by the session

    def test_missing_opens_labwc_and_says_why_once(self):
        r, log = self.session(ON, FIREBOX_BIN=os.path.join(self.bin, 'no-firebox-here'))
        self.assertIn("Firebox isn't installed; labwc instead", log)
        self.assertIn('desktop mode: Mantel on labwc', log)
        self.assertTrue(self.lines('labwc-ran'))
        self.assertEqual(self.notice(), ['firebox', 'missing'])
        self.assertIn("isn't on this PC yet", self.helper('notice')['title'])

    def test_a_broken_firebox_opens_labwc_counts_and_twice_stays_on_labwc(self):
        self.write_bin('firebox', BROKEN)
        r, log = self.session(ON)
        self.assertIn('firebox ended before Mantel came up (code 1)', log)
        self.assertIn("desktop: Firebox didn't start; labwc for this sign-in", log)
        self.assertIn('desktop mode: Mantel on labwc', log)
        self.assertEqual(len(self.lines('labwc-ran')), 1, log)
        self.assertEqual(self.notice(), ['firebox', 'failed'])
        self.assertEqual(self.fails(), 'firebox 1\n')
        n = self.helper('notice')
        self.assertIn("Firebox couldn't start", n['title'])
        self.assertIn('no GLES2 here', n['sub'])                           # why, from its own log
        # The same sign-in: labwc straight away.
        r, log = self.session(ON)
        self.assertIn("Firebox didn't start earlier this sign-in, labwc instead", log)
        self.assertEqual(len(self.lines('fb-ran')), 1)
        # A new sign-in: tried again, fails again → twice → labwc until it's turned on again.
        os.remove(os.path.join(self.run_dir, 'firebox-failed'))
        r, log = self.session(ON)
        self.assertIn("Firebox didn't start twice in a row", log)
        self.assertEqual(self.notice(), ['firebox', 'twice'])
        self.assertTrue(self.helper('status')['fireboxPaused'])
        os.remove(os.path.join(self.run_dir, 'firebox-failed'))
        r, log = self.session(ON)
        self.assertEqual(len(self.lines('fb-ran')), 2, log)
        self.assertIn('desktop mode: Mantel on labwc', log)
        # Turned on again in Settings: the count starts over.
        st = self.helper('firebox', 'on')
        self.assertEqual((st['firebox'], st['fireboxFails'], st['fireboxPaused']), (True, 0, False))

    def test_mantel_never_up_ends_it_and_opens_labwc(self):
        self.write_bin('firebox', NO_SHELL)
        r, log = self.session(ON)
        self.assertIn("firebox: Mantel didn't say it's up after 3s; ending it", log)
        self.assertIn('desktop mode: Mantel on labwc', log)
        self.assertEqual(self.notice(), ['firebox', 'failed'])

    def test_a_crash_after_starting_opens_labwc_never_ends_the_sign_in(self):
        self.write_bin('firebox', '#!/bin/sh\necho x >> "$HOME/fb-ran"\n: > "$XDG_RUNTIME_DIR/hearth-shell-up"\nsleep 4\nexit 134\n')
        r, log = self.session(ON)
        self.assertIn('firebox crashed after', log)
        self.assertIn('desktop mode: Mantel on labwc', log)
        self.assertTrue(self.lines('labwc-ran'), log)

    def test_safe_graphics_and_a_second_seat_never_use_it(self):
        self.write_bin('firebox', WORKS)
        open(os.path.join(self.tmp, 'safe'), 'w').close()
        r, log = self.session(ON)
        self.assertIn('safe graphics this time, labwc instead of Firebox', log)
        self.assertEqual(self.lines('fb-ran'), [])

    def test_it_comes_with_the_session_part_next_to_it(self):
        # The Hearth Store's Session part carries Firebox next to its nimbus-session: that copy finds it there.
        import shutil, subprocess
        part = os.path.join(self.tmp, 'parts', 'hearth-session', '1.18.9')
        os.makedirs(part)
        shutil.copy(SESSION, os.path.join(part, 'nimbus-session'))
        with open(os.path.join(part, 'firebox'), 'w') as f:
            f.write(WORKS)
        os.chmod(os.path.join(part, 'firebox'), 0o755)
        with open(self.conf, 'w') as f:
            f.write(ON)
        env = self.env()
        env.pop('FIREBOX_BIN')
        subprocess.run(['sh', os.path.join(part, 'nimbus-session')], env=env, capture_output=True, text=True, timeout=90)
        log = pathlib.Path(self.home, '.local/share/nimbus/session.log').read_text()
        self.assertIn('desktop mode: Mantel on Firebox', log)
        self.assertTrue(self.lines('fb-ran'), log)
        # the built-in session (no Firebox next to it, none in the image): labwc, and "not on this PC yet" once
        r, log = self.session(ON, FIREBOX_BIN='')
        self.assertIn("Firebox isn't installed; labwc instead", log)

    def test_the_switch_writes_only_its_line(self):
        with open(self.conf, 'w') as f:
            f.write('NIMBUS_START_MODE=desktop\nHEARTH_MANTEL=mantel\n')
        st = self.helper('firebox', 'on')
        self.assertTrue(st['firebox'])
        text = pathlib.Path(self.conf).read_text()
        self.assertIn('HEARTH_FIREBOX=on', text)
        self.assertIn('NIMBUS_START_MODE=desktop', text)
        self.assertIn('HEARTH_MANTEL=mantel', text)
        st = self.helper('firebox', 'off')
        self.assertFalse(st['firebox'])
        self.assertIn('HEARTH_FIREBOX=off', pathlib.Path(self.conf).read_text())


class FireboxShips(unittest.TestCase):
    def test_the_session_part_carries_firebox_and_its_source(self):
        qu = (ROOT / '.github/workflows/quick-update.yml').read_text()
        sess = qu[qu.index('elif [ "$APP" = hearth-session ]'):qu.index('elif [ "$APP" = hearth-gamma ]')]
        self.assertIn('.github/scripts/firebox-build.sh /src /out/fb', sess)
        self.assertIn('install -m755 /tmp/out/fb/firebox /tmp/part/firebox', sess)
        self.assertIn('hosts/firebox/LICENSE /tmp/part/firebox-LICENSE', sess)   # GPL: its license and source go with it
        self.assertIn('firebox-SOURCE.txt', sess)
        # never an app of its own in the Store, never in the image (red flag 15)
        self.assertNotIn('firebox', (ROOT / 'os-bases/peppermint/build.sh').read_text().lower())
        self.assertNotIn('"firebox"', (ROOT / 'os/system_files/usr/share/hearth/store/catalog.json').read_text())
        # labwc's credits and license stay
        self.assertIn('GNU GENERAL PUBLIC LICENSE', (ROOT / 'hosts/firebox/LICENSE').read_text())
        self.assertIn('Firebox is based on [labwc]', (ROOT / 'hosts/firebox/README.md').read_text())


if __name__ == '__main__':
    unittest.main()

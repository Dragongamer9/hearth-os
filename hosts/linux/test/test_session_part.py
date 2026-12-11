"""The session from the Hearth Store (nimbus-session's "session part" block, the owner, Nov 29: "Add a store part"): the
built-in session hands over to the Store's copy only when hearth-part allows it, on trial, and takes over again for good
when a copy never got a mode up (red flag 2: this file starts every mode). Runs the block for real between its marks."""
import os, pathlib, re, shutil, subprocess, tempfile, unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SESSION = ROOT / 'hosts/linux/session/nimbus-session'
QUICK = ROOT / '.github/workflows/quick-update.yml'


def block():
    text = SESSION.read_text()
    m = re.search(r'^# >>> session part\n(.*?)^# <<< session part\n', text, re.S | re.M)
    assert m, 'the session part block'
    return m.group(1)


class SessionPart(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix='hearth-session-part-')
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.calls = os.path.join(self.tmp, 'calls')
        self.tool = os.path.join(self.tmp, 'hearth-part')
        with open(self.tool, 'w') as f:
            f.write('#!/bin/sh\necho "$*" >>%s\nif [ "$1" = path ]; then if [ -n "$FAKE_PART" ]; then echo "$FAKE_PART"; else echo "$3"; fi; fi\n' % self.calls)
        os.chmod(self.tool, 0o755)
        self.copy = os.path.join(self.tmp, 'store-session')
        with open(self.copy, 'w') as f:
            f.write('#!/bin/sh\necho "store from_store=$HEARTH_SESSION_FROM_STORE builtin=$HEARTH_SESSION_BUILTIN args=$*"\n')
        self.script = os.path.join(self.tmp, 'nimbus-session')
        with open(self.script, 'w') as f:
            f.write('#!/bin/sh\nLOG=%s/log\nlog() { echo "$*" >>"$LOG"; }\n%s\nsession_part "$@"\necho builtin\n'
                    '[ "${1:-}" = ok ] && session_part_ok\nexit 0\n' % (self.tmp, block()))
        self.trial = os.path.join(self.tmp, 'state', 'hearth', 'session-trial')

    def run_it(self, *args, **env):
        e = {'PATH': '/usr/bin:/bin', 'HOME': self.tmp, 'XDG_STATE_HOME': os.path.join(self.tmp, 'state'),
             'HEARTH_PART_TOOL': self.tool, 'HEARTH_SAFE_GRAPHICS': os.path.join(self.tmp, 'no-safe'),
             'HEARTH_SESSION_BUILTIN_FLAG': os.path.join(self.tmp, 'no-flag'), 'HEARTH_SESSION_UID': '1000'}
        e.update(env)
        return subprocess.run(['sh', self.script, *args], env=e, capture_output=True, text=True, timeout=30).stdout

    def called(self):
        return open(self.calls).read().splitlines() if os.path.exists(self.calls) else []

    def test_no_copy_means_the_built_in_session(self):
        self.assertEqual(self.run_it().strip(), 'builtin')
        self.assertFalse(os.path.exists(self.trial))

    def test_the_stores_copy_runs_on_trial(self):
        out = self.run_it('--x', FAKE_PART=self.copy)
        self.assertIn('store from_store=1 builtin=%s args=--x' % self.script, out)
        self.assertNotIn('builtin\n', out)
        self.assertEqual(open(self.trial).read().strip(), self.copy)

    def test_a_copy_that_never_got_a_mode_up_is_never_used_again(self):
        self.run_it(FAKE_PART=self.copy)
        self.assertTrue(os.path.exists(self.trial), 'no mode came up: still on trial')
        out = self.run_it(FAKE_PART=self.copy)
        self.assertEqual(out.strip(), 'builtin')
        self.assertEqual([c for c in self.called() if c.startswith('failed')], ['failed hearth-session'] * 2,
                         'twice: hearth-part keeps the built-in one until the Store has another version')
        self.assertFalse(os.path.exists(self.trial))
        self.assertIn('never got a mode up', open(os.path.join(self.tmp, 'log')).read())

    def test_a_copy_that_doesnt_read_isnt_started(self):
        with open(self.copy, 'w') as f:
            f.write('#!/bin/sh\nif then fi (\n')
        self.assertEqual(self.run_it(FAKE_PART=self.copy).strip(), 'builtin')
        self.assertEqual(len([c for c in self.called() if c.startswith('failed')]), 2)
        with open(self.copy, 'w') as f:
            f.write('#!/usr/bin/python3\nprint(1)\n')
        self.assertEqual(self.run_it(FAKE_PART=self.copy).strip(), 'builtin', 'only a /bin/sh session')

    def test_safe_start_uses_the_built_in_session(self):
        flag = os.path.join(self.tmp, 'safe')
        open(flag, 'w').close()
        self.assertEqual(self.run_it(FAKE_PART=self.copy, HEARTH_SAFE_GRAPHICS=flag).strip(), 'builtin')
        self.assertEqual(self.called(), [], 'not even asked')

    def test_a_missing_tool_or_a_missing_copy_is_the_built_in_session(self):
        self.assertEqual(self.run_it(FAKE_PART=self.copy, HEARTH_PART_TOOL='/nope').strip(), 'builtin')
        self.assertEqual(self.run_it(FAKE_PART=os.path.join(self.tmp, 'gone')).strip(), 'builtin')

    def test_never_as_root(self):
        self.assertEqual(self.run_it(FAKE_PART=self.copy, HEARTH_SESSION_UID='0').strip(), 'builtin')

    def test_the_stores_copy_doesnt_hand_over_again(self):
        self.assertEqual(self.run_it(FAKE_PART=self.copy, HEARTH_SESSION_FROM_STORE='1').strip(), 'builtin')

    def test_a_mode_up_ends_the_trial(self):
        os.makedirs(os.path.dirname(self.trial))
        open(self.trial, 'w').write(self.copy + '\n')
        out = self.run_it('ok', HEARTH_SESSION_FROM_STORE='1')
        self.assertIn('builtin', out)
        self.assertFalse(os.path.exists(self.trial))
        self.assertIn('ok hearth-session', self.called())

    def test_every_mode_ends_the_trial_when_it_is_up(self):
        text = SESSION.read_text()
        self.assertIn('running after $(( $(date +%s) - t0 ))s"', text)
        # bug hunt #100: working only once the mode has stayed up 20 s (40 half-second checks), checked again then
        self.assertIn('[ $((i - upat)) -ge 40 ]', text)
        self.assertIn('then session_part_ok; else log "$1 mode: ended within 20 s of starting"', text)
        self.assertNotIn('s"; session_part_ok', text)
        self.assertIn("desktop) want='quickshell|hearth-mantel'", text, 'Mantel in Rust counts as Desktop Mode up')
        self.assertTrue(re.search(r'^session_part "\$@"$', text, re.M))
        # the block runs before anything else (before the session bus, which can start this file again)
        self.assertLess(text.index('session_part "$@"'), text.index('ensure_session_bus "$@"'))

    def test_the_store_ships_it_main_and_test(self):
        q = QUICK.read_text()
        opts = re.search(r"options: \[([^\]]*)\]", q, re.S).group(1)
        self.assertIn('hearth-session', opts)
        self.assertIn('elif [ "$APP" = hearth-session ]', q)
        self.assertIn('"hearth-session": "Session (Game Mode and Desktop Mode)"', q)
        self.assertIn("options: [main, test]", q)


if __name__ == '__main__':
    unittest.main()

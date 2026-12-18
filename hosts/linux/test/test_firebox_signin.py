"""chris-hearth, Dec 18, 2026: Firebox never started. The login screen runs the session built into Hearth OS, which has no
Firebox; the Store's Session (with Firebox) is used at sign-in only once sign-in is set up for it (Store › Session › Set
up sign-in: hearth-signin-bootstrap / hearth-admin signin-session), and it wasn't. The notice said "sign out and back
in", which can't help then, and hearth-firebox-told said "untried" instead of the real state.

Now: `hearth-your-desktop status` says live whether sign-in is set up ("signin": needed, setUp, fromStore, canSetUp,
the installer's refusal), Mantel's notice (FireboxWatch.qml) says the built-in session is in use and offers one button,
Set up sign-in…, which runs the Store's own Set up sign-in (`hearth-store-app --signin-setup`, the same signin_change)
and then says to sign out and back in once; "sign out and back in" alone only when sign-in is set up. After a Session
update the Store offers Set up sign-in whenever it's needed, saying the update and Firebox take effect only then."""
import sys
sys.dont_write_bytecode = True
import json
import os
import pathlib
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
HELPER = SHELL / 'hearth-your-desktop'
STORE = ROOT / 'hosts/hearth-ui/apps/store/src'


class SigninState(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix='hearth-signin-')
        self.root = os.path.join(self.tmp, 'root')
        self.run_dir = os.path.join(self.tmp, 'run')
        self.home = os.path.join(self.tmp, 'home')
        for d in (self.root, self.run_dir, self.home):
            os.makedirs(d)
        self.write('usr/bin/nimbus-session', '#!/bin/sh\n# the image session from before the Store hand-over\nexec labwc\n')
        self.sleeper = subprocess.Popen(['sleep', '60'])

    def tearDown(self):
        self.sleeper.kill()
        self.sleeper.wait()

    def write(self, rel, text):
        p = os.path.join(self.root, rel)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, 'w') as f:
            f.write(text)

    def status(self, **env):
        e = {'HOME': self.home, 'XDG_RUNTIME_DIR': self.run_dir, 'PATH': '/usr/bin:/bin', 'HEARTH_SIGNIN_ROOT': self.root,
             'HEARTH_PART_TOOL': os.path.join(self.tmp, 'no-part-tool'), 'XDG_STATE_HOME': os.path.join(self.home, 'state')}
        e.update(env)
        r = subprocess.run([sys.executable, str(HELPER), 'status'], env=e, capture_output=True, text=True, timeout=30)
        self.assertEqual(r.returncode, 0, r.stderr)
        return json.loads(r.stdout.strip().splitlines()[-1])

    def test_chris_hearth_the_built_in_session_with_sign_in_not_set_up(self):
        # Desktop Mode on the fallback compositor, started by the image's session: no firebox-fallback, not from the Store
        st = self.status(HEARTH_WM='labwc', HEARTH_DESKTOP_PID=str(self.sleeper.pid))
        self.assertEqual(st['wmNow'], 'labwc')
        self.assertEqual(st['fireboxMode'], 'labwc')
        self.assertIsNone(st['fireboxFallback'])
        si = st['signin']
        self.assertEqual((si['needed'], si['setUp'], si['fromStore'], si['builtinUsesStore']), (True, False, False, False))
        self.assertFalse(si['canSetUp'], 'no installer and no Store copy of the Session here')
        self.write('usr/libexec/nimbus/hearth-signin-setup.py', '# the installer built into newer images\n')
        self.assertTrue(self.status()['signin']['canSetUp'])

    def test_the_installers_refusal_is_shown_in_its_words(self):
        self.write('var/lib/hearth/signin/status.json', json.dumps({'state': 'refused', 'message': 'A later SDDM drop-in takes priority: zzzzzz.conf'}))
        si = self.status()['signin']
        self.assertEqual((si['state'], si['message']), ('refused', 'A later SDDM drop-in takes priority: zzzzzz.conf'))

    def test_set_up_is_read_live_from_the_files(self):
        self.write('etc/sddm.conf.d/zzzzz-hearth-signin.conf', '[Autologin]\nSession=hearth-signin.desktop\n')
        self.assertFalse(self.status()['signin']['setUp'], 'the selection alone, without the helper, is not set up')
        self.write('usr/local/libexec/hearth/hearth-signin-setup.py', '# installed\n')
        si = self.status()['signin']
        self.assertEqual((si['setUp'], si['needed']), (True, False))
        self.assertTrue(self.status(HEARTH_SESSION_FROM_STORE='1')['signin']['fromStore'])

    def test_an_image_session_that_hands_over_needs_no_setup(self):
        self.write('usr/bin/nimbus-session', '#!/bin/sh\nexport HEARTH_SESSION_FROM_STORE=1\n')
        si = self.status()['signin']
        self.assertEqual((si['needed'], si['builtinUsesStore']), (False, True))

    def test_firebox_mode_is_the_live_process_and_this_sign_ins_start(self):
        st = self.status()
        self.assertEqual((st['wmNow'], st['fireboxMode']), ('', ''), 'not in Desktop Mode')
        with open(os.path.join(self.run_dir, 'firebox-mode'), 'w') as f:
            f.write('safe\n')
        # wmNow comes from the compositor's own process (a sleep here is "labwc" by HEARTH_WM): never firebox-mode alone
        self.assertEqual(self.status(HEARTH_WM='labwc', HEARTH_DESKTOP_PID=str(self.sleeper.pid))['fireboxMode'], 'labwc')


class Notice(unittest.TestCase):
    def test_the_notice_offers_set_up_sign_in_and_never_says_untried(self):
        w = (SHELL / 'FireboxWatch.qml').read_text()
        self.assertNotIn('"untried"', w, 'hearth-firebox-told holds the real reason (red flag 18)')
        self.assertIn('key: "signin-needed"', w)
        self.assertIn('actions: [["signin", "Set up sign-in…"]]', w, 'one button')
        self.assertIn("Signing out alone won't change it", w)
        self.assertIn('"hearth-store-app", "--app", "part-hearth-session", "--show", "signin", "--signin-setup"', w)
        self.assertIn('Sign out and back in once', w)                     # after it's set up
        self.assertIn('si.needed && si.canSetUp', w)
        # "sign out and back in" alone only when sign-in is set up
        builtin = w[w.index('key: "builtin-signedin"') - 200:w.index('key: "builtin-signedin"') + 400]
        self.assertIn('Sign-in is set up', builtin)

    def test_the_store_runs_the_same_set_up_without_a_window(self):
        main = (STORE / 'main.rs').read_text()
        self.assertIn('if app::flag("--signin-setup") {', main)
        self.assertIn('match signin_change(true) {', main[main.index('fn signin_setup_headless'):])
        self.assertIn('Some("signin") => tasks.push(update(&mut a, Msg::SigninAsk)),', main)
        # it runs before anything else the Store does when it opens (restarting service parts, the archived ones)
        self.assertLess(main.index('if app::flag("--signin-setup") {'), main.index('parts::retire_archived()'))

    def test_a_session_update_offers_set_up_sign_in_when_its_needed(self):
        main = (STORE / 'main.rs').read_text()
        self.assertIn('if pt.id == "hearth-session" && signin_needed_for_updates() {', main)
        self.assertIn('Session updates and Firebox only take effect once sign-in is set up', main)
        part = main[main.index('Msg::PartUpdated(id, r) => {'):]
        part = part[:part.index('Msg::PartGet(id)')]
        self.assertIn('a.signin_confirm = Some(true);', part, 'asked right away, never done by itself')
        self.assertIn('signin_needed_for_updates()', main[main.index('pub fn done_line'):main.index('fn tick()')])
        view = (STORE / 'view.rs').read_text()
        self.assertIn('Session updates and Firebox only take effect once sign-in is set up for them', view)


if __name__ == '__main__':
    unittest.main()

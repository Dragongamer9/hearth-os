"""Mantel's lock screen always lets an account with no password back in (Dec 4, 2026: the owner locked his laptop by
accident and, with no password on his account, couldn't unlock it).

What must hold: the password is checked first with pam_unix's helper and nullok (as hearth-admin, hearth-core and
Firehold's lock do), PAM only after; logind's Unlock (`loginctl unlock-session`) unlocks too; the screen says when
there's no password. Run as root (the lock-no-password workflow, in Debian), it also makes an account with no password
and runs the lock screen's own check as that person: nothing typed passes, a wrong password doesn't."""
import json
import os
import pathlib
import re
import shutil
import subprocess
import unittest

LOCK = pathlib.Path(__file__).resolve().parents[1] / 'desktop' / 'shell' / 'Lock.qml'
QML = LOCK.read_text()


def command_of(process_id):
    """The sh -c script of a Process in Lock.qml, as the shell gets it."""
    i = QML.index('id: %s\n' % process_id)
    m = re.search(r'command: \["sh", "-c", ("(?:[^"\\]|\\.)*")', QML[i:i + 2000])
    return json.loads(m.group(1))


def notice(title, text):
    if os.environ.get('GITHUB_ACTIONS'):
        print('::notice title=%s::%s' % (title, text.replace('\n', ' | ')))


class TheLockScreen(unittest.TestCase):
    def test_the_helper_with_nullok_comes_first_and_pam_after(self):
        unlock = QML[QML.index('function tryUnlock()'):]
        unlock = unlock[:unlock.index('\n    }\n')]
        self.assertIn('chk.running = true', unlock)
        self.assertNotIn('pam.start()', unlock, 'PAM only once the helper said no')
        self.assertIn('nullok', command_of('chk'))
        self.assertIn('unix_chkpwd', command_of('chk'))
        self.assertRegex(QML, r'onExited: \(code, status\) => \{\s*if \(code === 0 && root\.me !== ""\) \{[^}]*root\.locked = false;[^}]*\}\s*else pam\.start\(\);')

    def test_the_saved_passwords_open_with_it_and_never_hold_the_lock(self):
        """Dec 24, 2026: after signing in by itself, unlocking left the saved passwords shut (the helper doesn't tell PAM)."""
        self.assertRegex(QML, r'if \(code === 0 && root\.me !== ""\) \{ root\.openPasswords\(root\.asked\);[^}]*root\.locked = false;')
        part = QML[QML.index('function openPasswords('):QML.index('id: keyringLate;') + 200]
        part = part[:part.index('// Whether this account')]
        self.assertIn('if (word === "") return;', part)
        self.assertIn('keyringPam.respond(', part)
        self.assertIn('keyringPam.abort()', part)
        for never in ('root.locked', 'root.busy', 'root.message'):
            self.assertNotIn(never, part, 'what the keyring says never touches the lock')

    def test_logind_unlock_unlocks(self):
        self.assertIn('.Session.Unlock (', QML)

    def test_it_says_when_there_is_no_password(self):
        self.assertIn('No password on this account: press Enter', QML)
        self.assertIn('noPassCheck.running = true', QML)


@unittest.skipUnless(os.geteuid() == 0 and shutil.which('runuser') and any(os.path.exists(p) for p in ('/usr/sbin/unix_chkpwd', '/sbin/unix_chkpwd')), 'needs root and unix_chkpwd (the lock-no-password workflow)')
class OnTheSystem(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        for name in ('nopass', 'withpass'):
            subprocess.run(['userdel', '-r', name], capture_output=True)
            subprocess.run(['useradd', '-m', name], check=True)
        subprocess.run(['passwd', '-d', 'nopass'], check=True, capture_output=True)
        subprocess.run(['chpasswd'], input=b'withpass:right-one\n', check=True)

    @classmethod
    def tearDownClass(cls):
        for name in ('nopass', 'withpass'):
            subprocess.run(['userdel', '-r', name], capture_output=True)

    def check(self, user, typed, process='chk'):
        return subprocess.run(['runuser', '-u', user, '--', 'sh', '-c', command_of(process), user], input=(typed + '\0').encode() if process == 'chk' else b'', capture_output=True)

    def test_no_password_unlocks_with_nothing_typed(self):
        self.assertEqual(self.check('nopass', '').returncode, 0)

    def test_a_wrong_password_does_not(self):
        self.assertNotEqual(self.check('withpass', '').returncode, 0)
        self.assertNotEqual(self.check('withpass', 'wrong').returncode, 0)
        self.assertEqual(self.check('withpass', 'right-one').returncode, 0)

    def test_the_screen_knows_which_has_no_password(self):
        self.assertEqual(self.check('nopass', '', 'noPassCheck').stdout.decode().strip(), 'none')
        self.assertEqual(self.check('withpass', '', 'noPassCheck').stdout.decode().strip(), '')

    def test_what_pam_login_says_about_an_empty_password(self):
        """Why the bug happened: what PAM's "login" stack (the lock screen's only check before) does with an empty
        password. Reported, not failed: the helper above is what unlocks now."""
        auth = pathlib.Path('/etc/pam.d/common-auth')
        lines = [l for l in auth.read_text().splitlines() if 'pam_unix' in l] if auth.exists() else []
        notice('common-auth pam_unix', '; '.join(lines) or 'no common-auth')
        if shutil.which('pamtester'):
            r = subprocess.run(['runuser', '-u', 'nopass', '--', 'pamtester', 'login', 'nopass', 'authenticate'], input=b'\n', capture_output=True, timeout=30)
            notice('PAM login, no password, nothing typed', 'exit %d: %s' % (r.returncode, (r.stdout + r.stderr).decode(errors='replace').strip()))


if __name__ == '__main__':
    unittest.main()

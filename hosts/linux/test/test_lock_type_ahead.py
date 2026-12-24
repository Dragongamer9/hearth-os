"""The right password is never refused because of how it was typed (Dec 24, 2026: "That password isn't right" for the right one).

Checking a password takes a second or two when it's wrong (PAM waits on purpose). Letters typed meanwhile belong to the next try:
the lock screen wiped them when the answer came and the login screen dropped them, so the right password, typed at once after a
slip (or after the Enter that woke the screen), was checked without its first letters. Also: the key that wakes a dark screen isn't
part of the password, and only that one key. The screens' own functions are run here, in node, with a pretend PAM."""
import json
import pathlib
import re
import shutil
import subprocess
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
LOCK = (ROOT / 'hosts/linux/desktop/shell/Lock.qml').read_text()
LOGIN = (ROOT / 'os/system_files/usr/share/hearth/greeter/Login.qml').read_text()


def block(text, start):
    """From START to its own closing brace."""
    i = text.index(start)
    j = text.index('{', i)
    depth = 0
    for k in range(j, len(text)):
        depth += {'{': 1, '}': -1}.get(text[k], 0)
        if depth == 0:
            return text[i:k + 1]
    raise AssertionError(start)


def body(text, start):
    b = block(text, start)
    return b[b.index('{') + 1:-1]


def node(js):
    r = subprocess.run(['node', '-e', js], capture_output=True, text=True, timeout=30)
    if r.returncode:
        raise AssertionError(r.stderr[-1500:])
    return json.loads(r.stdout.strip().split('\n')[-1])


# A person at the lock screen: letters, Enter, and PAM's answer when it comes.
LOCK_JS = '''
const PamResult = { Success: 0, Failed: 1 }; let checked = [], later = [];
const Qt = { callLater: f => later.push(f) };
const root = { typed: "", asked: "", again: false, busy: false, message: "", locked: true, dark: false, wakeKey: false, wakeSeen: false, litAt: 0 };
const chk = {}, pam = { responseRequired: true, respond: p => { pam.got = p; } };
with (root) {
  %(funcs)s
  root.tryUnlock = tryUnlock; root.refused = refused; root.wakes = wakes;
}
function sent() { with (root) { %(message)s } }
function completed(result) { with (root) { %(completed)s } }
function darkChanged() { with (root) { %(dark)s } }
function type(s) { for (const c of s) { if (root.wakes()) continue; root.typed += c; if (root.message) root.message = ""; } }
function enter() { if (!root.wakes()) root.tryUnlock(); }
function answer() { sent(); checked.push(pam.got); completed(pam.got === "right" ? 0 : 1); while (later.length) later.shift()(); }
'''


@unittest.skipUnless(shutil.which('node'), 'needs node')
class TheLockScreen(unittest.TestCase):
    def run_js(self, steps):
        js = LOCK_JS % {
            'funcs': '\n'.join(block(LOCK, 'function %s(' % f) for f in ('tryUnlock', 'refused', 'wakes')),
            'message': body(LOCK, 'onPamMessage: { if (pam.responseRequired) pam.respond(root.'),
            'completed': body(LOCK[LOCK.index('id: pam\n'):], 'onCompleted: result =>'),
            'dark': body(LOCK, 'onDarkChanged:'),
        }
        return node(js + steps + '\nconsole.log(JSON.stringify({ ...root, checked }));')

    def test_the_next_try_typed_while_the_last_is_checked(self):
        r = self.run_js('type("rihgt"); enter(); type("ri"); answer(); type("ght"); enter(); answer();')
        self.assertEqual((r['checked'], r['locked']), (['rihgt', 'right'], False))

    def test_its_enter_too(self):
        r = self.run_js('type("rihgt"); enter(); type("right"); enter(); answer(); answer();')
        self.assertEqual((r['checked'], r['locked']), (['rihgt', 'right'], False))

    def test_an_enter_with_nothing_typed(self):
        r = self.run_js('enter(); type("rig"); answer();')
        self.assertEqual((r['typed'], r['message'], r['busy']), ('rig', 'Type your password', False))
        r = self.run_js('enter(); type("rig"); answer(); type("ht"); enter(); answer();')
        self.assertFalse(r['locked'])

    def test_a_wrong_one_still_is(self):
        r = self.run_js('type("wrong"); enter(); answer();')
        self.assertEqual((r['locked'], r['message'], r['typed'], r['asked']), (True, "That password isn't right", '', ''))
        r = self.run_js('type("rig"); enter(); type("ht"); answer(); enter(); answer();')
        self.assertTrue(r['locked'], 'two halves are never put together')

    def test_the_key_that_wakes_the_screen(self):
        off, on = 'root.dark = true; darkChanged();', 'root.dark = false; darkChanged();'
        for name, steps in (('the key first', off + 'type("x"); ' + on + 'type("right"); enter(); answer();'),
                            ('the light first', off + on + 'type("x"); type("right"); enter(); answer();'),
                            ('the light late', off + 'type("x"); type("ri");' + on + 'type("ght"); enter(); answer();'),
                            ('the mouse woke it a while ago', off + on + 'root.litAt -= 1000; type("right"); enter(); answer();')):
            r = self.run_js(steps)
            self.assertEqual((r['checked'], r['locked']), (['right'], False), name)

    def test_pam_and_the_box(self):
        self.assertIn('pam.respond(root.asked)', LOCK)
        self.assertIn('chk.payload = asked', LOCK)
        self.assertRegex(LOCK, r'Keys\.onPressed: e => \{\s*if \(root\.wakes\(\)\)')


@unittest.skipUnless(shutil.which('node'), 'needs node')
class TheLoginScreen(unittest.TestCase):
    JS = '''
    let said = [], sent = []; const GreetdState = { Inactive: 0 };
    const Greetd = { state: 0, createSession() {}, cancelSession() {}, respond: p => sent.push(p) };
    const nextTry = { due: false, restart() { this.due = true; } }, capsLater = { restart() {} };
    const root = { busy: false, password: "", pendingSecret: null, answering: false, again: false, prompt: "", view: "password", messageKind: "", message: "",
                   user: { name: "chris" }, userIndex: 0, preview: false };
    with (root) { %(funcs)s
      Object.assign(root, { signIn, refused, typeText, friendly, say }); }
    function failed() { const message = "AUTH_ERR"; with (root) { %(failure)s } if (nextTry.due) { nextTry.due = false; if (!root.busy && root.password !== "") root.signIn(); } }
    function ask() { const s = root.pendingSecret; root.pendingSecret = null; Greetd.respond(s); }
    '''

    def run_js(self, steps):
        js = self.JS % {'funcs': '\n'.join(block(LOGIN, 'function %s(' % f) for f in ('say', 'friendly', 'refused', 'signIn', 'typeText')),
                        'failure': body(LOGIN, 'function onAuthFailure(message)')}
        return node(js + steps + '\nconsole.log(JSON.stringify({ ...root, sent }));')

    def test_the_next_try_typed_while_the_last_is_checked(self):
        r = self.run_js('root.typeText("rihgt"); root.signIn(); ask(); root.typeText("ri"); failed(); root.typeText("ght"); root.signIn(); ask();')
        self.assertEqual(r['sent'], ['rihgt', 'right'])

    def test_its_enter_too(self):
        r = self.run_js('root.typeText("rihgt"); root.signIn(); ask(); root.typeText("right"); root.signIn(); failed(); ask();')
        self.assertEqual(r['sent'], ['rihgt', 'right'])

    def test_a_wrong_one_is_said(self):
        r = self.run_js('root.typeText("no"); root.signIn(); ask(); failed();')
        self.assertEqual((r['messageKind'], r['password'], r['busy']), ('wrong', '', False))

    def test_a_second_question_starts_empty(self):
        self.assertRegex(LOGIN, r'root\.password = ""; root\.answering = true; root\.prompt = message')


if __name__ == '__main__':
    unittest.main()

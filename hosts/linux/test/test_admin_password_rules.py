#!/usr/bin/env python3
"""Bug hunt #58 and #59: making a new administrator account, and removing an account with its files, went through
with no password for anything running as the signed-in administrator."""
import json
import pathlib
import shutil
import subprocess
import unittest

RULES = pathlib.Path(__file__).resolve().parents[3] / 'os/system_files/usr/share/polkit-1/rules.d/49-hearth-admin.rules'
JS = r'''
const src = require('fs').readFileSync(process.argv[1], 'utf8');
const rules = []; global.polkit = {Result: {YES: 'yes', NO: 'no', AUTH_ADMIN: 'auth'}, addRule: f => rules.push(f)}; eval(src);
const s = {local: true, active: true, isInGroup: () => true}, out = {};
for (const c of JSON.parse(process.argv[2])) {
  const a = {id: 'org.freedesktop.policykit.exec', lookup: k => k == 'program' ? '/usr/libexec/nimbus/hearth-admin' : '/usr/libexec/nimbus/hearth-admin ' + c};
  let r; for (const f of rules) { r = f(a, s); if (r) break; } out[c] = r;
}
console.log(JSON.stringify(out));
'''


@unittest.skipUnless(shutil.which('node'), 'needs node')
class AdminPasswordRules(unittest.TestCase):
    def test_new_admins_and_deleting_files_ask_for_a_password(self):
        cmds = ['user-add bob admin', 'user-add bob standard', 'user-remove bob delete-home', 'user-remove bob keep-home']
        r = json.loads(subprocess.run(['node', '-e', JS, str(RULES), json.dumps(cmds)], capture_output=True, text=True, check=True).stdout)
        self.assertEqual(r, {'user-add bob admin': 'auth', 'user-add bob standard': 'yes',
                             'user-remove bob delete-home': 'auth', 'user-remove bob keep-home': 'yes'})


if __name__ == '__main__':
    unittest.main()

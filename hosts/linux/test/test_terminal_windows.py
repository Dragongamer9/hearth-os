"""Hearth's terminal speaks C:\\ (os/system_files/usr/share/hearth/shell/windows-commands.bash, 1.11): run in a real
interactive bash with a pretend home and drive letters."""
import json
import os
import pty
import re
import select
import shutil
import subprocess
import tempfile
import unittest

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..', '..'))
RC = os.path.join(ROOT, 'os/system_files/usr/share/hearth/shell/windows-commands.bash')
LETTERS = os.path.join(ROOT, 'hosts/linux/desktop/shell/hearth_drive_letters.py')


class Terminal(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.mkdtemp()
        self.home = os.path.join(self.d, 'home', 'chris')
        os.makedirs(os.path.join(self.home, 'Documents'))
        os.makedirs(os.path.join(self.home, '.config', 'hearth'))
        self.g = os.path.join(self.d, 'games')
        os.makedirs(os.path.join(self.g, 'Steam'))
        json.dump({'drives': {'uuid-g': {'letter': 'G', 'name': 'Games', 'path': self.g}}},
                  open(os.path.join(self.home, '.config', 'hearth', 'drive-letters.json'), 'w'))

    def tearDown(self):
        shutil.rmtree(self.d)

    def sh(self, script):
        env = dict(os.environ, HOME=self.home, USER='chris', PS1='$ ', XDG_CONFIG_HOME=os.path.join(self.home, '.config'))
        pre = 'PS1="$ "; . %s; __hearth_letters=%s; ' % (RC, LETTERS)
        r = subprocess.run(['bash', '--norc', '-c', pre + script], capture_output=True, text=True, env=env, cwd=self.d, timeout=60)
        return r.stdout.strip(), r.stderr.strip()

    def test_cd_to_a_drive_letter_and_back(self):
        out, err = self.sh('cd G:\\\\Steam && pwd')
        self.assertEqual(out, os.path.join(self.g, 'Steam'), err)
        out, _ = self.sh('cd G:/Steam && cd.. && pwd')
        self.assertEqual(out, self.g)

    def test_commands(self):
        out, err = self.sh('md G:\\\\New && copy %s G:\\\\New\\\\x.txt </dev/null && dir G:\\\\New && type G:\\\\New\\\\x.txt' % RC)
        self.assertIn('x.txt', out, err)
        self.assertIn("Hearth's terminal speaks", out)
        out, _ = self.sh('cls >/dev/null 2>&1; ver; where bash')
        self.assertIn('bash', out)

    def typed(self, lines):
        """Typed at a prompt, without quotes, the way people type Windows paths."""
        rc = os.path.join(self.d, 'rc')
        with open(rc, 'w') as f:
            f.write('PS1="> "; . %s; __hearth_letters=%s; PS1="> "\n' % (RC, LETTERS))
        pid, fd = pty.fork()
        if pid == 0:
            os.chdir(self.home)
            os.environ.update(HOME=self.home, USER='chris', TERM='dumb', XDG_CONFIG_HOME=os.path.join(self.home, '.config'))
            os.execvp('bash', ['bash', '--rcfile', rc, '-i'])
        os.write(fd, ('\n'.join(lines) + '\nexit\n').encode())
        out = b''
        while select.select([fd], [], [], 20)[0]:
            try:
                got = os.read(fd, 9999)
            except OSError:
                break
            if not got:
                break
            out += got
        os.waitpid(pid, 0)
        return re.sub(r'\x1b\[[0-9;?]*[a-z]', '', out.decode(errors='replace')).replace('\r', '')

    def test_typed_without_quotes(self):
        os.makedirs(os.path.join(self.g, 'Red Road', 'saves'))
        with open(os.path.join(self.g, 'Red Road', 'settings.ini'), 'w') as f:
            f.write('x' * 4211)
        out = self.typed(['cd G:\\Red Road', 'pwd', 'dir', 'copy settings.ini G:\\Steam', 'g:', 'pwd', 'md G:\\New\\sub'])
        self.assertIn('\n%s/Red Road\n' % self.g, out)
        self.assertRegex(out, r'\n \d\d/\d\d/\d{4}  \d\d:\d\d [AP]M  <DIR>   saves\n \d\d/\d\d/\d{4}  \d\d:\d\d [AP]M    4,211  settings.ini\n')
        self.assertIn('        1 file copied.', out)
        self.assertTrue(os.path.isfile(os.path.join(self.g, 'Steam', 'settings.ini')))
        self.assertIn('\n%s\n' % self.g, out)
        self.assertTrue(os.path.isdir(os.path.join(self.g, 'New', 'sub')))

    def test_linux_still_works(self):
        out, _ = self.sh('cd /tmp && pwd && type -t cd && ls -d /tmp')
        self.assertEqual(out.splitlines()[0], '/tmp')
        self.assertIn('function', out)

    def test_off_switch(self):
        env = dict(os.environ, HOME=self.home, HEARTH_WINDOWS_COMMANDS='0')
        r = subprocess.run(['bash', '--norc', '-c', 'PS1="$ "; . %s; type -t dir' % RC], capture_output=True, text=True, env=env)
        self.assertNotEqual(r.stdout.strip(), 'function')

    def test_not_in_scripts(self):
        r = subprocess.run(['bash', '--norc', '-c', 'unset PS1; . %s; type -t copy || echo none' % RC], capture_output=True, text=True)
        self.assertEqual(r.stdout.strip(), 'none')


if __name__ == '__main__':
    unittest.main()

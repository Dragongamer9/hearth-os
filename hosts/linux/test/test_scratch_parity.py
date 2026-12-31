"""Hearth from scratch beside Hearth OS on Debian (os-bases/scratch/PARITY.md): everything Debian has is spoken for, and every proof is there."""
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parents[3] / 'os-bases/scratch/parity'
sys.path.insert(0, str(HERE))
sys.dont_write_bytecode = True
import parity  # noqa: E402
import units  # noqa: E402


class Parity(unittest.TestCase):
    def test_everything_debian_has_is_spoken_for(self):
        self.assertEqual(parity.wrong(), [])

    def test_it_would_notice(self):
        """A package, a file, a command, a page, a Store item or a release nobody spoke for is named."""
        keep = parity.COVERED
        try:
            parity.COVERED = tuple((t, lambda f=f: f() | {'brand-new-thing'}) for t, f in keep)
            self.assertEqual(sum('brand-new-thing' in w for w in parity.wrong()), len(keep))
        finally:
            parity.COVERED = keep
        self.assertGreater(len(parity.packages()), 300)
        self.assertGreater(len(parity.files()), 500)
        self.assertGreater(len(parity.admin_commands()), 60)

    def test_hearths_own_services(self):
        self.assertEqual(units.wrong(), [])
        with tempfile.TemporaryDirectory() as t:
            root = pathlib.Path(t)
            subprocess.run([sys.executable, '-B', str(HERE / 'units.py'), 'put', t], check=True, stdout=subprocess.DEVNULL)
            for name, (what, _) in units.listed().items():
                found = list((root / 'usr/lib/systemd').glob('*/' + name))
                self.assertEqual(len(found), 1 if what in ('on', 'there') else 0, name)
                links = list((root / 'usr/lib/systemd').glob('*/*.wants/' + name))
                self.assertEqual(len(links), 1 if what == 'on' else 0, name)
                for link in links:
                    self.assertTrue(link.exists(), link)
            # nothing of theirs is started again for ever, or needs something this service manager doesn't have
            for f in root.glob('usr/lib/systemd/*/*.service'):
                text = f.read_text()
                self.assertFalse(re.search(r'^(StandardInput=socket|TTYPath=|PAMName=)', text, re.M), f.name)

    def test_hearths_plugins_know_this_system(self):
        """Hearth Sync, Link and Music do nothing on a system that isn't called Hearth: it was renamed once, and they were off (Dec 27, 2026)."""
        root = pathlib.Path(__file__).resolve().parents[3]
        line = re.search(r"^printf '(NAME=.*)' .*> \"\$root/etc/os-release\"", (root / 'os-bases/scratch/build.sh').read_text(), re.M)[1].replace('\\n', '\n')
        sys.path.insert(0, str(root / 'hosts/decky-shared'))
        import hearth_only
        self.assertTrue(hearth_only.is_hearth_release(hearth_only.parse_os_release(line)), line)
        self.assertIn('PRETTY_NAME="Hearth OS"', line)

    def test_programs_are_looked_for_by_names_the_kernel_keeps(self):
        """It keeps 15 letters: pgrep and pkill without -f never find a longer one, so "it's closed" was true whatever ran (Dec 27, 2026)."""
        root = pathlib.Path(__file__).resolve().parents[3] / 'os-bases/scratch'
        bad = []
        for f in root.rglob('*'):
            if f.suffix in ('.py', '.sh') and 'target' not in f.parts:
                for m in re.finditer(r'\b(pgrep|pkill)((?: +-[a-zA-Z0-9]+(?: +(?:%s|\$\w+|chris|sam|player|root|greeter)(?= ))?)*) +([a-z][a-z0-9-]{15,})', f.read_text(errors='replace')):
                    if not re.search(r'-[a-zA-Z]*f', m[2]):
                        bad.append('%s: %s' % (f.name, m[0]))
        self.assertEqual(bad, [])

    def test_from_the_stick_nothing_writes_by_itself(self):
        """Started from the USB stick, none of what writes, makes a swap file, opens, trims or checks starts, and hearth-memory makes none when asked."""
        off = units.not_from_stick()
        for n in ('hearth-memory.service', 'hearth-memguard.service', 'hearth-diskguard.service', 'fstrim.service'):
            self.assertIn(n, off)
        with tempfile.TemporaryDirectory() as t:
            subprocess.run([sys.executable, '-B', str(HERE / 'units.py'), 'put', t], check=True, stdout=subprocess.DEVNULL)
            for n in off:
                text = next(pathlib.Path(t).glob('usr/lib/systemd/*/%s.d/20-not-from-the-stick.conf' % n)).read_text()
                for word in ('ConditionPathExists=!/run/hearth/from-stick', 'ConditionKernelCommandLine=!hearth.stick', 'ConditionKernelCommandLine=!hearth.installer'):
                    self.assertIn(word, text)
            # What starts by itself and isn't turned off there: nothing of it writes to a drive.
            left = {n for n, (what, _) in units.listed().items() if what == 'on' and n.endswith('.service')} - set(off)
            self.assertEqual(left, {'hearth-gamecores.service', 'hearth-app-rules.service', 'hearth-screen-psr.service', 'hearth-connect.service', 'hearth-disc-notify.service'})
            timers = {n[:-6] + '.service' for n, (what, _) in units.listed().items() if what == 'on' and n.endswith('.timer')} - set(off)
            self.assertEqual(timers, {'hearth-counter.service'})
            said = pathlib.Path(__file__).resolve().parents[3] / 'os-bases/scratch/PARITY.md'
            for n in off:
                self.assertIn('`%s`' % n.replace('.service', ''), said.read_text(), n)
            mark = pathlib.Path(t) / 'from-stick'
            mark.write_text('sdb\n')
            helper = HERE.parents[2] / 'os/system_files/usr/libexec/nimbus/hearth-memory'
            r = subprocess.run([sys.executable, '-B', str(helper), 'swapfile', '1'], capture_output=True, text=True,
                               env=dict(os.environ, HEARTH_FROM_STICK=str(mark), HEARTH_MEMORY_ON_DRIVE=t))
            self.assertIn('from the USB stick', r.stdout + r.stderr)
            self.assertFalse((pathlib.Path(t) / 'swap').exists())

    def test_a_start_up_picture_that_cant_be_chosen_says_so(self):
        """Hearth from scratch has one of its own: Settings gets canChange false, and greys Use this out with the reason."""
        repo = HERE.parents[2]
        r = subprocess.run([sys.executable, '-B', str(repo / 'os/system_files/usr/libexec/nimbus/hearth-boot-look'), 'status'], capture_output=True, text=True, env=dict(os.environ, HEARTH_BLS_GRUB='/nowhere'))
        self.assertIs(json.loads(r.stdout)['splash']['canChange'], False)
        self.assertIn('splash.canChange ? "The boot splash can\'t be changed on this edition', (repo / 'hosts/linux/desktop/shell/SetBootPreview.qml').read_text())
        self.assertIn('!can_change {', (repo / 'hosts/hearth-ui/apps/settings/src/cats/system_more.rs').read_text())

    def test_a_timer_has_its_service(self):
        listed = units.listed()
        for name, (what, _) in listed.items():
            if name.endswith('.timer') and what in ('on', 'there'):
                self.assertIn(listed[name[:-6] + '.service'][0], ('on', 'there'), name)


class Kept(unittest.TestCase):
    def test_nothing_lies_open_longer_than_it_has_to(self):
        """A public project's runs can be got by anybody signed in to GitHub: each says how long it keeps what it made (90 days when it doesn't)."""
        flows = HERE.parents[2] / '.github/workflows'
        for f in sorted(flows.glob('scratch-*.yml')):
            for m in re.finditer(r'uses: actions/upload-artifact@v4(.*?)(?=\n      - |\n  \w|\Z)', f.read_text(), re.S):
                self.assertRegex(m.group(1), r'retention-days: ([1-9]|1\d|2\d|30)\b', f.name + m.group(1)[:120])
        base = (flows / 'scratch-base.yml').read_text()
        self.assertRegex(base, r'name: scratch-system, .*retention-days: 2\b')
        self.assertRegex(base, r'name: hearth-scratch\n +retention-days: 7\b')


class PackedMemory(unittest.TestCase):
    def test_two_that_set_it_up_never_meet(self):
        """Both at once at the start, and the PC had no packed memory at all (run 51977811751)."""
        start = open(os.path.join(HERE.parent, 'devices/zram-start')).read()
        self.assertLess(start.index('trap '), start.index('exit 0'))
        with tempfile.TemporaryDirectory() as d:
            unit = open(os.path.join(HERE.parent, 'parity/units.py')).read()
            self.assertIn('/run/hearth/zram-through', unit)
            r = subprocess.run(['sh', '-c', start.replace('/run/hearth', d + '/run').replace('/bin/mkswap', d + '/none')], capture_output=True, text=True)
            self.assertIn('no swap tools', r.stdout)
            self.assertTrue(os.path.exists(d + '/run/zram-through'))


if __name__ == '__main__':
    unittest.main()

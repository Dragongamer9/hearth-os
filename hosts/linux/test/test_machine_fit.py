"""hearth-machine-fit: Handheld Daemon goes off by itself on a PC that isn't a handheld (the owner's laptop, Dec 2026: about
4 % of the processor for nothing), stays on for every handheld and anything unsure, and never undoes a person's choice."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[3]
FIT = ROOT / 'os/system_files/usr/libexec/nimbus/hearth-machine-fit'


class Fit(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.r = Path(t.name) / 'root'
        self.r.mkdir()
        self.calls = Path(t.name) / 'calls'
        self.ctl = Path(t.name) / 'systemctl'
        self.enabled('enabled')

    def enabled(self, word):
        self.ctl.write_text('#!/bin/sh\necho "$*" >>"%s"\n[ "$1" = is-enabled ] && echo %s\nexit 0\n' % (self.calls, word))
        self.ctl.chmod(0o755)

    def put(self, path, text):
        p = self.r / path
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(text) if isinstance(text, bytes) else p.write_text(text)

    def pc(self, vendor='LENOVO', name='82XX', family='IdeaPad 5 15', case='10', cm=(34, 19)):
        shutil.rmtree(self.r / 'sys', ignore_errors=True)
        for k, v in (('sys_vendor', vendor), ('product_name', name), ('product_family', family), ('chassis_type', case)):
            self.put('sys/class/dmi/id/' + k, v + '\n')
        if cm:
            self.put('sys/class/drm/card1-eDP-1/status', 'connected\n')
            self.put('sys/class/drm/card1-eDP-1/edid', bytes(21) + bytes(cm) + bytes(105))

    def run_fit(self, what='apply'):
        return subprocess.run([sys.executable, '-I', str(FIT), what], capture_output=True, text=True, check=True,
                              env={**os.environ, 'HEARTH_FIT_ROOT': str(self.r), 'HEARTH_FIT_SYSTEMCTL': str(self.ctl)}).stdout

    def off(self):
        return (self.r / 'etc/hearth/no-hhd').exists()

    def test_a_laptop_and_a_desktop_turn_it_off_and_power_modes_go_on(self):
        for pc in ({}, {'vendor': 'ASUS', 'name': 'ROG Strix', 'family': '', 'case': '3', 'cm': None}):
            with self.subTest(pc):
                shutil.rmtree(self.r / 'etc', ignore_errors=True)
                shutil.rmtree(self.r / 'var', ignore_errors=True)
                self.calls.write_text('')
                self.pc(**pc)
                self.run_fit()
                self.assertTrue(self.off())
                c = self.calls.read_text()
                self.assertLess(c.index('stop hhd.service'), c.index('power-profiles-daemon.service'))

    def test_every_handheld_and_anything_unsure_keeps_it(self):
        for pc in ({'vendor': 'ASUSTeK COMPUTER INC.', 'name': 'ROG Ally RC71L_RC71L', 'cm': (16, 9)},
                   {'vendor': 'ASUS', 'name': 'ROG Xbox Ally X RC73XA'}, {'vendor': 'Valve', 'name': 'Jupiter'},
                   {'vendor': 'Valve', 'name': 'Galileo'}, {'name': '83E1', 'family': 'Legion Go 8APU1'}, {'name': '83N6'},
                   {'vendor': 'Micro-Star', 'name': 'Claw A1M'}, {'vendor': 'AYANEO', 'name': 'FLIP'}, {'vendor': 'GPD', 'name': 'G1618-04'},
                   {'vendor': 'New Maker', 'name': 'Thing 1', 'cm': (15, 10)},      # an unknown one, by its screen
                   {'case': '11'}, {'case': '30'}, {'case': ''}, {'case': '2'}, {'cm': (0, 0)},
                   {'vendor': '', 'name': '', 'family': ''}):
            with self.subTest(pc):
                self.pc(**pc)
                out = self.run_fit()
                self.assertFalse(self.off(), out)
                self.assertFalse((self.r / 'var/lib/hearth/machine-fit.json').exists(), 'looked at again next time')

    def test_a_choice_the_person_made_is_never_changed(self):
        self.pc()
        self.run_fit()
        (self.r / 'etc/hearth/no-hhd').unlink()          # they want hhd after all
        self.run_fit()
        self.assertFalse(self.off())
        self.run_fit('undo')
        self.put('etc/hearth/no-hhd', '')                # they turned it off themselves
        self.run_fit()
        self.run_fit('undo')
        self.assertTrue(self.off())
        (self.r / 'etc/hearth/no-hhd').unlink()
        self.enabled('masked')
        self.run_fit()
        self.assertFalse(self.off())

    def test_undo_brings_it_back(self):
        self.pc()
        self.run_fit()
        self.run_fit('undo')
        self.assertFalse(self.off())
        self.assertIn('start --no-block hhd.service', self.calls.read_text())

    def test_the_fingerprint_lists_are_there_and_empty_and_kept(self):
        self.pc()
        self.put('etc/nimbus/fingerprint/lock', 'chris\n')
        self.run_fit()
        d = self.r / 'etc/nimbus/fingerprint'
        self.assertEqual((d / 'lock').read_text(), 'chris\n')
        names = [l for l in (d / 'polkit').read_text().splitlines() if l and not l.startswith('#')]
        self.assertEqual(names, [])
        self.assertEqual((d / 'polkit').stat().st_mode & 0o777, 0o644)

    def test_status(self):
        self.pc(name='ROG Ally RC71L')
        self.assertTrue(json.loads(self.run_fit('status'))['handheld'])

    def test_it_all_happens_by_itself(self):
        """The owner, Dec 24, 2026, about finding "Set up sign-in…" for a Chromebook's sound: "it should auto do it"."""
        unit = (ROOT / 'os/system_files/usr/lib/systemd/system/hearth-machine-fit.service').read_text()
        self.assertIn('After=multi-user.target', unit)          # after the start; nothing waits for it
        self.assertNotIn('Before=', unit)
        self.assertIn('ExecStart=-', unit)
        self.assertIn('enable hearth-machine-fit.service', (ROOT / 'os-bases/peppermint/build.sh').read_text())
        watch = (ROOT / 'hosts/linux/desktop/shell/FireboxWatch.qml').read_text()
        self.assertIn('hearth-store-app --finish-setup', watch)
        self.assertIn('grep -q -e --finish-setup', watch)       # an older Store would open its window instead
        store = ROOT / 'hosts/hearth-ui/apps/store/src'
        self.assertIn('app::flag("--finish-setup")', (store / 'main.rs').read_text())
        self.assertIn('std::thread::spawn(finish_setup::run)', (store / 'main.rs').read_text())   # without a Mantel update too
        self.assertIn('signin-owner-off', (store / 'finish_setup.rs').read_text())

    def test_it_ships_with_the_session(self):
        deb = (ROOT / '.github/scripts/hearth-signin-deb.sh').read_text()
        self.assertIn('hearth-machine-fit apply || true', deb)
        self.assertIn('hearth-machine-fit undo || true', deb)
        self.assertIn('/tmp/part/hearth-machine-fit', (ROOT / '.github/workflows/quick-update.yml').read_text())

    @unittest.skipUnless(shutil.which('dpkg-deb'), 'needs dpkg-deb')
    def test_the_package_builds_with_it(self):
        out = self.r / 'x.deb'
        subprocess.run(['sh', str(ROOT / '.github/scripts/hearth-signin-deb.sh'), '1', str(out)], cwd=ROOT, check=True, capture_output=True)
        have = subprocess.run(['dpkg-deb', '-c', str(out)], capture_output=True, text=True, check=True).stdout
        self.assertIn('/usr/libexec/hearth-signin-bootstrap/hearth-machine-fit', have)

    # The HP Chromebook "Bloog" (Celeron N4120), Dec 24, 2026: only a dummy sound output, and touch failing with -121.
    def chromebook(self, vendor='HP', codec='DLGS7219', files=True):
        self.pc(vendor=vendor, name='Bloog', family='Google_Octopus')
        self.put('sys/bus/pci/devices/0000:00:0e.0/vendor', '0x8086\n')
        self.put('sys/bus/pci/devices/0000:00:0e.0/device', '0x3198\n')
        self.put('sys/bus/acpi/devices/%s:00/hid' % codec, codec + '\n')
        self.put('sys/bus/acpi/devices/MX98357A:00/status', '15\n')
        if files:
            self.put('usr/lib/firmware/intel/sof/sof-glk.ri.xz', 'x')
            self.put('usr/lib/firmware/intel/sof-tplg/sof-glk-da7219.tplg', 'x')
        self.put('sys/bus/i2c/devices/i2c-GTCH7503:00/name', 'GTCH7503:00\n')

    SOUND = 'etc/modprobe.d/hearth-chromebook-sound.conf'
    WANTS = 'etc/systemd/system/multi-user.target.wants/hearth-touch-again.service'

    def test_a_chromebook_gets_its_speakers_and_touch(self):
        self.chromebook()
        st = json.loads(self.run_fit('status'))
        self.assertTrue(st['sound']['needed'] and not st['sound']['on'], st)
        self.assertTrue(st['touch']['needed'], st)
        self.assertFalse((self.r / self.SOUND).exists(), 'looking writes nothing')
        self.assertIn('next restart', self.run_fit())
        self.assertIn('\noptions snd-intel-dspcfg dsp_driver=3\n', (self.r / self.SOUND).read_text())
        unit = (self.r / self.WANTS).read_text()          # (the link leads to the unit)
        self.assertIn('Type=simple', unit)
        self.assertNotIn('Before=', unit, 'nothing in the start waits for it')
        self.assertIn('start --no-block hearth-touch-again.service', self.calls.read_text())
        self.assertTrue(json.loads(self.run_fit('status'))['sound']['on'])
        self.run_fit()                                     # an update puts the package in again
        (self.r / self.SOUND).unlink()
        (self.r / self.WANTS).unlink()
        self.run_fit()
        self.assertFalse((self.r / self.SOUND).exists(), 'taken out by the person: it stays out')
        self.assertFalse((self.r / self.WANTS).is_symlink())
        self.run_fit('undo')
        self.run_fit()
        self.run_fit('undo')
        for f in (self.SOUND, self.WANTS, 'etc/systemd/system/hearth-touch-again.service'):
            self.assertFalse(os.path.lexists(self.r / f), f)

    def test_the_sound_firmware_the_chromebook_takes(self):
        """An HP one whose names never say Google: Linux would load the firmware signed with the wrong key."""
        self.chromebook()
        self.put('usr/lib/firmware/intel/sof/community/sof-glk.ri.zst', 'x')
        self.run_fit()
        self.assertNotIn('fw_path', (self.r / self.SOUND).read_text(), 'its family says Google: Linux picks it')
        self.put('sys/class/dmi/id/product_family', 'HP Chromebook\n')
        self.assertFalse(json.loads(self.run_fit('status'))['sound']['on'], 'an older setup is brought up to date')
        self.run_fit()
        self.assertIn('\noptions snd-sof fw_path=intel/sof/community\n', (self.r / self.SOUND).read_text())
        self.put(self.SOUND, '# Hearth\noptions snd-intel-dspcfg dsp_driver=1\n')
        self.run_fit()
        self.assertIn('dsp_driver=1', (self.r / self.SOUND).read_text(), 'changed by the person: left alone')

    def test_a_start_with_firebox_counts_as_good(self):
        """Hearth OS 1.18's start-up checks don't know Firebox: two such starts would turn the setup off again."""
        self.pc()
        self.put('usr/bin/hearth-unlock', "UP_PROCS = ('labwc',)\nup = []\ndef cmd_watch():\n    print('watched', UP_PROCS)\n")
        self.put('usr/libexec/nimbus/hearth-boot-guard', "UP_PROCS = ('labwc',)\n")
        self.run_fit()
        units = self.r / 'etc/systemd/system'
        for u in ('hearth-firebox-packages.service', 'hearth-firebox-start.service'):
            t = (units / 'multi-user.target.wants' / u).read_text()
            self.assertNotIn('Before=', t)
            self.assertIn('ExecStart=-', t)
        self.assertIn('usr-image:/usr', (units / 'hearth-firebox-start.service').read_text())
        self.assertNotIn('usr-image', (units / 'hearth-firebox-packages.service').read_text())
        prog = (self.r / 'etc/hearth/firebox-is-up').read_text().replace("'/usr/bin/hearth-unlock'", repr(str(self.r / 'usr/bin/hearth-unlock')))
        out = subprocess.run([sys.executable, '-I', '-', 'packages'], input=prog, capture_output=True, text=True)
        self.assertEqual(out.stdout.strip(), "watched ('firebox',)", out.stderr)
        self.put('usr/bin/hearth-unlock', "UP_PROCS = ('labwc', 'firebox')\n")
        self.put('usr/libexec/nimbus/hearth-boot-guard', "UP_PROCS = ('labwc', 'firebox')\n")
        self.run_fit()                                      # a newer Hearth OS knows it: ours goes
        self.assertFalse((self.r / 'etc/hearth/firebox-is-up').exists())
        self.assertFalse(list(units.rglob('hearth-firebox-*')))

    def test_a_charger_never_starts_a_program_for_every_change(self):
        """An HP Chromebook froze at every plug and unplug (Dec 24, 2026)."""
        rule = (ROOT / 'os/system_files/usr/lib/udev/rules.d/70-hearth-power-plug.rules').read_text()
        live = [l for l in rule.splitlines() if l and not l.startswith('#')]
        self.assertEqual(len(live), 1)
        self.assertLess(live[0].index('grep -qs '), live[0].index('python3'), 'looked at first: nothing starts by default')
        self.assertIn('--no-block', live[0])
        lib = self.r / 'lib'
        lib.mkdir()
        shutil.copy(FIT, lib / 'hearth-machine-fit')
        shutil.copy(ROOT / 'os/system_files/usr/lib/udev/rules.d/70-hearth-power-plug.rules', lib)
        self.pc()
        self.put('usr/lib/udev/rules.d/70-hearth-power-plug.rules', 'SUBSYSTEM=="power_supply", RUN+="/usr/bin/python3 x plug"\n')
        env = {**os.environ, 'HEARTH_FIT_ROOT': str(self.r), 'HEARTH_FIT_SYSTEMCTL': str(self.ctl)}
        run = lambda w: subprocess.run([sys.executable, '-I', str(lib / 'hearth-machine-fit'), w], check=True, capture_output=True, env=env)
        mine = self.r / 'etc/udev/rules.d/70-hearth-power-plug.rules'
        run('apply')
        self.assertEqual(mine.read_text(), rule)
        run('undo')
        self.assertFalse(mine.exists())
        mine.write_text('# my own\n')
        run('apply')
        run('undo')
        self.assertEqual(mine.read_text(), '# my own\n')

    def test_the_chargers_rule_runs_in_a_shell(self):
        """Its words weren't a command a shell could read ("power[.](un)?plugged" without quotes), so the power mode you chose
        for plugged in was never set (found Dec 26, 2026, by Hearth from scratch's check)."""
        rule = (ROOT / 'os/system_files/usr/lib/udev/rules.d/70-hearth-power-plug.rules').read_text().splitlines()[-1]
        words = rule.split("/bin/sh -c '", 1)[1].rsplit("'", 1)[0]
        conf, log, fake = self.r / 'hardware.json', self.r / 'started', self.r / 'fake'
        fake.mkdir()
        (fake / 'systemd-run').write_text('#!/bin/sh\necho "$*" >> %s\n' % log)
        (fake / 'systemd-run').chmod(0o755)
        self.assertIn('/etc/hearth/hardware.json', words)

        def plug(text):
            log.unlink(missing_ok=True)
            conf.write_text(text)
            r = subprocess.run(['/bin/sh', '-c', words.replace('/etc/hearth/hardware.json', str(conf))], capture_output=True, text=True, env={**os.environ, 'PATH': '%s:%s' % (fake, os.environ['PATH'])})
            self.assertEqual((r.returncode, r.stderr), (0, ''))
            return log.read_text() if log.exists() else ''
        self.assertEqual(plug('{"charge.limit": 80}'), '', 'nothing chosen: nothing starts')
        for k in ('power.plugged', 'power.unplugged'):
            self.assertIn('hearth-hwset plug', plug('{"%s": "balanced"}' % k))

    def test_a_changed_charger_rule_reaches_pcs_that_have_the_old_one(self):
        """The Store offers the sign-in package again only when hearth-machine-fit differs (signin_live.rs), so the rule's
        fix alone would have stayed in the Store (Dec 26, 2026)."""
        import hashlib
        path = ROOT / 'os/system_files/usr/lib/udev/rules.d/70-hearth-power-plug.rules'
        self.assertIn("PLUG_SHA256 = '%s'" % hashlib.sha256(path.read_bytes()).hexdigest(), FIT.read_text())
        lib = self.r / 'lib'
        lib.mkdir()
        shutil.copy(FIT, lib / 'hearth-machine-fit')
        shutil.copy(path, lib)
        self.pc()
        # A Hearth OS that came with the rule no shell could read: the new one goes over it.
        self.put('usr/lib/udev/rules.d/70-hearth-power-plug.rules', 'RUN+="/bin/sh -c \'grep -qsE power[.](un)?plugged x && exec systemd-run y\'"\n')
        env = {**os.environ, 'HEARTH_FIT_ROOT': str(self.r), 'HEARTH_FIT_SYSTEMCTL': str(self.ctl)}
        subprocess.run([sys.executable, '-I', str(lib / 'hearth-machine-fit'), 'apply'], check=True, capture_output=True, env=env)
        self.assertEqual((self.r / 'etc/udev/rules.d/70-hearth-power-plug.rules').read_text(), path.read_text())

    def test_a_charger_that_crashes_linux_is_kept_out_until_linux_is_fixed(self):
        """CVE-2026-99581 on an HP Chromebook with Linux 7.3.4 (Dec 24, 2026): a hard freeze at every plug."""
        conf = self.r / 'etc/modprobe.d/hearth-chromebook-charger.conf'
        def pc(version, under):
            shutil.rmtree(self.r / 'sys', ignore_errors=True)
            self.pc()
            self.put('proc/sys/kernel/osrelease', version + '\n')
            d = self.r / 'sys/devices' / under / 'GOOG0003:00'
            d.mkdir(parents=True)
            (self.r / 'sys/bus/acpi/devices').mkdir(parents=True)
            (self.r / 'sys/bus/acpi/devices/GOOG0003:00').symlink_to(d)
        pc('7.3.4+deb13-amd64', 'PNP0C09:00')
        self.assertTrue(json.loads(self.run_fit('status'))['charger']['needed'])
        self.run_fit()
        self.assertIn('\ninstall cros_usbpd_notify /bin/false\n', conf.read_text())
        self.assertTrue(json.loads(self.run_fit('status'))['charger']['on'])
        pc('7.3.8+deb13-amd64', 'PNP0C09:00')
        self.run_fit()
        self.assertFalse(conf.exists(), 'fixed in Linux: put back')
        for version, under in (('7.3.4', 'GOOG0004:00'), ('6.12.63', 'PNP0C09:00'), ('7.4.0', 'PNP0C09:00')):
            pc(version, under)
            self.run_fit()
            self.assertFalse(conf.exists(), (version, under))
        self.pc()
        self.assertFalse(json.loads(self.run_fit('status'))['charger']['needed'], 'not a Chromebook')

    def test_the_charger_driver_linux_loads_early_is_taken_off_at_every_start(self):
        """The same Chromebook's log KSUJ-XB3H-ZB (Dec 25, 2026): the file was in place, the driver ran all the same, it froze."""
        self.pc()
        self.put('proc/sys/kernel/osrelease', '7.3.4+deb13-amd64\n')
        d = self.r / 'sys/devices/PNP0C09:00/GOOG0003:00'
        d.mkdir(parents=True)
        (self.r / 'sys/bus/acpi/devices').mkdir(parents=True)
        (self.r / 'sys/bus/acpi/devices/GOOG0003:00').symlink_to(d)
        drv = self.r / 'sys/bus/platform/drivers/cros-usbpd-notify-acpi'
        drv.mkdir(parents=True)
        (drv / 'GOOG0003:00').symlink_to(d)
        # what 1.18.17 left behind: the file alone
        self.put('etc/modprobe.d/hearth-chromebook-charger.conf',
                 '# Hearth: plugging in the charger crashes this Linux on this Chromebook (CVE-2026-99581, fixed in Linux 7.3.5).\n')
        c = json.loads(self.run_fit('status'))['charger']
        self.assertEqual((c['needed'], c['on'], c['now']), (True, False, True), 'the file alone is not enough: the Store asks again')
        self.run_fit()
        self.assertTrue(json.loads(self.run_fit('status'))['charger']['on'])
        unit = self.r / 'etc/systemd/system/hearth-chromebook-charger.service'
        want = self.r / 'etc/systemd/system/sysinit.target.wants/hearth-chromebook-charger.service'
        self.assertEqual(want.resolve(), unit.resolve())
        self.assertIn('restart --no-block hearth-chromebook-charger.service', self.calls.read_text(), 'works without a restart')
        # what the unit runs, as systemd hands it over ($$ is $), against the pretend driver
        line = next(x for x in unit.read_text().splitlines() if x.startswith('ExecStart='))
        sh = line.split("'", 1)[1].rsplit("'", 1)[0].replace('$$', '$').replace('/sys/', str(self.r) + '/sys/').replace('sleep 2', ':')
        self.assertIn('taken off GOOG0003:00', subprocess.run(['sh', '-c', sh], capture_output=True, text=True).stdout)
        self.assertEqual((drv / 'unbind').read_text(), 'GOOG0003:00\n')
        shutil.rmtree(drv)
        self.assertEqual(subprocess.run(['sh', '-c', sh], capture_output=True, text=True).stdout, '', 'nothing to take off')
        self.assertFalse(json.loads(self.run_fit('status'))['charger']['now'])
        self.put('proc/sys/kernel/osrelease', '7.3.8+deb13-amd64\n')
        self.run_fit()
        self.assertFalse(unit.exists() or os.path.lexists(want), 'fixed in Linux: gone')

    def test_no_other_pc_gets_the_chromebook_parts(self):
        def google(): self.chromebook(vendor='Google')
        def no_files(): self.chromebook(files=False)
        def plain_laptop(): self.pc()
        def ordinary_speakers(): self.chromebook(codec='10EC0236')
        def own_choice():
            self.chromebook()
            self.put('etc/modprobe.d/mine.conf', 'options snd-intel-dspcfg dsp_driver=1\n')
        for make in (google, no_files, plain_laptop, ordinary_speakers, own_choice):
            with self.subTest(make.__name__):
                for d in ('etc', 'var', 'usr', 'sys'):
                    shutil.rmtree(self.r / d, ignore_errors=True)
                make()
                out = self.run_fit()
                self.assertFalse((self.r / self.SOUND).exists(), out)
        shutil.rmtree(self.r / 'etc')
        shutil.rmtree(self.r / 'var')
        self.put('sys/bus/i2c/devices/i2c-GTCH7503:00/driver/x', '')    # its driver has it: touch works
        self.run_fit()
        self.assertFalse((self.r / self.WANTS).is_symlink())


if __name__ == '__main__':
    unittest.main()

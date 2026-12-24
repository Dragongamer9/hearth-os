"""Tests of the devices part's own helpers (tests.d/61-parts-covered.sh runs them)."""
import importlib.util
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name):
    spec = importlib.util.spec_from_file_location(name.replace('-', '_'), os.path.join(HERE, name + '.py'))
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


pick, coverage = load('firmware-pick'), load('coverage')


class Firmware(unittest.TestCase):
    def test_only_the_wifi_versions_the_driver_can_use(self):
        have = ['intel/iwlwifi/iwlwifi-gl-c0-fm-c0-%d.ucode' % v for v in (90, 96, 98, 101, 102)] + ['iwlwifi-7260-17.ucode']
        drop = pick.old_iwlwifi(have, ['iwlwifi-gl-c0-fm-c0-101.ucode'])
        # 102 is newer than the driver knows; 101 and 98 are the two newest it takes
        self.assertEqual(sorted(drop), sorted(n for n in have if n.endswith(('-90.ucode', '-96.ucode', '-102.ucode'))))
        # a family no driver names keeps its newest two
        self.assertNotIn('iwlwifi-7260-17.ucode', drop)

    def test_the_older_gsp_goes_only_where_the_newer_is(self):
        have = ['nvidia/tu102/gsp/gsp-535.113.01.bin', 'nvidia/tu102/gsp/gsp-570.144.bin', 'nvidia/ad102/gsp/gsp-535.113.01.bin']
        self.assertEqual(pick.old_gsp(have), ['nvidia/tu102/gsp/gsp-535.113.01.bin'])

    def test_links_and_folders_from_whence(self):
        with tempfile.TemporaryDirectory() as d:
            src = os.path.join(d, 'src')
            os.makedirs(src + '/nvidia/gb203/gsp')
            os.makedirs(src + '/other')
            for f in ('nvidia/gb203/gsp/gsp-570.144.bin', 'other/x.bin'):
                open(os.path.join(src, f), 'w').close()
            with open(src + '/WHENCE', 'w') as f:
                f.write('File: a\nLink: nvidia/gb205 -> gb203\nLink: nvidia/again -> gb205\nLink: nvidia/no.bin -> ../other/x.bin\n')
            with open(d + '/list', 'w') as f:
                f.write('version 1 abc\n# note\nnvidia/gb20*  # the RTX 50s\n')
            open(d + '/asked', 'w').close()
            subprocess.run([sys.executable, os.path.join(HERE, 'firmware-pick.py'), src, d + '/list', d + '/dest', d + '/asked'], check=True, stdout=subprocess.DEVNULL)
            self.assertTrue(os.path.exists(d + '/dest/nvidia/gb205/gsp/gsp-570.144.bin'))
            self.assertTrue(os.path.exists(d + '/dest/nvidia/again/gsp/gsp-570.144.bin'))
            self.assertFalse(os.path.lexists(d + '/dest/nvidia/no.bin'))


class Coverage(unittest.TestCase):
    def test_a_part_with_and_without_a_driver(self):
        known = [('pci:v00001002d*sv*sd*bc03sc*i*', 'amdgpu'), ('acpi*:PNP0C50:*', 'i2c_hid_acpi (built in)')]
        self.assertEqual(coverage.drivers('pci:v00001002d00001435sv0sd0bc03sc00i00', known), ['amdgpu'])
        self.assertEqual(coverage.drivers('acpi:SYNA2BA6:PNP0C50:', known), ['i2c_hid_acpi (built in)'])
        self.assertEqual(coverage.drivers('usb:v1', known), [])

    def test_every_list_can_be_read(self):
        for f in os.listdir(os.path.join(HERE, 'parts')):
            if f.endswith('.txt'):
                with open(os.path.join(HERE, 'parts', f)) as h:
                    rows = list(coverage.parts(h.read()))
                self.assertTrue(rows)
                for alias, what, _ in rows:
                    self.assertRegex(alias, r'^(pci|usb|hid|acpi|wmi):', f)
                    self.assertTrue(what, alias)


class Sound(unittest.TestCase):
    def test_what_has_a_checksum_isnt_taken_for_a_folder_of_firmware(self):
        with open(os.path.join(HERE, '..', 'firmware.list')) as f:
            pinned = {l.split()[0] for l in f if len(l.split()) == 3 and len(l.split()[2]) == 64}
        self.assertEqual(pinned, pick.SETTINGS)

    def test_the_sound_library_can_read_its_profiles(self):
        # 1.2.13 with 1.2.16.1's profiles ("Syntax 8"): USB sound cards and SoundWire laptops had none
        def version(path, name):
            with open(os.path.join(HERE, '..', path)) as f:
                return tuple(int(n) for n in [l.split()[1] for l in f if l.split()[:1] == [name]][0].split('.'))
        self.assertGreaterEqual(version('recipes/list', 'alsa-lib'), version('firmware.list', 'alsa-ucm-conf'))


class InputRights(unittest.TestCase):
    """parts.d/98-input-rights.sh: which rules stop the build."""

    def stopped(self, name, rule):
        with tempfile.TemporaryDirectory() as r:
            d = r + '/usr/lib/udev/rules.d'
            os.makedirs(d)
            for n, text in (('72-hearth-only-pads.rules', '# ours'), (name, rule)):
                with open(d + '/' + n, 'w') as f:
                    f.write(text + '\n')
            p = subprocess.run(['bash', '-euo', 'pipefail', '-c', '. "$1"', 'x', HERE + '/../parts.d/98-input-rights.sh'], env=dict(os.environ, root=r), stdout=subprocess.PIPE)
            return p.returncode != 0

    def test_what_hands_a_keyboard_to_programs(self):
        # Handheld Daemon's, which did (83-hhd-user.rules: every PC's built-in keyboard and mouse)
        self.assertTrue(self.stopped('83-hhd-user.rules', 'KERNELS=="input[0-9]*", SUBSYSTEMS=="input", ATTRS{phys}=="isa0060*", MODE="0666", TAG+="uaccess"'))
        self.assertTrue(self.stopped('83-x.rules', 'SUBSYSTEM=="input", KERNEL=="event*", TAG+="uaccess"'))
        self.assertTrue(self.stopped('50-x.rules', 'SUBSYSTEM=="input", KERNEL=="event*", MODE="0664"'))
        self.assertTrue(self.stopped('50-x.rules', 'SUBSYSTEM=="input", KERNEL=="js[0-9]*", MODE="0666"'))

        # a keyboard's raw side, after 72-hearth-only-pads.rules could take it back, or to everybody
        self.assertTrue(self.stopped('83-x.rules', 'KERNEL=="hidraw*", ATTRS{idVendor}=="28de", MODE="0660", TAG+="uaccess"'))
        self.assertTrue(self.stopped('60-x.rules', 'KERNEL=="hidraw*", MODE="0666"'))
        with open(HERE + '/udev/72-hearth-only-pads.rules') as f:
            self.assertIn('KERNEL=="hidraw*", ATTRS{bInterfaceClass}=="03", ATTRS{bInterfaceProtocol}=="01", TAG-="uaccess"', f.read())

    def test_what_gives_the_rights_obeys_the_mark(self):
        rule = 'TAG=="uaccess", ENV{MAJOR}!="", RUN{program}+="/usr/lib/elogind/elogind-uaccess-command %N $env{ID_SEAT}"'
        self.assertTrue(self.stopped('73-seat-late.rules', rule))
        with open(HERE + '/../parts.d/60-devices.sh') as f:
            sed = [l.split("'")[1] for l in f if l.startswith('sed') and 'HEARTH_NOBODYS' in l][0]
        for r in (rule, 'TAG=="uaccess", ENV{MAJOR}!="", RUN{builtin}+="uaccess"'):
            made = subprocess.run(['sed', '-E', sed], input=r, stdout=subprocess.PIPE, text=True).stdout
            self.assertIn('ENV{HEARTH_NOBODYS}!="1", RUN{', made)
            self.assertFalse(self.stopped('73-seat-late.rules', made))
        with open(HERE + '/udev/72-hearth-only-pads.rules') as f:
            for l in f:
                if 'TAG-="uaccess"' in l and not l.startswith('#'):
                    self.assertIn('ENV{HEARTH_NOBODYS}="1"', l)

    def raw(self, says, number='0003:00002DC8:00005200'):
        """What raw-types-keyboard answers about a device with this descriptor."""
        with tempfile.TemporaryDirectory() as r:
            os.makedirs(r + '/hidraw/hidraw0')
            if says is not None:
                with open(r + '/report_descriptor', 'wb') as f:
                    f.write(bytes.fromhex(says))
            with open(r + '/uevent', 'w') as f:
                f.write('DRIVER=hid-generic\nHID_ID=%s\nHID_NAME=x\n' % number)
            return subprocess.run([HERE + '/raw-types-keyboard', r + '/hidraw/hidraw0'], check=False).returncode == 0

    def test_a_keyboards_raw_side_by_what_it_says(self):
        keys = '05010906a101050719e029e715002501750195088102c0'
        many = '050c0901a101850175108102c0' + keys                      # a gaming keyboard's second part: media keys, then every key
        pad = '05010905a101093009318102c0'
        self.assertTrue(self.raw(keys))
        self.assertTrue(self.raw(many))
        self.assertTrue(self.raw(None), 'one that can\'t be read counts as a keyboard')
        self.assertFalse(self.raw(pad))
        self.assertFalse(self.raw(pad + keys), 'a controller whose paddles are keys')
        self.assertFalse(self.raw('0600ff0901a101c0'), 'a keyboard\'s screen')
        self.assertFalse(self.raw(keys, '0005:000028DE:00001106'), 'Valve\'s controller over Bluetooth')
        with open(HERE + '/udev/72-hearth-only-pads.rules') as f:
            self.assertRegex(f.read(), r'KERNEL=="hidraw\*", TAG=="uaccess", PROGRAM=="/usr/lib/hearth/raw-types-keyboard %S%p", TAG-="uaccess", ENV\{HEARTH_NOBODYS\}="1"')

    def test_what_is_all_right(self):
        # udev's own, and a controller's raw side before ours (ours takes a typing keyboard's back)
        self.assertFalse(self.stopped('50-udev-default.rules', 'SUBSYSTEM=="input", GROUP="input"\nSUBSYSTEM=="input", KERNEL=="js[0-9]*", MODE="0664"'))
        self.assertFalse(self.stopped('60-x.rules', 'KERNEL=="hidraw*", ATTRS{idVendor}=="28de", MODE="0660", TAG+="uaccess"'))


class ForDebian(unittest.TestCase):
    """for-debian/: the same as init/src/touch.rs and modules.rs, which have tests of their own."""

    def touch(self, bios, arg=()):
        with tempfile.TemporaryDirectory() as r:
            os.makedirs(r + '/sys/class/dmi/id')
            os.makedirs(r + '/sys/bus/i2c/devices')
            with open(r + '/sys/class/dmi/id/bios_version', 'w') as f:
                f.write(bios + '\n')
            for bus, part, switch in (('i2c-7', 'i2c-ELAN0001:00', True), ('i2c-7', 'i2c-GTCH7503:00', True), ('i2c-6', 'i2c-ELAN0000:00', True), ('i2c-5', 'i2c-DLGS7219:00', False), ('i2c-5', 'i2c-10EC5682:00', False)):
                real = '%s/sys/devices/%s/%s' % (r, bus, part)
                os.makedirs(real + '/firmware_node' + ('/power_resources_D0/LNXPOWER:01' if switch else ''))
                os.symlink(real, r + '/sys/bus/i2c/devices/' + part)
            subprocess.run(['bash', HERE + '/for-debian/hearth-chromebook-touch', *arg], env=dict(os.environ, ROOT=r), check=True, stderr=subprocess.DEVNULL)
            try:
                with open(r + '/sys/bus/i2c/drivers_probe') as f:
                    return f.read().split()
            except FileNotFoundError:
                return []

    def test_only_a_chromebooks_shared_touchscreens_are_tried(self):
        # (each write replaces the one before in this pretend folder: the last one tried is what's left)
        self.assertEqual(self.touch('Google_Bloog.11297.349.0'), ['i2c-GTCH7503:00'])
        self.assertEqual(self.touch('Google_Bloog.11297.349.0', ['pre', 'suspend']), [])
        self.assertEqual(self.touch('F.42'), [])

    def test_the_same_sound_chips_as_in_rust(self):
        with open(HERE + '/for-debian/50-hearth-chromebook-sound.rules') as f:
            rule = [l for l in f if not l.startswith('#')][0]
        with open(HERE + '/../init/src/modules.rs') as f:
            rust = f.read().split('SOF_CHROMEBOOKS: &[&str] = &[')[1].split('];')[0]
        self.assertEqual(rule.split('ATTR{device}=="')[1].split('"')[0].split('|'), [w.strip(' "') for w in rust.replace('\n', '').split(',') if w.strip()])


if __name__ == '__main__':
    unittest.main()

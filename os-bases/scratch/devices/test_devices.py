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


if __name__ == '__main__':
    unittest.main()

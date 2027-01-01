"""A Wi-Fi saved on one PC works on another, from the same stick (Jan 1: the laptop's saved network couldn't be joined on the Nvidia PC)."""
import os
import subprocess
import tempfile
import unittest

TOOL = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'os/system_files/usr/libexec/nimbus/hearth-wifi-anywhere')
WIFI = '[connection]\nid=%s\ntype=wifi\ninterface-name=%s\n\n[wifi]\nmode=%s\nssid=x\n\n[wifi-security]\npsk=kept as it is\n'


class Anywhere(unittest.TestCase):
    def test_only_a_name_that_is_not_here_goes(self):
        with tempfile.TemporaryDirectory() as d:
            net, here = os.path.join(d, 'saved'), os.path.join(d, 'here')
            os.makedirs(net)
            os.makedirs(os.path.join(here, 'wlp5s0'))
            texts = {'Home': WIFI % ('Home', 'wlp1s0', 'infrastructure'), 'Here': WIFI % ('Here', 'wlp5s0', 'infrastructure'), 'Shared': WIFI % ('Shared', 'wlp1s0', 'ap'),
                     'Cable': '[connection]\ntype=ethernet\ninterface-name=eth9\n'}
            for n, t in texts.items():
                with open(os.path.join(net, n + '.nmconnection'), 'w') as f:
                    f.write(t)
                os.chmod(f.name, 0o600)
            for _ in range(2):
                self.assertEqual(subprocess.run(['sh', TOOL, net, here]).returncode, 0)
            read = lambda n: open(os.path.join(net, n + '.nmconnection')).read()
            self.assertEqual(read('Home'), texts['Home'].replace('interface-name=wlp1s0\n', ''))
            self.assertEqual(os.stat(os.path.join(net, 'Home.nmconnection')).st_mode & 0o777, 0o600)
            for n in ('Here', 'Shared', 'Cable'):
                self.assertEqual(read(n), texts[n], n)
            self.assertEqual(len(os.listdir(net)), 4)

    def test_nothing_saved_yet(self):
        self.assertEqual(subprocess.run(['sh', TOOL, '/nowhere', '/nowhere']).returncode, 0)


if __name__ == '__main__':
    unittest.main()

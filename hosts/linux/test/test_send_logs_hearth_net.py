"""Send logs (hearth-core logs.rs, LINK_SH) lists the Hearth network (the owner, Dec 11, 2026: everything on the Hearth
network): on, running, its setup and each of your devices with connected and direct or relay, by name only: never an
address. Tailscale only while it's there."""
import json
import pathlib
import re
import subprocess
import sys
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]


def link_sh():
    src = (ROOT / 'hosts' / 'hearth-core' / 'src' / 'logs.rs').read_text()
    return re.search(r'pub const LINK_SH: &str = r##"(.*?)"##;', src, re.S).group(1)


def summary_py():
    return re.search(r"python3 -c '\n(.*?)\n' 2>/dev/null", link_sh(), re.S).group(1)


class SendLogs(unittest.TestCase):
    def run_it(self, text):
        return subprocess.run([sys.executable, '-c', summary_py()], input=text, capture_output=True, text=True, timeout=20).stdout

    def test_the_hearth_network_by_name_never_an_address(self):
        st = {'on': True, 'running': True, 'setup': 'ready', 'names': True, 'clash': None, 'address': '10.77.4.9', 'host': 'nvidia-pc.hearth',
              'peers': [{'id': 'a', 'name': 'ROG Ally', 'host': 'rog-ally.hearth', 'address': '10.77.8.1', 'connected': True, 'relay': False},
                        {'id': 'b', 'name': 'Laptop', 'host': 'laptop.hearth', 'address': '10.77.8.2', 'connected': False, 'relay': None},
                        {'id': 'c', 'name': 'TV', 'host': 'tv.hearth', 'address': '10.77.8.3', 'connected': True, 'relay': True}]}
        out = self.run_it('hearth-link: a line first\n' + json.dumps(st) + '\n')
        self.assertIn('on: True, running: True, setup: ready', out)
        self.assertIn('rog-ally.hearth: connected (direct)', out)
        self.assertIn('laptop.hearth: not connected', out)
        self.assertIn('tv.hearth: connected (relay)', out)
        self.assertNotIn('10.77', out, 'no addresses in a log')

    def test_no_answer_says_so(self):
        self.assertIn("did not answer", self.run_it(''))
        self.assertIn("did not answer", self.run_it('not json'))

    def test_the_section_order(self):
        sh = link_sh()
        self.assertLess(sh.index('--- The Hearth network'), sh.index("--- Tailscale (while it's there)"))
        self.assertNotIn("'", summary_py(), 'no single quote inside the shell-quoted script')


if __name__ == '__main__':
    unittest.main()

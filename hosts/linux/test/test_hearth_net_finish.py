#!/usr/bin/env python3
"""Finishing the move onto the Hearth network (docs/TAILSCALE-MOVE.md, "Where it stands", Dec 19, 2026): the parts
that meet between the helpers and Hearth Link, with their units and names checked where they meet.

- hearth-link-settings: the new calls (net-auto, net-wake, files-status, files-receive, files-send) say exactly what
  Hearth Link takes (on: true/false, peer by id or .hearth name, an absolute path), and nothing odd gets through.
- hearth_net.py: where a service of your devices is looked for (this PC, then each device by its .hearth name, then its
  10.77 address; the port given, never another); sending a file goes to Hearth Link's files.send and waits.
- hearth-server-mode: the ad blocker's per-device switches for your Hearth network devices, by their 10.77 address
  (what AdGuard sees them ask from), one row each (no Tailscale row twice), paused minutes from seconds.
- hearth_netshares.py: Hearth Files › Network shows and opens your PCs by their .hearth names.
- hearth-home-server: sending a file to a Hearth network device goes through Hearth Link, not Taildrop.
- Hearth Link's Config: the new settings (networkAuto, filesReceive) are kept by name as Settings writes them."""
import importlib.machinery
import importlib.util
import json
import os
import pathlib
import re
import stat
import sys
import tempfile
import time
import unittest
from unittest import mock

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
sys.path.insert(0, str(SHELL))


def load(name, path):
    loader = importlib.machinery.SourceFileLoader(name, str(path))
    spec = importlib.util.spec_from_loader(name, loader)
    m = importlib.util.module_from_spec(spec)
    loader.exec_module(m)
    return m


LS = load('hearth_link_settings_t', SHELL / 'hearth-link-settings')
N = load('hearth_net_t', SHELL / 'hearth_net.py')
NS = load('hearth_netshares_t', SHELL / 'hearth_netshares.py')

PEERS = [{'name': 'chris-hearth', 'host': 'chris-hearth.hearth', 'address': '10.77.203.88', 'online': True, 'relay': False, 'via': 'hearth'},
         {'name': 'chris-hearth-legiongo', 'host': 'chris-hearth-legiongo.hearth', 'address': '10.77.118.7', 'online': False, 'relay': None, 'via': 'hearth'},
         {'name': 'iphone172', 'host': 'iphone172.tail0e2082.ts.net', 'address': '100.1.2.9', 'online': True, 'relay': None, 'via': 'tailscale'}]


class LinkSettingsCalls(unittest.TestCase):
    def test_the_new_calls_are_what_hearth_link_takes(self):
        self.assertEqual(LS.request(['net-auto', 'on']), ('net.auto', {'on': True}))
        self.assertEqual(LS.request(['net-auto', 'off']), ('net.auto', {'on': False}))
        self.assertEqual(LS.request(['net-wake', 'chris-hearth.hearth']), ('net.wake', {'peer': 'chris-hearth.hearth'}))
        self.assertEqual(LS.request(['files-status']), ('files.status', {}))
        self.assertEqual(LS.request(['files-receive', 'off']), ('files.receive', {'on': False}))
        self.assertEqual(LS.request(['files-send', 'a1' * 16, '/home/chris/notes.txt']), ('files.send', {'peer': 'a1' * 16, 'path': '/home/chris/notes.txt'}))

    def test_nothing_odd_gets_through(self):
        for bad in (['files-send', 'chris-hearth', 'notes.txt'], ['net-wake', '../x'], ['net-wake', '-rf'], ['files-receive', 'maybe'], ['net-auto']):
            with self.assertRaises(Exception, msg=bad):
                LS.request(bad)

    def test_a_picked_file_is_sent_and_nothing_picked_sends_nothing(self):
        with mock.patch.object(LS, 'pick_file', return_value=''), mock.patch('builtins.print') as p:
            self.assertEqual(LS.main(['x', 'files-send', 'chris-hearth']), 0)
        self.assertEqual(json.loads(p.call_args[0][0]), {'cancelled': True})


class ServiceUrls(unittest.TestCase):
    def test_this_pc_then_each_device_by_hearth_name_then_address(self):
        u = N.urls(8191, plist=PEERS)
        self.assertEqual(u[0], ('this PC', 'http://127.0.0.1:8191'))
        self.assertEqual(u[1:3], [('chris-hearth', 'http://chris-hearth.hearth:8191'), ('chris-hearth', 'http://10.77.203.88:8191')])
        # a Hearth network device that isn't connected is skipped; Tailscale's (while it's there) come after
        self.assertNotIn('chris-hearth-legiongo', [n for n, _ in u])
        self.assertEqual(u[-1], ('iphone172', 'http://100.1.2.9:8191'))
        # the port is the one asked for, every time (Jellyfin's 8096, Ollama's 11434)
        self.assertTrue(all(x.endswith(':8096') for _, x in N.urls(8096, plist=PEERS)))
        self.assertTrue(all(x.endswith(':11434') for _, x in N.urls(11434, include_self=False, plist=PEERS)))

    def test_sending_a_file_asks_hearth_link_and_waits(self):
        d = tempfile.mkdtemp()
        calls = os.path.join(d, 'calls')
        fake = os.path.join(d, 'hearth-link')
        with open(fake, 'w') as f:
            f.write('#!/usr/bin/python3\nimport json, sys\nopen(%r, "a").write(json.dumps(sys.argv[1:]) + "\\n")\n'
                    'a = json.loads(sys.argv[3])\n'
                    'print(json.dumps({"state": "sent", "saved": "notes.txt"} if a["peer"] == "chris-hearth.hearth" else {"error": "Files go only to your own devices: pick one of them"}))\n'
                    'sys.exit(0 if a["peer"] == "chris-hearth.hearth" else 1)\n' % calls)
        os.chmod(fake, os.stat(fake).st_mode | stat.S_IEXEC)
        with mock.patch.dict(os.environ, {'PATH': d + os.pathsep + os.environ.get('PATH', '')}):
            r = N.send_file('chris-hearth.hearth', 'notes.txt')
            with self.assertRaises(RuntimeError) as e:
                N.send_file('dad-hearth', '/tmp/x')
        self.assertEqual(r['saved'], 'notes.txt')
        self.assertIn('only to your own devices', str(e.exception))
        with open(calls) as f:
            first = json.loads(f.readline())
        self.assertEqual(first[:2], ['call', 'files.send'])
        a = json.loads(first[2])
        self.assertEqual(a, {'peer': 'chris-hearth.hearth', 'path': os.path.abspath('notes.txt'), 'wait': True})


class AdBlockerDevices(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.m = load('hearth_server_mode_net_t', SHELL / 'hearth-server-mode')

    def status(self, devices=None):
        return {'ads': {'on': True, 'devices': devices or {}, 'view': {'devices': [
            {'id': 'chris-hearth-laptop', 'name': 'chris-hearth-laptop (this PC)', 'where': '', 'on': True, 'state': 'Using it'},
            {'id': 'chris-hearth', 'name': 'chris-hearth · over Tailscale', 'where': '', 'on': True, 'state': 'Using it'},
            {'id': 'iphone172', 'name': 'iphone172 · over Tailscale', 'where': '', 'on': True, 'state': 'Using it'},
            {'id': 'lan', 'name': 'Everything else on your Wi-Fi', 'on': True, 'state': 'Through the router'}]}}}

    def test_each_hearth_network_device_has_its_own_switch_by_its_address(self):
        now = 1_796_500_000
        st = self.m.with_hearth_devices(self.status({'10.77.118.7': {'on': True, 'pausedUntil': now + 1800}, '10.77.203.88': {'on': False}}), plist=PEERS, now=now)
        rows = st['ads']['view']['devices']
        self.assertEqual([r['id'] for r in rows], ['chris-hearth-laptop', '10.77.203.88', '10.77.118.7', 'iphone172', 'lan'])
        by = {r['id']: r for r in rows}
        self.assertEqual(by['10.77.203.88']['name'], 'chris-hearth · over the Hearth network')
        self.assertEqual(by['10.77.203.88']['state'], 'Off')
        self.assertFalse(by['10.77.203.88']['on'])
        # paused for 30 minutes: pausedUntil is in seconds (never read as milliseconds)
        self.assertEqual(by['10.77.118.7']['state'], 'Paused for 30 min')
        # the helper's own by-address switch takes the id as it is
        self.assertEqual(self.m.DNS_ACTIONS['device'], 3)
        self.assertTrue(re.match(r'^[A-Za-z0-9._-]{1,63}$', '10.77.203.88'))

    def test_nothing_changes_without_the_hearth_network(self):
        st = self.status()
        self.assertEqual(self.m.with_hearth_devices(st, plist=[]), st)
        self.assertEqual(self.m.with_hearth_devices({}, plist=PEERS), {})


class FilesNetwork(unittest.TestCase):
    HN = {'running': True, 'host': 'chris-hearth-laptop.hearth', 'peers': [
        {'name': 'chris-hearth', 'host': 'chris-hearth.hearth', 'address': '10.77.203.88', 'connected': True}]}

    def test_your_pcs_are_shown_and_opened_by_their_hearth_names(self):
        ts = NS.with_hearth_network({}, self.HN)
        self.assertEqual(ts['hearthHosts'], {'chris-hearth': 'chris-hearth.hearth'})
        self.assertEqual(ts['self'], 'chris-hearth-laptop.hearth')
        devs = NS.with_hearth_names([{'id': 'a', 'name': 'chris-hearth', 'online': True, 'home': 'chris-hearth.local', 'away': 'chris-hearth.tail4f2a.ts.net',
                                      'shares': [{'name': 'Media', 'reach': 'tailscale'}]}], ts)
        self.assertEqual(devs[0]['away'], 'chris-hearth.hearth')
        side = NS.sidebar({'devices': devs, 'tailscale': {'running': True}})
        self.assertEqual(side[0]['label'], 'chris-hearth.hearth')
        self.assertEqual(side[0]['sub'], 'chris-hearth · Online')
        self.assertEqual(side[1]['net']['away'], 'chris-hearth.hearth')
        self.assertIn('Your devices only', side[1]['sub'])
        # away from home it's opened by its .hearth name
        self.assertEqual(NS.choose_address(side[1]['net'], lambda h: False, True), ('chris-hearth.hearth', 'away'))

    def test_without_the_hearth_network_nothing_changes(self):
        devs = [{'id': 'a', 'name': 'chris-hearth', 'away': 'chris-hearth.tail4f2a.ts.net', 'shares': []}]
        self.assertEqual(NS.with_hearth_names(devs, {}), devs)


class HomeServerSend(unittest.TestCase):
    def test_a_hearth_network_device_gets_it_through_hearth_link_not_taildrop(self):
        src = (SHELL / 'hearth-home-server').read_text()
        body = src[src.index('def ts_send('):src.index('def wired_cards(')]
        self.assertLess(body.index('hearth_net.send_file'), body.index("ts(['file', 'cp'"))
        self.assertIn("'via': 'hearth'", body)


class MantelPage(unittest.TestCase):
    def test_no_function_is_hidden_by_a_property_of_the_same_name(self):
        """SetHearthNet.qml had `property var found` (exit-find) and `function found(id)`: the property won, every
        call threw, and every device showed no state and no address (CI picture hn-1-on, Dec 19)."""
        q = (SHELL / 'SetHearthNet.qml').read_text()
        props = set(re.findall(r'^\s*(?:readonly\s+)?property\s+\w+\s+(\w+)', q, re.M))
        funcs = set(re.findall(r'^\s*function\s+(\w+)\s*\(', q, re.M))
        self.assertEqual(props & funcs, set())
        self.assertIn('page.checkedOf(d.id)', q)


class LinkConfigNames(unittest.TestCase):
    def test_settings_names_match_hearth_links(self):
        st = (ROOT / 'hosts/hearth-link/src/state.rs').read_text()
        self.assertIn('pub network_auto: Option<bool>', st)
        self.assertIn('pub files_receive: bool', st)
        # camelCase on disk, as everything else in config.json
        self.assertIn('rename_all = "camelCase"', st)
        self.assertIn('"networkAuto"', st)
        self.assertIn('"filesReceive"', st)
        net = (ROOT / 'hosts/hearth-link/src/net.rs').read_text()
        self.assertIn('"net.wake.help"', net)
        self.assertIn('"net.auto"', net)
        files = (ROOT / 'hosts/hearth-link/src/files.rs').read_text()
        self.assertIn('home.join("Downloads").join(FOLDER)', files)
        self.assertIn('pub const FOLDER: &str = "Hearth Link";', files)


if __name__ == '__main__':
    unittest.main()

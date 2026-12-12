#!/usr/bin/env python3
"""hearth_net.py (docs/TAILSCALE-MOVE.md): your devices from the Hearth network first, Tailscale's only for what the
Hearth network doesn't have, and "Your devices only" letting in both networks' addresses and nothing else."""
import importlib.util
import json
import os
import pathlib
import tempfile
import unittest

SHELL = pathlib.Path(__file__).resolve().parents[1] / 'desktop/shell'
spec = importlib.util.spec_from_file_location('hearth_net', SHELL / 'hearth_net.py')
N = importlib.util.module_from_spec(spec)
spec.loader.exec_module(N)

HEARTH = {'on': True, 'running': True, 'address': '10.77.218.148', 'host': 'chris-hearth.hearth', 'peers': [
    {'id': 'a', 'name': 'chris-hearth-laptop', 'host': 'chris-hearth-laptop.hearth', 'address': '10.77.1.2', 'connected': True, 'relay': False},
    {'id': 'b', 'name': 'dad-hearth', 'host': 'dad-hearth.hearth', 'address': '10.77.3.4', 'connected': False, 'relay': None}]}
TS = {'BackendState': 'Running', 'Self': {'HostName': 'chris-hearth', 'UserID': 1, 'TailscaleIPs': ['100.72.99.97']}, 'Peer': {
    'k1': {'HostName': 'dad-hearth', 'DNSName': 'dad-hearth.tail0e2082.ts.net.', 'TailscaleIPs': ['100.1.2.3'], 'Online': True, 'UserID': 1},
    'k2': {'HostName': 'iphone172', 'DNSName': 'iphone172.tail0e2082.ts.net.', 'TailscaleIPs': ['100.1.2.9'], 'Online': True, 'UserID': 1},
    'k3': {'HostName': 'someone-else', 'DNSName': 'x.ts.net.', 'TailscaleIPs': ['100.9.9.9'], 'Online': True, 'UserID': 2}}}


class HearthNet(unittest.TestCase):
    def use(self, net=None, ts=None):
        d = tempfile.mkdtemp()
        if net is not None:
            pathlib.Path(d, 'net.json').write_text(json.dumps(net))
        if ts is not None:
            pathlib.Path(d, 'tailscale.json').write_text(json.dumps(ts))
        os.environ['HEARTH_NET_FIXTURE'] = d
        self.addCleanup(os.environ.pop, 'HEARTH_NET_FIXTURE', None)

    def test_the_hearth_network_first_and_tailscale_only_for_the_rest(self):
        self.use(HEARTH, TS)
        p = N.peers()
        self.assertEqual([(x['name'], x['via']) for x in p], [('chris-hearth-laptop', 'hearth'), ('dad-hearth', 'hearth'), ('iphone172', 'tailscale')])
        self.assertNotIn('someone-else', [x['name'] for x in p], "another account's device is never yours")

    def test_only_tailscale_still_works(self):
        self.use({}, TS)
        self.assertEqual([x['via'] for x in N.peers()], ['tailscale', 'tailscale'])
        self.assertEqual(N.me()['via'], 'tailscale')

    def test_only_the_hearth_network(self):
        self.use(HEARTH, {})
        self.assertEqual(N.me(), {'name': 'chris-hearth', 'host': 'chris-hearth.hearth', 'address': '10.77.218.148', 'via': 'hearth'})
        self.assertEqual(N.name_of('10.77.3.4'), 'dad-hearth')

    def test_neither_is_never_an_error(self):
        self.use({}, {})
        self.assertEqual(N.peers(), [])
        self.assertEqual(N.me(), {})
        self.use({'running': 'garbage', 'peers': 'x'}, {'Peer': 5})
        self.assertEqual(N.peers(), [])

    def test_your_devices_only(self):
        for a in ('10.77.0.5', '100.72.99.97', 'fd7a:115c:a1e0::5'):
            self.assertTrue(N.reach_ok(a), a)
        for a in ('192.168.1.5', '8.8.8.8', '10.78.0.1', 'not an address', ''):
            self.assertFalse(N.reach_ok(a), a)


if __name__ == '__main__':
    unittest.main()

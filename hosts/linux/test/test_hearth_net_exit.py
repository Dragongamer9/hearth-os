"""hearth-net-exit (hosts/hearth-link/system/hearth-net-exit): the root half of "Use my home internet" on the Hearth
network. Run against a pretend system (ip, nft, iptables, firewall-cmd, resolvectl and /proc are fakes here): nothing
on this machine is ever touched."""
import importlib.machinery
import importlib.util
import ipaddress
import json
import os
import pathlib
import tempfile
import unittest
from unittest import mock

ROOT = pathlib.Path(__file__).resolve().parents[3]
HELPER = ROOT / 'hosts' / 'hearth-link' / 'system' / 'hearth-net-exit'


def load():
    loader = importlib.machinery.SourceFileLoader('hearth_net_exit', str(HELPER))
    spec = importlib.util.spec_from_loader('hearth_net_exit', loader)
    m = importlib.util.module_from_spec(spec)
    loader.exec_module(m)
    return m


class Sys:
    """A pretend PC: its rules, table 7710, nftables tables, iptables' FORWARD chain, firewalld and resolved."""

    def __init__(self, v6=True, fail=None, iptables_drop=False, firewalld=None, resolvectl=True, nft=True):
        self.rules = {'4': [], '6': []}
        self.table = {'4': [], '6': []}
        self.nft = set()
        self.nft_text = ''
        self.ipt = []
        self.ipt_drop = iptables_drop
        self.firewalld = firewalld     # None: not running; else the zone hearth0 is in ('' for none)
        self.dns = None
        self.ran = []
        self.fail = fail or (lambda argv: False)
        self.v6 = v6
        self.progs = {'ip', 'iptables' if iptables_drop is not None else '', 'nft' if nft else '', 'resolvectl' if resolvectl else '',
                      'firewall-cmd' if firewalld is not None else ''}

    def have(self, prog):
        return prog in self.progs

    def run(self, argv, input=None):
        self.ran.append(list(argv))
        if self.fail(argv):
            return 2, '', 'RTNETLINK answers: Operation not permitted'
        a = list(argv)
        if a[:2] == ['timeout', '10']:
            a = a[2:]
        if a[0] == 'ip':
            return self.ip(a[1:])
        if a[0] == 'nft':
            if a[1:] == ['-f', '-']:
                self.nft.add('hearth_exit')
                self.nft_text = input
                return 0, '', ''
            if a[1:3] == ['delete', 'table']:
                if a[4] in self.nft:
                    self.nft.discard(a[4])
                    return 0, '', ''
                return 1, '', 'No such file or directory'
            if a[1:3] == ['list', 'table']:
                return (0, 'table', '') if a[4] in self.nft else (1, '', 'no such table')
        if a[0] == 'iptables':
            if a[1] == '-S':
                return 0, '-P FORWARD %s\n' % ('DROP' if self.ipt_drop else 'ACCEPT'), ''
            spec = a[3:] if a[1] == '-D' else a[4:]
            if a[1] == '-I':
                self.ipt.insert(0, spec)
                return 0, '', ''
            if a[1] == '-D':
                if spec in self.ipt:
                    self.ipt.remove(spec)
                    return 0, '', ''
                return 1, '', 'Bad rule'
        if a[0] == 'firewall-cmd':
            if self.firewalld is None:
                return 252, 'not running', ''
            if a[1] == '--state':
                return 0, 'running', ''
            if a[1].startswith('--get-zone-of-interface='):
                return (0, self.firewalld + '\n', '') if self.firewalld else (2, 'no zone', '')
            zone = a[1].split('=', 1)[1]
            if a[2].startswith('--add-interface=') or a[2].startswith('--change-interface='):
                self.firewalld = zone
            elif a[2].startswith('--remove-interface='):
                self.firewalld = ''
            return 0, 'success', ''
        if a[0] == 'resolvectl':
            self.dns = dict(self.dns or {}, **{a[1]: a[2:]})
            return 0, '', ''
        return 127, '', 'no such program'

    def ip(self, a):
        if a[0] == '-j':
            if a[2:4] == ['rule', 'list']:
                fam = a[1][1]
                out = []
                for p, dst in self.rules[fam]:
                    r = {'priority': p}
                    if dst:
                        r['dst'], r['dstlen'] = dst.split('/')[0], int(dst.split('/')[1])
                    out.append(r)
                out.append({'priority': 32766, 'table': 'main'})
                return 0, json.dumps(out), ''
            if a[1:4] == ['-4', 'addr', 'show']:
                return 0, json.dumps([{'ifname': 'hearth0', 'addr_info': [{'family': 'inet', 'local': '10.77.41.12'}]}]), ''
        fam = a[0][1]
        if fam == '6' and not self.v6:
            return 2, '', 'IPv6 is disabled'
        if a[1] == 'rule' and a[2] == 'add':
            dst = a[a.index('to') + 1] if 'to' in a else None
            self.rules[fam].append((int(a[a.index('priority') + 1]), dst))
            self.rules[fam].sort(key=lambda r: r[0])
            return 0, '', ''
        if a[1] == 'rule' and a[2] == 'del':
            p = int(a[a.index('priority') + 1])
            dst = a[a.index('to') + 1] if 'to' in a else None
            for r in self.rules[fam]:
                if r[0] == p and (dst is None or r[1] == dst):
                    self.rules[fam].remove(r)
                    return 0, '', ''
            return 2, '', 'No such file or directory'
        if a[1] == 'route' and a[2] == 'replace':
            self.table[fam] = [a[3:a.index('table')]]
            return 0, '', ''
        if a[1] == 'route' and a[2] == 'flush':
            self.table[fam] = []
            return 0, '', ''
        return 2, '', 'unknown'

    def ours(self):
        return self.rules['4'] + self.rules['6']


class Helper(unittest.TestCase):
    def setUp(self):
        self.m = load()
        self.tmp = tempfile.TemporaryDirectory()
        t = pathlib.Path(self.tmp.name)
        (t / 'proc/sys/net/ipv4').mkdir(parents=True)
        (t / 'proc/sys/net/ipv6/conf/all').mkdir(parents=True)
        (t / 'proc/sys/net/ipv4/ip_forward').write_text('0\n')
        (t / 'proc/sys/net/ipv6/conf/all/disable_ipv6').write_text('0\n')
        for p in ('self', '1'):
            (t / 'proc' / p / 'ns').mkdir(parents=True)
            os.symlink('net:[4026531840]', t / 'proc' / p / 'ns' / 'net')
        (t / 'sys/hearth0').mkdir(parents=True)
        (t / 'sys/hearth0/owner').write_text('1000\n')
        self.t = t
        self.m.PROC, self.m.SYS_NET, self.m.STATE_DIR = str(t / 'proc'), str(t / 'sys'), str(t / 'run')
        os.environ.pop('PKEXEC_UID', None)

    def tearDown(self):
        os.environ.pop('PKEXEC_UID', None)
        self.tmp.cleanup()

    def on(self, s, *argv):
        out = []
        with mock.patch.object(self.m, 'run', s.run), mock.patch.object(self.m, 'have', s.have), \
                mock.patch.object(self.m.sys, 'stderr') as err, mock.patch('builtins.print', lambda x: out.append(x)):
            code = self.m.main(['hearth-net-exit'] + list(argv))
            said = ''.join(c.args[0] for c in err.write.call_args_list)
        return code, (json.loads(out[-1]) if out else None), said

    def forward(self):
        return (self.t / 'proc/sys/net/ipv4/ip_forward').read_text().strip()

    # ---------------------------------------------------------------- using another PC's internet

    def test_using_a_pc_sends_everything_but_the_tunnel_itself_through_hearth0(self):
        s = Sys()
        code, out, said = self.on(s, 'use', 'on', '10.77.203.88', '10.77.41.12', '203.0.113.7', '2001:db8::7', '198.51.100.20')
        self.assertEqual(code, 0, said)
        self.assertTrue(out['use'])
        # The relay's and the other PC's real addresses: on the real network, before anything else is looked at.
        self.assertIn((7700, '203.0.113.7/32'), s.rules['4'])
        self.assertIn((7700, '198.51.100.20/32'), s.rules['4'])
        self.assertIn((7700, '2001:db8::7/128'), s.rules['6'])
        # Then the main table without its default route (this network, hearth0's own 10.77, anything close by),
        # then table 7710: the default route through hearth0 from this device's own Hearth address.
        self.assertEqual([p for p, d in s.rules['4'] if d is None], [7740, 7750])
        self.assertIn(['ip', '-4', 'rule', 'add', 'lookup', 'main', 'suppress_prefixlength', '0', 'priority', '7740'], s.ran)
        self.assertIn(['ip', '-4', 'rule', 'add', 'lookup', '7710', 'priority', '7750'], s.ran)
        self.assertEqual(s.table['4'], [['default', 'dev', 'hearth0']])
        self.assertIn(['ip', '-4', 'route', 'replace', 'default', 'dev', 'hearth0', 'table', '7710', 'src', '10.77.41.12'], s.ran)
        # IPv6 to the internet goes nowhere while it's on: no leak around the tunnel.
        self.assertEqual(s.table['6'], [['unreachable', 'default']])
        self.assertEqual(out['ipv6'], 'blocked')
        # The traffic only moves once everything else is in place: the two "lookup 7710" rules come last.
        last = [c for c in s.ran if c[:4] in (['ip', '-4', 'rule', 'add'], ['ip', '-6', 'rule', 'add'])][-2:]
        self.assertTrue(all(c[4:6] == ['lookup', '7710'] for c in last), last)
        # Names: asked of the other PC (which answers .hearth names too).
        self.assertEqual(s.dns['dns'], ['hearth0', '10.77.203.88:5354'])
        self.assertEqual(s.dns['domain'], ['hearth0', '~.', '~hearth'])
        self.assertEqual(s.dns['default-route'], ['hearth0', 'yes'])
        self.assertTrue(out['dns'])

    def test_turning_it_off_takes_every_rule_away_and_names_go_back(self):
        s = Sys()
        self.on(s, 'use', 'on', '10.77.203.88', '10.77.41.12', '203.0.113.7')
        code, out, said = self.on(s, 'use', 'off', '10.77.41.12')
        self.assertEqual(code, 0, said)
        self.assertEqual(s.ours(), [])
        self.assertEqual(s.table, {'4': [], '6': []})
        self.assertEqual(s.dns['dns'], ['hearth0', '10.77.41.12:5354'])
        self.assertEqual(s.dns['domain'], ['hearth0', '~hearth'])
        self.assertEqual(s.dns['default-route'], ['hearth0', 'no'])
        # Without its own address given, it's looked up on hearth0.
        self.on(s, 'use', 'on', '10.77.203.88', '10.77.41.12')
        s.dns = None
        self.assertEqual(self.on(s, 'use', 'off')[0], 0)
        self.assertEqual(s.dns['dns'], ['hearth0', '10.77.41.12:5354'])

    def test_leftovers_from_before_are_cleaned_and_never_doubled(self):
        s = Sys()
        # What a Hearth Link that was killed left behind: rules of ours, table 7710.
        s.rules['4'] = [(7700, '192.0.2.1/32'), (7700, '192.0.2.2/32'), (7740, None), (7750, None)]
        s.rules['6'] = [(7740, None), (7750, None)]
        s.table['4'] = [['default', 'dev', 'hearth0']]
        self.assertEqual(self.on(s, 'use', 'off')[0], 0)
        self.assertEqual(s.ours(), [])
        # On again twice: one set of rules, not two.
        self.on(s, 'use', 'on', '10.77.203.88', '10.77.41.12', '203.0.113.7')
        n = len(s.ours())
        self.on(s, 'use', 'on', '10.77.203.88', '10.77.41.12', '203.0.113.7')
        self.assertEqual(len(s.ours()), n)
        # Rules outside 7700-7799 (Tailscale's, the main table's) are never touched.
        s.rules['4'].append((5270, None))
        self.on(s, 'use', 'off')
        self.assertEqual(s.rules['4'], [(5270, None)])

    def test_a_failed_step_leaves_the_internet_as_it_was(self):
        # The default route through hearth0 can't be added: nothing of it is left.
        s = Sys(fail=lambda a: a[:4] == ['ip', '-4', 'rule', 'add'] and 'suppress_prefixlength' in a)
        code, out, said = self.on(s, 'use', 'on', '10.77.203.88', '10.77.41.12', '203.0.113.7')
        self.assertEqual(code, 1)
        self.assertIn("couldn't be moved", said)
        self.assertEqual(s.ours(), [])
        self.assertEqual(s.table, {'4': [], '6': []})

    def test_the_keep_list_is_brought_up_to_date_new_ones_first(self):
        s = Sys()
        self.on(s, 'use', 'on', '10.77.203.88', '10.77.41.12', '203.0.113.7', '198.51.100.20')
        s.ran.clear()
        code, out, said = self.on(s, 'use', 'keep', '10.77.203.88', '10.77.41.12', '203.0.113.7', '198.51.100.99')
        self.assertEqual(code, 0, said)
        keep = sorted(d for p, d in s.rules['4'] if p == 7700)
        self.assertEqual(keep, ['198.51.100.99/32', '203.0.113.7/32'])
        changes = [c for c in s.ran if c[1:3] in (['-4', 'rule'],) and c[3] in ('add', 'del')]
        self.assertEqual(changes[0][3], 'add', 'the new path is kept before the old one goes')
        # Not using anything: says so, adds nothing.
        self.on(s, 'use', 'off')
        code, out, said = self.on(s, 'use', 'keep', '10.77.203.88', '10.77.41.12', '203.0.113.7')
        self.assertEqual(code, 1)
        self.assertEqual(s.ours(), [])

    def test_without_ipv6_nothing_of_ipv6_is_tried(self):
        (self.t / 'proc/sys/net/ipv6/conf/all/disable_ipv6').write_text('1\n')
        s = Sys(v6=False)
        code, out, said = self.on(s, 'use', 'on', '10.77.203.88', '10.77.41.12', '203.0.113.7', '2001:db8::7')
        self.assertEqual(code, 0, said)
        self.assertEqual(out['ipv6'], 'off')
        self.assertFalse(any(c[1] == '-6' and c[2] == 'rule' and c[3] == 'add' for c in s.ran))

    def test_names_are_left_alone_outside_the_pcs_own_namespace_or_without_resolved(self):
        os.remove(self.t / 'proc/self/ns/net')
        os.symlink('net:[4026532999]', self.t / 'proc/self/ns/net')
        s = Sys()
        code, out, _ = self.on(s, 'use', 'on', '10.77.203.88', '10.77.41.12')
        self.assertEqual(code, 0)
        self.assertFalse(out['dns'])
        self.assertIsNone(s.dns)
        s = Sys(resolvectl=False)
        self.assertFalse(self.on(s, 'use', 'on', '10.77.203.88', '10.77.41.12')[1]['dns'])

    def test_only_hearths_own_addresses_and_plain_addresses_are_taken(self):
        s = Sys()
        for argv in (['use', 'on', '192.168.1.5', '10.77.41.12'], ['use', 'on', '10.77.203.88', '10.77.41.0'],
                     ['use', 'on', '10.77.203.88', '10.77.203.88'], ['use', 'on', '10.77.203.88', '10.77.41.12', '0.0.0.0'],
                     ['use', 'on', '10.77.203.88', '10.77.41.12', '127.0.0.1'], ['use', 'on', '10.77.203.88', '10.77.41.12', '10.77.9.9'],
                     ['use', 'on', '10.77.203.88', '10.77.41.12', '1.2.3.4; reboot'], ['use', 'on', '10.77.203.88', '10.77.41.12', '::'],
                     ['use', 'on', '10.77.203.88'], ['offer', 'maybe'], ['anything'], []):
            code, _, said = self.on(s, *argv)
            self.assertEqual(code, 2, (argv, said))
        too_many = ['203.0.113.%d' % i for i in range(1, 40)]
        self.assertEqual(self.on(s, 'use', 'on', '10.77.203.88', '10.77.41.12', *too_many)[0], 2)
        self.assertEqual(s.ours(), [])
        self.assertFalse(any(c[0] == 'ip' and 'add' in c for c in s.ran))

    def test_only_the_account_whose_device_it_is(self):
        os.environ['PKEXEC_UID'] = '1001'
        s = Sys()
        code, _, said = self.on(s, 'use', 'on', '10.77.203.88', '10.77.41.12')
        self.assertEqual(code, 2)
        self.assertIn("isn't yours", said)
        os.environ['PKEXEC_UID'] = '1000'
        self.assertEqual(self.on(s, 'use', 'on', '10.77.203.88', '10.77.41.12')[0], 0)

    def test_without_the_device_nothing_is_moved(self):
        (self.t / 'sys/hearth0/owner').unlink()
        (self.t / 'sys/hearth0').rmdir()
        s = Sys()
        code, _, said = self.on(s, 'use', 'on', '10.77.203.88', '10.77.41.12')
        self.assertEqual(code, 1)
        self.assertIn('turn the Hearth network on first', said)
        self.assertEqual(s.ours(), [])
        code, _, said = self.on(s, 'offer', 'on')
        self.assertEqual(code, 1)
        self.assertEqual(self.forward(), '0')

    def test_the_plan_never_routes_hearths_own_range_or_this_network_into_the_tunnel(self):
        plan = self.m.plan_use('10.77.203.88', '10.77.41.12', ['203.0.113.7'], True)
        # Only the default route is in table 7710 (and the main table is looked at first without its default):
        # 10.77.0.0/16, this network and any other specific route keep going where they went.
        routes = [c for c in plan if c[2] == 'route']
        self.assertEqual([c[4:6] for c in routes], [['default', 'dev'], ['unreachable', 'default']])
        self.assertTrue(all('10.77.0.0/16' not in ' '.join(c) for c in plan))

    # ---------------------------------------------------------------- carrying your devices' internet

    def test_offering_turns_forwarding_on_and_passes_only_hearth0s_traffic_out(self):
        s = Sys(iptables_drop=False)
        code, out, said = self.on(s, 'offer', 'on')
        self.assertEqual(code, 0, said)
        self.assertEqual(self.forward(), '1')
        self.assertIn('hearth_exit', s.nft)
        t = s.nft_text
        # Replaced as one (the table made, emptied, made again in one nft run).
        self.assertTrue(t.startswith('table inet hearth_exit {}\ndelete table inet hearth_exit\n'))
        self.assertIn('ip saddr 10.77.0.0/16 oifname != "hearth0" masquerade', t)
        self.assertIn('iifname "hearth0" oifname "hearth0" drop', t, 'never from one of your devices to another through here')
        self.assertIn('oifname "hearth0" ct state established,related accept', t)
        self.assertLess(t.index('ct state established,related accept'), t.index('\n    oifname "hearth0" drop'), 'only answers come back in')
        self.assertIn('maxseg size set rt mtu', t)
        self.assertEqual(s.ipt, [], 'iptables left alone when it lets things through')
        st = json.loads(open(os.path.join(self.m.STATE_DIR, 'exit-offer.json')).read())
        self.assertEqual(st['forward'], '0')

    def test_off_puts_forwarding_back_and_takes_everything_away(self):
        s = Sys(iptables_drop=True, firewalld='')
        self.assertEqual(self.on(s, 'offer', 'on')[0], 0)
        self.assertEqual(len(s.ipt), 2, 'a firewall that drops passing traffic gets our two accepts')
        self.assertTrue(all(r[-4:] == ['--comment', 'hearth-exit', '-j', 'ACCEPT'] for r in s.ipt))
        self.assertEqual(s.firewalld, 'trusted')
        # On again: nothing doubled.
        self.assertEqual(self.on(s, 'offer', 'on')[0], 0)
        self.assertEqual(len(s.ipt), 2)
        code, out, said = self.on(s, 'offer', 'off')
        self.assertEqual(code, 0, said)
        self.assertEqual(self.forward(), '0')
        self.assertEqual(s.nft, set())
        self.assertEqual(s.ipt, [])
        self.assertEqual(s.firewalld, '')
        self.assertFalse(os.path.exists(os.path.join(self.m.STATE_DIR, 'exit-offer.json')))

    def test_forwarding_that_was_already_on_stays_on(self):
        (self.t / 'proc/sys/net/ipv4/ip_forward').write_text('1\n')
        s = Sys()
        self.on(s, 'offer', 'on')
        self.on(s, 'offer', 'off')
        self.assertEqual(self.forward(), '1', 'something else (Docker, Tailscale) had it on: left on')

    def test_a_firewall_zone_is_given_back(self):
        s = Sys(firewalld='home')
        self.on(s, 'offer', 'on')
        self.assertEqual(s.firewalld, 'trusted')
        self.on(s, 'offer', 'off')
        self.assertEqual(s.firewalld, 'home')

    def test_a_failed_offer_leaves_nothing_behind(self):
        s = Sys(iptables_drop=True, fail=lambda a: a[:2] == ['iptables', '-I'] and len(a) > 4 and a[4] == '-o')
        code, _, said = self.on(s, 'offer', 'on')
        self.assertEqual(code, 1)
        self.assertIn('iptables', said)
        self.assertEqual(self.forward(), '0')
        self.assertEqual(s.nft, set())
        self.assertEqual(s.ipt, [])
        self.assertFalse(os.path.exists(os.path.join(self.m.STATE_DIR, 'exit-offer.json')))
        s = Sys(nft=False)
        code, _, said = self.on(s, 'offer', 'on')
        self.assertIn('nftables', said)
        self.assertEqual(self.forward(), '0')

    def test_status_is_looked_up(self):
        s = Sys()
        code, st, _ = self.on(s, 'status')
        self.assertEqual((st['offer'], st['use'], st['rules']), (False, False, 0))
        self.on(s, 'offer', 'on')
        self.on(s, 'use', 'on', '10.77.203.88', '10.77.41.12')
        st = self.on(s, 'status')[1]
        self.assertTrue(st['offer'] and st['use'] and st['forwarding'] and st['rules'] > 0)
        # The table gone behind its back (nft flushed): not "offering", whatever the mark says.
        s.nft.clear()
        self.assertFalse(self.on(s, 'status')[1]['offer'])

    def test_nothing_is_run_through_a_shell(self):
        s = Sys(iptables_drop=True, firewalld='')
        self.on(s, 'offer', 'on')
        self.on(s, 'use', 'on', '10.77.203.88', '10.77.41.12', '203.0.113.7')
        self.on(s, 'use', 'off')
        self.on(s, 'offer', 'off')
        self.assertFalse(any(c[0] in ('sh', 'bash') or '-c' in c for c in s.ran))
        src = HELPER.read_text()
        self.assertNotIn('shell=True', src)


class Installed(unittest.TestCase):
    """Hearth Link carries the helper's text and installs it with its own polkit rule (exit.rs)."""

    def test_hearth_link_carries_this_helper(self):
        rs = (ROOT / 'hosts' / 'hearth-link' / 'src' / 'exit.rs').read_text()
        self.assertIn('include_str!("../system/hearth-net-exit")', rs)
        self.assertIn('/var/lib/hearth/net/hearth-net-exit', rs)
        self.assertIn('49-hearth-net-exit.rules', rs)

    def test_it_is_python_and_compiles(self):
        self.assertTrue(HELPER.read_text().startswith('#!/usr/bin/python3\n'))
        compile(HELPER.read_text(), str(HELPER), 'exec')


if __name__ == '__main__':
    unittest.main()

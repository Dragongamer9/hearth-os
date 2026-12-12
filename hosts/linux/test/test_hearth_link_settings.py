"""Tests for hearth-link-settings (Mantel's Settings › Hearth Link) and Hearth Link's pieces outside its crate: the
calls it makes to the service, checked arguments, the code kept off the command line; the Game Mode page and the
images' user service."""
import importlib.machinery
import importlib.util
import json
import pathlib
import subprocess
import unittest
from unittest import mock

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts' / 'linux' / 'desktop' / 'shell'


def load(path, name):
    loader = importlib.machinery.SourceFileLoader(name, str(path))
    spec = importlib.util.spec_from_loader(name, loader)
    m = importlib.util.module_from_spec(spec)
    loader.exec_module(m)
    return m


hls = load(SHELL / 'hearth-link-settings', 'hearth_link_settings')
ID = 'ab' * 32


class Requests(unittest.TestCase):
    def test_simple_commands(self):
        self.assertEqual(hls.request(['status']), ('status', {}))
        self.assertEqual(hls.request(['pair-open']), ('pair.open', {}))
        self.assertEqual(hls.request(['sync']), ('sync.now', {}))

    def test_tailscale_devices_are_yours_family_or_friend(self):
        # one list with Tailscale (the owner, Dec 3): a device's kind by its Tailscale name, nothing else accepted
        self.assertEqual(hls.request(['tailnet-kind', 'Dads-PC', 'family']), ('tailnet.kind', {'host': 'dads-pc', 'relation': 'family'}))
        self.assertEqual(hls.request(['tailnet-now']), ('tailnet.now', {}))
        with self.assertRaises(hls.Fail):
            hls.request(['tailnet-kind', 'dads-pc', 'boss'])
        with self.assertRaises(hls.Fail):
            hls.request(['tailnet-kind', '; rm -rf /', 'mine'])

    def test_join_takes_the_code_from_stdin(self):
        self.assertEqual(hls.request(['join', ID], '123 456\n'), ('pair.join', {'id': ID, 'code': '123456'}))
        self.assertEqual(hls.request(['join', ID + '@https://relay.example.com'], '123456')[1]['id'], ID + '@https://relay.example.com')
        with self.assertRaises(hls.Fail):
            hls.request(['join', ID], '12345')
        with self.assertRaises(hls.Fail):
            hls.request(['join', '; rm -rf /'], '123456')

    def test_short_codes(self):
        # Pairing from somewhere else: the short code on stdin, checked here (no 0/O/1/I/L, the check character).
        self.assertEqual(hls.request(['pair-open-internet']), ('pair.open', {'internet': True}))
        self.assertEqual(hls.request(['join-code'], '234 567 89a9\n'), ('pair.join', {'code': '234-567-89A9'}))
        for bad in ('234-567-89AA', '234-567-89A0', '234-567', '', 'K7M-4QX-92HC-X'):
            with self.assertRaises(hls.Fail):
                hls.request(['join-code'], bad)
        with self.assertRaises(hls.Fail):
            hls.request(['join-code', 'extra'], '234-567-89A9')

    def test_settings_are_checked(self):
        self.assertEqual(hls.request(['set', 'sync', 'off']), ('settings.set', {'sync': False}))
        self.assertEqual(hls.request(['set', 'name', 'Deck']), ('settings.set', {'name': 'Deck'}))
        with self.assertRaises(hls.Fail):
            hls.request(['set', 'streams', '9'])
        with self.assertRaises(hls.Fail):
            hls.request(['set', 'sync', 'maybe'])

    def test_copies(self):
        self.assertEqual(hls.request(['pause', 'a1b2c3d4e5f60718']), ('transfer.pause', {'id': 'a1b2c3d4e5f60718'}))
        with self.assertRaises(hls.Fail):
            hls.request(['resume', '../x'])

    def test_main_calls_the_service_and_prints_one_line(self):
        out = subprocess.CompletedProcess([], 0, stdout='{"me": {"name": "Deck"}}\n', stderr='')
        with mock.patch.object(hls.os.path, 'exists', return_value=True), mock.patch.object(hls.subprocess, 'run', return_value=out) as run, \
             mock.patch('builtins.print') as p:
            self.assertEqual(hls.main(['x', 'status']), 0)
        self.assertEqual(run.call_args[0][0][1:3], ['call', 'status'])
        self.assertEqual(json.loads(p.call_args[0][0])['me']['name'], 'Deck')
        bad = subprocess.CompletedProcess([], 1, stdout='{"error": "Hearth Link isn\'t running"}\n', stderr='')
        with mock.patch.object(hls.os.path, 'exists', return_value=True), mock.patch.object(hls.subprocess, 'run', return_value=bad), \
             mock.patch('builtins.print') as p:
            self.assertEqual(hls.main(['x', 'status']), 1)
        self.assertTrue(p.call_args[0][0].startswith('error: '))


class Wiring(unittest.TestCase):
    def test_mantel_lists_the_page(self):
        s = (SHELL / 'settings-pages.js').read_text()   # Hearth Settings' page registry (the redesign)
        self.assertIn('{ id: "link", file: "SetLink.qml", cat: "link"', s)
        self.assertTrue((SHELL / 'SetLink.qml').exists())

    def test_game_mode_page_and_library_entry(self):
        ui = (ROOT / 'ui' / 'index.html').read_text()
        for needle in ["function pageLink()", "['link','refresh','Hearth Link']", 'data-act="lkGet"', "call('link.status'", "call('link.ui.sync'"]:
            self.assertIn(needle, ui)

    def test_my_devices_and_friends_devices(self):
        # Pairing a friend's device: the last word "friend" (mine: false); without it, one of your devices (the
        # service's default). Only pairing takes it.
        self.assertEqual(hls.request(['pair-open', 'friend']), ('pair.open', {'mine': False}))
        self.assertEqual(hls.request(['pair-open-internet', 'friend']), ('pair.open', {'internet': True, 'mine': False}))
        self.assertEqual(hls.request(['join', ID, 'friend'], '123456'), ('pair.join', {'id': ID, 'code': '123456', 'mine': False}))
        self.assertEqual(hls.request(['join-code', 'friend'], '234-567-89A9'), ('pair.join', {'code': '234-567-89A9', 'mine': False}))
        self.assertNotIn('mine', hls.request(['join', ID], '123456')[1])
        self.assertEqual(hls.request(['make-friend', ID]), ('peer.set', {'id': ID, 'friend': True}))
        for bad in (['make-friend', '; rm -rf /'], ['unpair', ID, 'friend'], ['status', 'friend']):
            with self.assertRaises(hls.Fail):
                hls.request(bad, '123456')
        # Both screens ask, and mark a friend's device and one paired through another of yours.
        ui = (ROOT / 'ui' / 'index.html').read_text()
        for needle in ["function lkWhose(", "{label:'My device'", "{label:'A friend\\'s device'", "'link.pair.open', {mine: as==='mine', as}", "mine: as==='mine', as}",
                       "p.friend ? 'Friend\\'s device · '", "paired through ${esc(p.introducedBy)}", "lkCall('link.peer.set',{id:p.id, relation:'friend'}"]:
            self.assertIn(needle, ui)
        qml = (SHELL / 'SetLink.qml').read_text()
        for needle in ['property string pairAs: "mine"', 'title: "The next device you pair is"', 'page.f(["pair-open"])', 'act.run(page.f(args)', 'p.friend ? "Friend\'s device · "', 'paired through " + modelData.introducedBy']:
            self.assertIn(needle, qml)
        # The service: what a friend's device may ask, and that your devices share their lists.
        fam = (ROOT / 'hosts' / 'hearth-link' / 'src' / 'family.rs').read_text()
        self.assertIn('pub const FRIEND_OPS: &[&str] = &["hello", "ping", "unpair", "games", "manifest", "hashes", "chunks", "offer"];', fam)
        node = (ROOT / 'hosts' / 'hearth-link' / 'src' / 'node.rs').read_text()
        self.assertIn('Some(p) if crate::family::allowed(p, &op) => None', node)
        self.assertIn('"family.sync" => self.clone().family_answer(peer, req).await', node)

    def test_family_members_devices(self):
        # A family member's device (family.rs): pairing's last word "family", whose it is from its menu, a family
        # device's switches, waking it, its remote desktop and Moonlight's PIN (on stdin, never the command line).
        self.assertEqual(hls.request(['pair-open', 'family']), ('pair.open', {'mine': False, 'as': 'family'}))
        self.assertEqual(hls.request(['join-code', 'family'], '234-567-89A9'), ('pair.join', {'code': '234-567-89A9', 'mine': False, 'as': 'family'}))
        self.assertEqual(hls.request(['make-family', ID]), ('peer.set', {'id': ID, 'relation': 'family'}))
        self.assertEqual(hls.request(['make-mine', ID]), ('peer.set', {'id': ID, 'relation': 'mine'}))
        for k in ('status', 'library', 'saves', 'storage', 'backup'):
            self.assertEqual(hls.request(['share', ID, k, 'on']), ('peer.set', {'id': ID, 'shares': {k: True}}))
            self.assertEqual(hls.request(['share', ID, k, 'off']), ('peer.set', {'id': ID, 'shares': {k: False}}))
        self.assertEqual(hls.request(['wake', ID]), ('peer.wake', {'id': ID}))
        self.assertEqual(hls.request(['remote', ID]), ('peer.remote', {'id': ID}))
        self.assertEqual(hls.request(['remote-pin', ID, 'Chris'], ' 4821\n'), ('peer.remote.pin', {'id': ID, 'pin': '4821', 'name': 'Chris'}))
        for bad, stdin in ((['share', ID, 'settings', 'on'], ''), (['share', ID, 'library', 'maybe'], ''), (['remote-pin', ID], '12345'), (['wake', '; reboot'], ''), (['make-family', 'x'], '')):
            with self.assertRaises(hls.Fail):
                hls.request(bad, stdin)
        ui = (ROOT / 'ui' / 'index.html').read_text()
        for needle in ["{label:'A family member\\'s device'", "onOff('library','Share my game library')", "onOff('saves','Back up my saves')",
                       "onOff('storage','Use Hearth Storage (shared folders, the game archive, backups)')", "onOff('backup','Back up this PC')",
                       "call('link.peer.remote',{id:p.id}", "'link.peer.remote.pin'", "'link.peer.wake'", "relation:'family'"]:
            self.assertIn(needle, ui)
        qml = (SHELL / 'SetLink.qml').read_text()
        for needle in ['{ value: "family", label: "A family member\'s device" }', 'title: "Share my game library"', 'title: "Back up my saves"',
                       'title: "Use Hearth Storage (shared folders, the game archive, backups)"', 'title: "Back up this PC"', '["make-family", page.sel]',
                       'title: "Let it see this device\'s status"', '["remote-pin", page.sel]']:
            self.assertIn(needle, qml)
        bridge = (ROOT / 'hosts' / 'hearth-core' / 'src' / 'link.rs').read_text()
        self.assertIn('"peer.remote" | "peer.remote.pin" => call(cmd, a, 45),', bridge)
        fam = (ROOT / 'hosts' / 'hearth-link' / 'src' / 'family.rs').read_text()
        self.assertIn('pub const SWITCHES: &[&str] = &["library", "saves", "storage", "backup"];', fam)

    def test_easy_pairing_in_both_modes(self):
        # Game Mode: the devices on this network to pick, the number pad for the 6-digit code, short codes typed
        # with the same check as the service; Mantel the same.
        ui = (ROOT / 'ui' / 'index.html').read_text()
        for needle in ["mode:'number'", "call('link.pair.join'", "'link.pair.open', {internet:true}", "const LK_ABC = '23456789ABCDEFGHJKMNPQRSTUVWXYZ'", 'Wrong code', 'Paired ✓ with']:
            self.assertIn(needle, ui)
        qml = (SHELL / 'SetLink.qml').read_text()
        for needle in ['"pair-open-internet"', '["join-code"]', 'readonly property string abc: "23456789ABCDEFGHJKMNPQRSTUVWXYZ"', 'Paired ✓ with']:
            self.assertIn(needle, qml)
        rs = (ROOT / 'hosts' / 'hearth-link' / 'src' / 'shortcode.rs').read_text()
        self.assertIn('pub const ALPHABET: &[u8; 31] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";', rs)
        self.assertEqual(hls.ABC, '23456789ABCDEFGHJKMNPQRSTUVWXYZ')

    def test_both_images_install_the_service(self):
        for ed in ('anatase', 'peppermint'):
            b = (ROOT / 'os-bases' / ed / 'build.sh').read_text()
            self.assertIn('ExecStart=/usr/bin/hearth-link serve', b)
            self.assertIn('default.target.wants/hearth-link.service', b)



class HearthNetwork(unittest.TestCase):
    """Settings › Hearth network (docs/mockups/hearth-network): the switch, the check, and the one-time setup run in
    the person's session with the script on stdin."""

    def test_the_calls(self):
        self.assertEqual(hls.request(['net-status']), ('net.status', {}))
        self.assertEqual(hls.request(['net-check']), ('net.check', {}))
        self.assertEqual(hls.request(['net-set', 'on']), ('net.set', {'on': True}))
        self.assertEqual(hls.request(['net-set', 'off']), ('net.set', {'on': False}))
        for bad in (['net-set'], ['net-set', 'maybe'], ['net-status', 'x']):
            with self.assertRaises(hls.Fail):
                hls.request(bad)

    def run_admin(self, what, got, rc=0, err=''):
        calls = []

        def fake(cmd, args, timeout=120):
            calls.append((cmd, args))
            return got if cmd == 'net.setup.script' else {'on': args.get('on'), 'running': args.get('on')}

        ran = []

        def fake_run(argv, **kw):
            ran.append((argv, kw.get('input')))
            return subprocess.CompletedProcess(argv, rc, '', err)

        with mock.patch.object(hls, 'link', fake), mock.patch.object(hls.subprocess, 'run', fake_run):
            return hls.net_admin(what), calls, ran

    GOT = {'run': ['pkexec', '/bin/bash', '-s'], 'script': 'set -eu\necho up\n', 'remove': 'echo gone\n', 'setup': 'needed'}

    def test_setup_runs_the_script_on_stdin_then_turns_it_on(self):
        out, calls, ran = self.run_admin('net-setup', self.GOT)
        self.assertEqual(ran, [(['pkexec', '/bin/bash', '-s'], 'set -eu\necho up\n')])
        self.assertEqual(calls[-1], ('net.set', {'on': True}))
        self.assertTrue(out['running'])
        # Already set up: no password box at all, only the switch.
        out, calls, ran = self.run_admin('net-setup', dict(self.GOT, setup='ready'))
        self.assertEqual(ran, [])
        self.assertEqual(calls[-1], ('net.set', {'on': True}))

    def test_remove_runs_the_other_script_then_turns_it_off(self):
        out, calls, ran = self.run_admin('net-remove', dict(self.GOT, setup='ready'))
        self.assertEqual(ran, [(['pkexec', '/bin/bash', '-s'], 'echo gone\n')])
        self.assertEqual(calls[-1], ('net.set', {'on': False}))

    def test_nothing_else_is_ever_run_as_admin(self):
        # Another command from the service's side is refused, never run.
        for got in (dict(self.GOT, run=['pkexec', '/bin/sh', '-c', 'id']), dict(self.GOT, run=['sudo', 'bash']), dict(self.GOT, script=''), {}):
            with self.assertRaises(hls.Fail):
                self.run_admin('net-setup', got)

    def test_a_closed_password_box_changes_nothing_and_says_so(self):
        with self.assertRaises(hls.Fail) as e:
            self.run_admin('net-setup', self.GOT, rc=126)
        self.assertIn("password wasn't given", str(e.exception))
        with self.assertRaises(hls.Fail) as e:
            self.run_admin('net-setup', self.GOT, rc=1, err='hearth-net: no room\n')
        self.assertIn('no room', str(e.exception))


class UseMyHomeInternet(unittest.TestCase):
    """Settings › Hearth network › Use my home internet (hosts/hearth-link/src/exit.rs): the calls, and the one-time
    setup run in the person's session with the script on stdin before turning either half on."""

    def test_the_calls(self):
        self.assertEqual(hls.request(['exit-status']), ('net.exit.status', {}))
        self.assertEqual(hls.request(['exit-find']), ('net.exit.find', {}))
        self.assertEqual(hls.request(['exit-offer', 'on']), ('net.exit.offer', {'on': True}))
        self.assertEqual(hls.request(['exit-offer', 'off']), ('net.exit.offer', {'on': False}))
        self.assertEqual(hls.request(['exit-use', ID]), ('net.exit.use', {'peer': ID}))
        self.assertEqual(hls.request(['exit-use', 'off']), ('net.exit.use', {'peer': None}))
        for bad in (['exit-offer'], ['exit-offer', 'maybe'], ['exit-use'], ['exit-use', '; reboot'], ['exit-status', 'x'], ['exit-use', ID, 'x']):
            with self.assertRaises(hls.Fail):
                hls.request(bad)

    GOT = {'run': ['pkexec', '/bin/bash', '-s'], 'script': 'set -eu\necho exit\n', 'remove': 'echo gone\n', 'setup': 'needed'}

    def run_main(self, argv, got, rc=0):
        calls, ran, out = [], [], []

        def fake(cmd, args, timeout=120):
            calls.append((cmd, args))
            return got if cmd == 'net.exit.setup.script' else {'ok': cmd}

        def fake_run(a, **kw):
            ran.append((a, kw.get('input')))
            return subprocess.CompletedProcess(a, rc, '', '')

        with mock.patch.object(hls, 'link', fake), mock.patch.object(hls.subprocess, 'run', fake_run), \
                mock.patch.object(hls.os.path, 'exists', lambda p: True), mock.patch('builtins.print', lambda x: out.append(x)):
            code = hls.main(['hearth-link-settings'] + argv)
        return code, calls, ran, out

    def test_turning_it_on_sets_it_up_once_then_turns_it_on(self):
        code, calls, ran, out = self.run_main(['exit-offer', 'on'], self.GOT)
        self.assertEqual(code, 0, out)
        self.assertEqual(ran, [(['pkexec', '/bin/bash', '-s'], 'set -eu\necho exit\n')])
        self.assertEqual(calls[-1], ('net.exit.offer', {'on': True}))
        code, calls, ran, out = self.run_main(['exit-use', ID], dict(self.GOT, setup='ready'))
        self.assertEqual(ran, [], 'already set up: no password box')
        self.assertEqual(calls[-1], ('net.exit.use', {'peer': ID}))

    def test_turning_it_off_never_asks_for_a_password(self):
        for argv in (['exit-offer', 'off'], ['exit-use', 'off']):
            calls, ran = [], []

            def fake_run(a, **kw):
                ran.append(a)
                return subprocess.CompletedProcess(a, 0, '{"use": {"state": "off"}}', '')

            with mock.patch.object(hls.subprocess, 'run', fake_run), mock.patch.object(hls.os.path, 'exists', lambda p: True), \
                    mock.patch('builtins.print', lambda x: None):
                self.assertEqual(hls.main(['hearth-link-settings'] + argv), 0)
            self.assertEqual(len(ran), 1)
            self.assertNotIn('pkexec', ran[0])

    def test_a_closed_password_box_changes_nothing(self):
        code, calls, ran, out = self.run_main(['exit-offer', 'on'], self.GOT, rc=126)
        self.assertEqual(code, 1)
        self.assertIn("password wasn't given", out[-1])
        self.assertNotIn(('net.exit.offer', {'on': True}), calls)

    def test_nothing_else_is_ever_run_as_admin(self):
        for got in (dict(self.GOT, run=['pkexec', '/bin/sh', '-c', 'id']), dict(self.GOT, script=''), {}):
            code, calls, ran, out = self.run_main(['exit-offer', 'on'], got)
            self.assertEqual((code, ran), (1, []))

    def test_both_settings_apps_have_it_on_the_hearth_network_page(self):
        # Red flag 24: Hearth's own section (Hearth › Hearth network), in Mantel's Settings and the Rust Settings app,
        # findable by search ("exit node", "home internet").
        qml = (SHELL / 'SetHearthNet.qml').read_text()
        rs = (ROOT / 'hosts' / 'hearth-ui' / 'apps' / 'settings' / 'src' / 'cats' / 'hnet.rs').read_text()
        for text in ('Your home internet, anywhere', "internet\"", 'Use its internet', 'Your internet went back to normal by itself', 'Stop using it'):
            self.assertIn(text, qml, text)
            self.assertIn(text, rs, text)
        for call in ('"exit-status"', '"exit-find"', '"exit-offer"', '"exit-use"'):
            self.assertIn(call, qml)
        for call in ('"net.exit.status"', '"net.exit.find"', '"net.exit.offer"', '"net.exit.use"', '"net.exit.setup.script"'):
            self.assertIn(call, rs)
        pages = (SHELL / 'settings-pages.js').read_text()
        line = next(l for l in pages.splitlines() if 'id: "hearth-network"' in l)
        self.assertIn('exit node', line)
        self.assertIn('home internet', line)

    def test_its_state_is_asked_again_only_while_one_half_is_on(self):
        # Red flag 19 (no work at rest) and 18 (the real state, the fail-safe as it happens).
        qml = (SHELL / 'SetHearthNet.qml').read_text()
        self.assertIn('running: page.board3 && page.exKnown && (page.offerOn || page.usePeer !== "")', qml)
        rs = (ROOT / 'hosts' / 'hearth-ui' / 'apps' / 'settings' / 'src' / 'cats' / 'hnet.rs').read_text()
        self.assertIn('Msg::ExTick', rs)


if __name__ == '__main__':
    unittest.main()

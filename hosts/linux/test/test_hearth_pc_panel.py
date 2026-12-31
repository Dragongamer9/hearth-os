"""hearth-pc-panel and hearth-tidy: Settings' System, Sound, Network and Bluetooth pages. What's shown is what the system said, every
control on a page does something, and what can't work says why. With HEARTH_PANEL_PAGES=FOLDER each page is written there too, for the
app's own pictures."""
import sys
sys.dont_write_bytecode = True
import importlib.machinery
import importlib.util
import json
import os
import pathlib
import tempfile
import time
import unittest
from unittest import mock

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
MAC = 'AA:BB:CC:DD:EE:0%d'
UUID = '11111111-2222-3333-4444-55555555555%d'


def load(path, name):
    loader = importlib.machinery.SourceFileLoader(name, str(path))
    m = importlib.util.module_from_spec(importlib.util.spec_from_loader(name, loader))
    loader.exec_module(m)
    return m


def rows(blocks):
    return {r['title']: r for b in blocks for r in b.get('card', [])}


def headings(blocks):
    return [b['heading'] for b in blocks if 'heading' in b]


class Pages(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.d = pathlib.Path(d.name)
        env = mock.patch.dict(os.environ, {'XDG_CONFIG_HOME': d.name + '/c', 'XDG_STATE_HOME': d.name + '/s', 'XDG_DATA_HOME': d.name + '/d', 'XDG_CACHE_HOME': d.name + '/k', 'HOME': d.name,
                                           'HEARTH_PANEL_SYS': d.name + '/sys', 'HEARTH_PANEL_PROC': d.name + '/proc', 'HEARTH_PANEL_OS': d.name + '/os-release', 'HEARTH_QUIET_PLUGIN': d.name + '/quiet.so'})
        env.start()
        self.addCleanup(env.stop)
        self.p = load(SHELL / 'hearth-pc-panel', 'hearth_pc_panel_t')
        self.said, self.ran, self.answers = [], [], {}
        self.p.run = self.run_
        self.put('proc/sys/kernel/hostname', 'chris-pc\n')
        self.put('os-release', 'NAME="Hearth"\nVERSION="1.0"\nVERSION_ID="1.0"\n')
        self.p.shutil = mock.Mock(which=lambda n: '/bin/' + n)
        self.p.time = mock.Mock(time=time.time, sleep=lambda s: None)

    def put(self, path, text):
        f = self.d / path
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text(text)
        return f

    def run_(self, cmd, input=None, timeout=0):
        self.ran.append((cmd, input))
        line = ' '.join(cmd)
        for k in sorted(self.answers, key=len, reverse=True):
            if k in line:
                a = self.answers[k]
                a = a(cmd) if callable(a) else a
                return a if isinstance(a, tuple) else (0, a, '')
        return 0, '', ''

    def page(self, name):
        pg = self.p.PAGES[name](self.said.append)
        with mock.patch.object(self.p.threading, 'Thread'):
            pg.open()
        for m in ('N', 'B', 'S'):
            if hasattr(pg, m):
                getattr(pg, m).run = self.run_
                getattr(pg, m).shutil = self.p.shutil
        return pg

    def blocks(self, pg, name=None):
        b = pg.blocks()
        ids = [c['id'] for x in b for r in x.get('card', []) for c in r['controls'] if c['kind'] != 'note']
        self.assertEqual(len(ids), len(set(ids)), 'every control has its own name')
        to = os.environ.get('HEARTH_PANEL_PAGES')
        if to and name:
            pathlib.Path(to).mkdir(parents=True, exist_ok=True)
            (pathlib.Path(to) / (name + '.json')).write_text(json.dumps({'is': 'page', 'blocks': b}))
        return b

    # ---- AI
    def ai(self, may=True):
        self.p.time = mock.Mock(time=lambda: 1798687900.0, localtime=time.localtime, strftime=time.strftime, sleep=lambda s: None)
        app = lambda **k: json.dumps({'apps': [k]})
        self.answers.update({
            'hearth-helper allow': json.dumps({'changes_allowed': may}), 'hearth-helper setup-claude status': json.dumps({'apps': [{'app': 'Claude app', 'installed': True, 'connected': True}, {'app': 'Claude Code', 'installed': False, 'connected': False}]}),
            'hearth-helper setup-chatgpt status': app(app='ChatGPT', installed=True, connected=False), 'hearth-helper setup-grok status': app(app='Grok Build', installed=False, connected=False),
            'hearth-helper ask-first changes': '{"ask_changes": false}', 'hearth-helper ask-first power': '{"ask_power": true}', 'hearth-helper admin-without-asking': '{"admin_without_asking": false}',
            'hearth-helper changes': json.dumps({'readable': True, 'changes': [
                {'id': 'b', 'at': 1798687800, 'what': 'Opened Steam', 'ai': 'Claude', 'undo': {'how': 'nothing', 'why': 'x'}},
                {'id': 'a', 'at': 1798600000, 'what': 'Elden Ring: Proton 9 to Proton 10', 'ai': 'ChatGPT', 'undo': {'how': 'tool', 'tool': 'steam_set_proton', 'args': {}}}]})})
        return self.page('ai')

    def test_ai_is_the_picture(self):
        pg = self.ai()
        b = self.blocks(pg, 'ai')
        r = rows(b)
        self.assertEqual(headings(b), ['Who may', 'What it asks you first', 'What it did'])
        self.assertEqual(list(r), ['Let AI control this PC', 'Claude', 'ChatGPT', 'Grok', 'Command Center, Ithil and Pilot', 'Changing something', 'Admin work', 'Restarting and turning off', 'Opened Steam', 'Elden Ring: Proton 9 to Proton 10'])
        self.assertTrue(r['Let AI control this PC']['controls'][0]['on'])
        self.assertEqual([c['text'] for c in r['Claude']['controls']], ['Connected', 'Disconnect'])
        self.assertEqual([c['text'] for c in r['ChatGPT']['controls']], ['Not connected', 'Connect'])
        self.assertEqual([c['text'] for c in r['Grok']['controls']], ['Not on this PC'])
        self.assertEqual([r[t]['controls'][0]['at'] for t in ('Changing something', 'Admin work', 'Restarting and turning off')], [1, 0, 0])
        self.assertEqual([r[t]['controls'][0]['able'] for t in ('Opened Steam', 'Elden Ring: Proton 9 to Proton 10')], [False, True])

    def test_ai_every_control_asks_the_helper(self):
        pg = self.ai()
        for id, m, cmd in (('may', {'on': False}, 'allow off'), ('join:chatgpt', {}, 'setup-chatgpt on'), ('leave:claude', {}, 'setup-claude off'), ('changes', {'at': 0}, 'ask-first changes on'),
                           ('power', {'at': 1}, 'ask-first power off'), ('admin', {'at': 1}, 'admin-without-asking on'), ('undo:a', {}, 'undo a')):
            self.answers['hearth-helper ' + cmd] = '{"ok": true}'
            pg.did(id, m)
            self.assertIn((['hearth-helper'] + cmd.split(), None), self.ran, id)
        self.assertEqual(len(rows(pg.blocks())), 10)
        pg.did('ours', {})
        self.assertEqual(len(rows(pg.blocks())), 13)
        pg.did('see:hearth-ai', {})
        self.assertEqual(self.said[-1]['run'][-2:], ['--app', 'hearth-ai'])
        self.answers['hearth-helper undo a'] = (2, '{"error": "that change was already taken back"}', '')
        with self.assertRaisesRegex(self.p.Fail, 'already'):
            pg.did('undo:a', {})

    def test_ai_without_the_helper_says_how_to_get_it(self):
        pg = self.ai()
        self.p.shutil = mock.Mock(which=lambda n: None)
        self.assertEqual(list(rows(pg.blocks())), ["The Helper isn't on this PC"])

    # ---- System
    def system(self):
        self.put('proc/cpuinfo', ''.join('processor : %d\nphysical id : 0\ncore id : %d\n\n' % (i, i % 12) for i in range(24)))
        self.put('proc/meminfo', 'MemTotal: 32700000 kB\nMemAvailable: 23262817 kB\n')
        self.put('proc/stat', 'cpu 100 0 0 900 0 0 0 0 0 0\n')
        self.answers.update({'nvidia-smi': 'NVIDIA GeForce RTX 5070, 12282, 3\n', 'hearth-tidy': '{"on": false, "last": 0}',
                             'hearth-power': '{"mode": {"supported": true, "active": "balanced", "available": ["power-saver", "balanced", "performance"]}}'})
        pg = self.page('system')
        pg.desk.view = lambda: {'sleep_after': 30, 'power_button': 'off'}
        pg.desk.set = lambda *a: self.ran.append(a)
        pg.drive = lambda: (412e9, 1000e9)
        pg.blocks()
        self.put('proc/stat', 'cpu 114 0 0 986 0 0 0 0 0 0\n')
        return pg

    def test_system_is_the_picture(self):
        pg = self.system()
        b = self.blocks(pg, 'system')
        r = rows(b)
        self.assertEqual(headings(b), ['Storage', 'Power'])
        self.assertEqual(list(r), ['chris-pc', 'Processor', 'Graphics', 'Memory', 'This PC (C:)', 'Clean up by itself', 'Power mode', 'Go to sleep', 'The power button'])
        self.assertEqual(r['chris-pc']['sub'], 'Brackhorn OS 1.0. Everything is fine.')
        self.assertEqual((r['Processor']['sub'], r['Processor']['controls'][0]['text']), ('12 cores, 24 threads', '14% busy'))
        self.assertEqual((r['Graphics']['sub'], r['Graphics']['controls'][0]['text']), ('Nvidia GeForce RTX 5070, 12 GB', '3% busy'))
        self.assertEqual((r['Memory']['sub'], r['Memory']['controls'][0]['text']), ('32 GB', '9 GB in use'))
        self.assertEqual(r['This PC (C:)']['sub'], '412 GB free of 1 TB')
        sleep = r['Go to sleep']['controls'][0]
        self.assertEqual((sleep['names'][sleep['at']], sleep['names'][-1]), ('30 minutes', 'Never'))
        pw = r['The power button']['controls'][0]
        self.assertEqual(pw['names'][pw['at']], 'Turns the PC off')
        pg.did('sleep', {'at': len(sleep['names']) - 1})
        self.assertIn(('sleep-after', 0), self.ran)
        pg.did('button', {'at': 2})
        self.assertIn(('power-button', 'ask'), self.ran)

    def test_a_stopped_part_or_a_full_drive_isnt_fine(self):
        pg = self.system()
        self.answers['systemctl list-units'] = 'cups.service loaded failed failed Printing\n'
        pg.slow_at = 0
        self.assertIn('1 part of the system stopped', rows(pg.blocks())['chris-pc']['sub'])
        pg.drive = lambda: (10e9, 1000e9)
        self.assertIn('almost full', rows(pg.blocks())['chris-pc']['sub'])

    def test_a_name_is_checked_and_a_no_is_said(self):
        pg = self.system()
        pg.did('rename', {})
        self.assertEqual((self.said[-1]['is'], self.said[-1]['field']['value']), ('dialog', 'chris-pc'))
        for bad in ('', '-x', 'a/b', 'x' * 64):
            with self.assertRaises(self.p.Fail):
                pg.did('name', {'text': bad})
        pg.did('name', {'text': 'game room'})
        self.assertIn((['hostnamectl', 'hostname', 'game-room'], None), self.ran)
        self.answers['hostnamectl'] = (1, '', 'Not authorized')
        with self.assertRaisesRegex(self.p.Fail, 'administrator'):
            pg.did('name', {'text': 'other'})

    def test_cleaning_up_says_what_it_does_first(self):
        pg = self.system()
        pg.did('tidy', {'on': True})
        self.assertIn('90 days', self.said[-1]['text'])
        self.assertFalse(any('on' in c[0][-1:] for c in self.ran if isinstance(c[0], list)))
        pg.did('tidy-yes', {'yes': True})
        self.assertTrue(any(c[0][-1:] == ['on'] for c in self.ran if isinstance(c[0], list)))

    # ---- Sound
    def sound(self):
        vol = lambda n: {'front-left': {'value': round(65536 * n)}, 'front-right': {'value': round(65536 * n)}}
        port = lambda n, a='available': {'active_port': n, 'ports': [{'name': n, 'description': n, 'type': n, 'availability': a}]}
        self.sinks = [{'index': 1, 'name': 'jack', 'description': 'HD Audio Analog Stereo', 'channel_map': 'front-left,front-right', 'volume': vol(.62), 'mute': False, 'properties': {}, **port('Headphones')},
                      {'index': 2, 'name': 'tv', 'description': 'HDMI', 'channel_map': 'front-left,front-right', 'volume': vol(1), 'mute': False, 'properties': {}, **port('HDMI / DisplayPort', 'not available')}]
        self.sources = [{'index': 3, 'name': 'jack.monitor', 'properties': {'device.class': 'monitor'}},
                        {'index': 4, 'name': 'usb', 'description': 'USB microphone Analog Mono', 'volume': vol(.8), 'mute': False, 'properties': {'device.bus': 'usb'}, 'ports': []}]
        inputs = [{'index': 9, 'sink': 1, 'mute': False, 'volume': vol(1), 'properties': {'application.name': 'Steam'}}]
        self.default = 'usb'
        self.answers.update({'list sinks': lambda c: json.dumps(self.sinks), 'list sources': lambda c: json.dumps(self.sources), 'list sink-inputs': json.dumps(inputs),
                             'get-default-sink': 'jack\n', 'get-default-source': lambda c: self.default + '\n'})
        self.put('quiet.so', '')
        pg = self.page('sound')
        self.heard = []
        pg.hear = self.heard.append
        return pg

    def test_sound_is_the_picture(self):
        pg = self.sound()
        b = self.blocks(pg, 'sound')
        self.assertEqual(headings(b), ['Microphone', 'Each app'])
        cards = [x['card'] for x in b if 'card' in x]
        self.assertEqual([[r['title'] for r in c] for c in cards], [['Play sound on', 'Volume', 'Left and right', 'Try it'], ['Listen with', 'Volume', 'Say something', 'Quiet the room'], ['Steam']])
        self.assertEqual(cards[0][0]['controls'][0]['names'], ['Headphones'], 'a screen that is not plugged in is not listed')
        self.assertEqual((cards[0][1]['controls'][0]['says'], cards[0][2]['controls'][0]['says']), ('62', 'Even'))
        self.assertEqual(cards[1][0]['controls'][0]['names'], ['USB microphone'])
        self.assertEqual((cards[2][0]['sub'], cards[2][0]['icon'], cards[2][0]['controls'][0]['says']), ('Playing on Headphones', 'game', '100'))
        self.assertEqual(self.heard, ['usb'])
        pg.did('app:0', {'at': .5})
        self.assertIn((['pactl', 'set-sink-input-volume', '9', '50%'], None), self.ran)

    def test_quiet_the_room_is_a_microphone_and_the_real_one_stays_picked(self):
        pg = self.sound()
        pg.blocks()
        q = self.p.QUIET
        with self.assertRaisesRegex(self.p.Fail, 'stays as it was'):      # it didn't start
            pg.did('quiet', {'on': True})
        self.assertIn((['pactl', 'set-default-source', 'usb'], None), self.ran)
        self.sources.append({'index': 7, 'name': q, 'description': 'Microphone without the room', 'volume': {}, 'properties': {}})
        pg.did('quiet', {'on': True})
        conf = (self.d / 'c/nimbus/quiet-room.conf').read_text()
        self.assertIn('target.object = "usb"', conf)
        self.assertIn('label = hearth_quiet', conf)
        self.default = q
        r = [x for b in pg.blocks() for x in b.get('card', [])]
        self.assertEqual(r[4]['controls'][0]['names'], ['USB microphone'], 'the made one is not in the list')
        self.assertTrue(rows(pg.blocks())['Quiet the room']['controls'][0]['on'])
        pg.did('quiet', {'on': False})
        self.assertEqual(self.ran[-2][0], ['pactl', 'set-default-source', 'usb'])

    def test_no_sound_server_has_a_way_out(self):
        self.answers['pactl info'] = (1, '', 'refused')
        pg = self.sound()
        self.assertEqual(pg.blocks()[0]['card'][0]['controls'][0]['id'], 'sound-again')

    # ---- Network
    def network(self, cable=True, lock='WPA2'):
        self.up = None
        self.answers.update({
            '-f WIFI radio': 'enabled\n', '-f DEVICE,TYPE,STATE,CONNECTION device': ('eth0:ethernet:connected:Wired\n' if cable else '') + 'wlan0:wifi:disconnected:--\nlo:loopback:unmanaged:--\n',
            '-f DEVICE,TYPE,STATE device': 'wlan0:wifi:disconnected\n',
            'connection show': 'Wired:%s:802-3-ethernet:eth0:yes:yes\nHome:%s:802-11-wireless:--:no:yes\nHome 5G:%s:802-11-wireless:--:no:yes\n' % tuple(UUID % i for i in (1, 2, 3)),
            'uuid ' + UUID % 2: 'Home\ninfrastructure\n', 'uuid ' + UUID % 3: 'Home 5G\ninfrastructure\n', 'WIFI-PROPERTIES.AP': 'yes\n',
            'device wifi list': ' :Home:80:WPA2\n :Home 5G:70:WPA2\n :Coffee shop:40:\n' + (' :Neighbour:30:%s\n' % lock if lock else ''),
            'tailscale status': '{"BackendState": "Running"}', 'Powered': '', 'bluetoothctl --timeout 3 show': 'Controller x\n\tPowered: yes\n',
            'connection add': "Connection 'x' (%s) successfully added.\n" % (UUID % 7)})
        self.put('sys/class/net/eth0/speed', '1000\n')
        self.put('sys/class/net/eth0/address', 'aa:bb\n')
        return self.page('network')

    def test_network_is_the_picture(self):
        pg = self.network(lock='')
        b = self.blocks(pg, 'network')
        r = rows(b)
        self.assertEqual(headings(b), ['Wi-Fi networks', 'More'])
        self.assertEqual(list(r), ['Cable', 'Wi-Fi', 'Home', 'Home 5G', 'Coffee shop', 'Your own network', 'VPN', 'Share this PC’s internet', 'Airplane mode'])
        self.assertEqual((r['Cable']['sub'], r['Wi-Fi']['sub']), ('Connected, 1 Gbps', 'On, not needed while the cable is in'))
        self.assertEqual((r['Home']['sub'], [c['text'] for c in r['Home']['controls']]), ('Saved. Joins by itself.', ['Connect', 'Forget']))
        self.assertEqual((r['Coffee shop']['sub'], [c['text'] for c in r['Coffee shop']['controls']]), ('Open: anybody can join, and see what isn’t locked', ['Connect']))
        self.assertEqual((r['Your own network']['controls'][0]['on'], r['VPN']['sub'], r['Airplane mode']['controls'][0]['on']), (True, 'None yet', False))

    def test_a_password_is_never_on_a_command_line(self):
        pg = self.network()
        k = [r['title'] for r in pg.blocks()[2]['card']].index('Neighbour')
        pg.did('join:%d' % k, {})
        self.assertTrue(self.said[-1]['field']['secret'])
        pg.did('wifi-password', {'text': 'short'})
        self.assertIn('8 to 63', self.said[-1]['text'])
        pg.did('wifi-password', {'text': 'correct horse'})
        self.assertFalse(any('correct horse' in ' '.join(c) for c, _ in self.ran))
        self.assertTrue(any(i and 'correct horse' in i for _, i in self.ran))
        self.assertIn(['nmcli', 'connection', 'add', 'type', 'wifi', 'ifname', 'wlan0', 'con-name', 'Neighbour', 'ssid', 'Neighbour', 'wifi-sec.key-mgmt', 'wpa-psk'], [c for c, _ in self.ran])
        # A wrong one is asked again, and nothing half done is left behind.
        self.answers['connection up'] = (4, '', 'Error: Secrets were required, but not provided.')
        pg.password('Neighbour')
        pg.did('wifi-password', {'text': 'wrong one'})
        self.assertIn("didn't work", self.said[-1]['text'])
        self.assertIn(['nmcli', 'connection', 'delete', 'uuid', UUID % 7], [c for c, _ in self.ran])

    def test_airplane_mode_brings_back_only_what_was_on(self):
        pg = self.network()
        pg.blocks()
        pg.did('air', {'on': True})
        self.assertIn(['nmcli', 'radio', 'all', 'off'], [c for c, _ in self.ran])
        self.answers.update({'-f WIFI radio': 'disabled\n', 'bluetoothctl --timeout 3 show': 'Controller x\n\tPowered: no\n'})
        self.assertTrue(rows(pg.blocks())['Airplane mode']['controls'][0]['on'])
        self.p.sio.merge_json(self.p.AIR, {'bluetooth': False})
        self.ran.clear()
        pg.did('air', {'on': False})
        did = [c for c, _ in self.ran]
        self.assertIn(['nmcli', 'radio', 'wifi', 'on'], did)
        self.assertFalse(any('power' in c for c in did))

    def test_what_a_pc_doesnt_have_says_so(self):
        pg = self.network()
        self.answers['-f DEVICE,TYPE,STATE,CONNECTION device'] = 'eth0:ethernet:unavailable:--\n'
        r = rows(pg.blocks())
        self.assertEqual((r['Cable']['sub'], r['Wi-Fi']['sub'], r['Wi-Fi']['controls']), ('Not plugged in', 'This PC has none', []))
        self.assertEqual((r['Share this PC’s internet']['controls'][0]['able'], r['Share this PC’s internet']['sub']), (False, 'This needs Wi-Fi'))

    def test_the_cables_details(self):
        pg = self.network()
        pg.blocks()
        self.answers['uuid ' + UUID % 1] = 'connection.id:Wired\nconnection.type:802-3-ethernet\nIP4.ADDRESS[1]:192.168.1.5/24\nIP4.GATEWAY:192.168.1.1\nIP4.DNS[1]:1.1.1.1\n'
        pg.did('details', {})
        d = self.said[-1]
        self.assertTrue(d['only'])
        self.assertIn('Address: 192.168.1.5\nRouter: 192.168.1.1\nDNS: 1.1.1.1', d['text'])

    # ---- Bluetooth
    def bluetooth(self):
        info = lambda name, icon, on, bat: 'Device x\n\tAlias: %s\n\tIcon: %s\n\tPaired: yes\n\tConnected: %s\n%s' % (name, icon, 'yes' if on else 'no', '\tBattery Percentage: 0x01 (%d)\n' % bat if bat else '')
        self.answers.update({'bluetoothctl --timeout 3 show': 'Controller x\n\tAlias: chris-pc\n\tPowered: yes\n', 'devices Paired': ''.join('Device %s d%d\n' % (MAC % i, i) for i in (1, 2, 3)),
                             'info ' + MAC % 1: info('Headphones', 'audio-headphones', True, 80), 'info ' + MAC % 2: info('Xbox controller', 'input-gaming', True, 55), 'info ' + MAC % 3: info('Keyboard', 'input-keyboard', False, 0)})
        usb = self.d / 'sys/devices/usb1/1-5'
        (usb / '1-5:1.0/bluetooth/hci0').mkdir(parents=True)
        self.wakef = self.put('sys/devices/usb1/1-5/power/wakeup', 'enabled\n')
        (usb / '1-5:1.0/bluetooth/hci0/device').symlink_to(usb / '1-5:1.0')
        (self.d / 'sys/class/bluetooth').mkdir(parents=True)
        (self.d / 'sys/class/bluetooth/hci0').symlink_to(usb / '1-5:1.0/bluetooth/hci0')
        pg = self.page('bluetooth')
        pg.S.cards = lambda: {'cards': [{'name': 'bluez_card.AA', 'active': 'a2dp-sink-aac', 'profiles': [{'name': 'a2dp-sink-aac', 'available': True}, {'name': 'headset-head-unit', 'available': True}]}]}
        pg.S.profile = lambda *a: self.ran.append(a)
        return pg

    def test_bluetooth_is_the_picture(self):
        pg = self.bluetooth()
        b = self.blocks(pg, 'bluetooth')
        r = rows(b)
        self.assertEqual(headings(b), ['Your devices', 'More'])
        self.assertEqual(list(r), ['Bluetooth', 'Add a device', 'Headphones', 'Xbox controller', 'Keyboard', 'Better sound, or the microphone too', 'A controller can wake this PC'])
        self.assertEqual((r['Bluetooth']['sub'], r['Headphones']['sub'], r['Keyboard']['sub']), ('Other devices see this PC as chris-pc', 'Connected, 80% battery', 'Not here right now'))
        self.assertEqual([[c['text'] for c in r[n]['controls']] for n in ('Xbox controller', 'Keyboard')], [['Disconnect', 'Forget'], ['Connect', 'Forget']])
        self.assertEqual([r[n]['icon'] for n in ('Headphones', 'Xbox controller', 'Keyboard')], ['music', 'game', 'keyboard'])
        self.assertEqual((r['Better sound, or the microphone too']['controls'][0]['at'], r['A controller can wake this PC']['controls'][0]['on']), (0, True))
        pg.did('better', {'at': 1})
        self.assertIn(('bluez_card.AA', 'headset-head-unit'), self.ran)

    def test_waking_is_the_real_state_and_the_admin_helper_changes_it(self):
        pg = self.bluetooth()
        self.wakef.write_text('disabled\n')
        self.assertFalse(rows(pg.blocks())['A controller can wake this PC']['controls'][0]['on'])
        admin = load(ROOT / 'os/system_files/usr/libexec/nimbus/hearth-sysset-admin', 'sysset_t')
        self.assertTrue(admin.bluetooth_wake('on', str(self.d / 'rules'), str(self.d / 'sys'))['on'])
        self.assertEqual(self.wakef.read_text(), 'enabled')
        rule = next((self.d / 'rules').iterdir()).read_text()
        self.assertIn('echo enabled > $$w', rule)
        self.assertIn('/sys$devpath/../../../power/wakeup', rule)
        with self.assertRaises(ValueError):
            admin.bluetooth_wake('maybe', str(self.d / 'rules'), str(self.d / 'sys'))

    def test_a_pairing_that_fails_says_why(self):
        pg = self.bluetooth()
        pg.blocks()

        def no(*a):
            raise pg.B.Fail("it didn't answer. Bring it close")
        pg.B.pair = no
        with self.assertRaisesRegex(self.p.Fail, "It didn't answer"):
            pg.did('on:' + MAC % 3, {})
        self.assertEqual(pg.busy, {})

    # ---- the line
    def test_one_bad_answer_doesnt_empty_the_page(self):
        import io
        out = io.StringIO()
        line = self.p.Line('system', out)
        line.page.blocks = lambda: [self.p.heading('x')]
        line.show()
        line.show()
        self.assertEqual(out.getvalue().count('"page"'), 1, 'the same page is said once')

        def bad():
            raise KeyError('x')
        line.page.did = lambda *a: None
        with mock.patch.object(self.p.sys, 'stderr', io.StringIO()) as log:
            line.one({'id': 'wifi-password', 'text': 'correct horse'})
            line.one({'id': 'pair:AA:BB', 'on': True})
        self.assertEqual(log.getvalue(), 'hearth-pc-panel: System: wifi-password\nhearth-pc-panel: System: pair on\n')
        line.last = json.dumps({'is': 'page'})
        line.page.blocks = bad
        with mock.patch.object(self.p.sys, 'stderr', io.StringIO()):
            line.show()
        self.assertEqual(out.getvalue().count('"page"'), 1)


class Tidy(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.d = pathlib.Path(d.name)
        env = mock.patch.dict(os.environ, {'XDG_CONFIG_HOME': d.name + '/c', 'XDG_STATE_HOME': d.name + '/s', 'XDG_DATA_HOME': d.name + '/d', 'XDG_CACHE_HOME': d.name + '/k', 'HOME': d.name})
        env.start()
        self.addCleanup(env.stop)
        self.t = load(SHELL / 'hearth-tidy', 'hearth_tidy_t')
        self.trashed = []
        self.t.to_trash = lambda p: self.trashed.append(os.path.basename(p)) or True
        for f in ('Downloads/old.iso', 'Downloads/.hidden', 'Downloads/folder/in.txt', 'k/app/x.bin', 'd/Trash/files/a', 'd/Trash/files/b', 'd/Trash/files/c'):
            (self.d / f).parent.mkdir(parents=True, exist_ok=True)
            (self.d / f).write_text('x' * 5000)
        (self.d / 'd/Trash/info').mkdir()
        for n, when in (('a', '2026-01-01T00:00:00'), ('b', time.strftime('%Y-%m-%dT%H:%M:%S')), ('c', 'what')):
            (self.d / 'd/Trash/info' / (n + '.trashinfo')).write_text('[Trash Info]\nPath=/x\nDeletionDate=%s\n' % when)

    def test_new_things_stay(self):
        r = self.t.tidy()
        self.assertEqual((r['downloads'], r['cache'], self.trashed), (0, 0, []))
        self.assertEqual(sorted(os.listdir(self.d / 'd/Trash/files')), ['b', 'c'], "only what's known to be old goes")

    def test_old_ones_go_to_the_trash_and_a_folder_counts_by_its_newest(self):
        later = time.time() + 100 * 86400
        real = os.lstat

        class S:
            def __init__(s, st, t):
                s.st_mtime = s.st_ctime = s.st_atime = t
                s.st = st

            def __getattr__(s, k):
                return getattr(s.st, k)
        with mock.patch.object(self.t.os, 'lstat', lambda p: S(real(p), later if str(p).endswith('in.txt') else real(p).st_mtime)):
            self.assertEqual([os.path.basename(p) for p in self.t.old_downloads(later)], ['old.iso'])
        self.assertEqual([os.path.basename(p) for p in self.t.old_downloads(later)], ['folder', 'old.iso'])
        self.assertEqual(self.t.tidy(later)['cache'], 1)

    def test_it_does_nothing_until_its_turned_on_and_then_once_a_month(self):
        n = []
        self.t.tidy = lambda: n.append(1) or {'downloads': 0, 'trash': 0, 'cache': 0, 'freed': 0}
        self.t.game_running = lambda: False
        with mock.patch('builtins.print'):
            self.t.main(['x', 'auto'])
            self.assertEqual(n, [])
            self.t.main(['x', 'on'])
            self.t.main(['x', 'auto'])
            self.t.main(['x', 'auto'])
        self.assertEqual(n, [1])

    def test_a_home_folder_is_never_taken_for_downloads(self):
        (self.d / 'c').mkdir(exist_ok=True)
        (self.d / 'c/user-dirs.dirs').write_text('XDG_DOWNLOAD_DIR="$HOME/"\n')
        self.assertIsNone(self.t.downloads_folder())


if __name__ == '__main__':
    unittest.main()

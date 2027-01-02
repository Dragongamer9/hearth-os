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
        self.p.time = mock.Mock(time=time.time, monotonic=time.monotonic, sleep=lambda s: None, localtime=time.localtime, strftime=time.strftime)

    def put(self, path, text):
        f = self.d / path
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text(text)
        return f

    def run_(self, cmd, input=None, timeout=0, hand=None):
        self.ran.append((cmd, hand if input is None else input))
        line = ' '.join(cmd)
        for k in sorted(self.answers, key=len, reverse=True):
            if k in line:
                a = self.answers[k]
                a = a(cmd) if callable(a) else a
                return a if isinstance(a, tuple) else (0, a, '')
        return 0, '', ''

    def page(self, name):
        pg = self.p.PAGES[name](self.said.append)
        pg.patient = True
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

    # ---- what this system adds: Game Mode, Remote play, Your devices
    def game(self, decky=True, **v):
        self.answers['hearth-gamemode-display'] = json.dumps({'w': 0, 'h': 0, 'r': 0, 'limit': 0, 'hdr': True, 'has': {'limit': True, 'hdr': True},
            'screen': {'hdr': True, 'modes': [{'w': 2560, 'h': 1440, 'rates': [180, 60]}, {'w': 1920, 'h': 1080, 'rates': [180]}]}, **v})
        self.answers['hearth-link-settings saves-'] = json.dumps({'on': True, 'holder': {'name': 'Main PC'}, 'games': []})
        if decky:
            (self.d / 'homebrew/plugins').mkdir(parents=True)
        return self.page('game')

    def conf(self):
        f = self.d / 'c/nimbus/session.conf'
        return f.read_text() if f.exists() else ''

    def real_conf(self):
        """Game Mode's choices are written for real, by the program that owns the file."""
        import subprocess
        def go(cmd):
            r = subprocess.run(cmd, capture_output=True, text=True)
            return r.returncode, r.stdout, r.stderr
        self.answers['hearth_settings_io.py'] = go

    def test_game_mode_is_the_picture(self):
        b = self.blocks(self.game(), 'game')
        self.assertEqual(headings(b), ['How games run', 'In Game Mode\'s side menu'])
        self.assertEqual(list(rows(b)), ['Game Mode', 'When this PC turns on, open', 'When a controller is turned on', 'Resolution and refresh rate', 'Most frames a second', 'HDR',
                                         'Show speed and heat over the game', 'Brackhorn in the side menu', 'Games from other stores', 'Saves follow you'])
        self.assertEqual(rows(b)['Resolution and refresh rate']['controls'][0]['names'][:2], ['The screen\'s own', '2560 × 1440, 180 Hz'])

    def test_game_mode_every_control_does_something(self):
        self.real_conf()
        pg = self.game()
        pg.did('go', {})
        self.assertEqual(self.said[-1]['is'], 'dialog', 'it closes what\'s open, so it asks')
        pg.did('go', {'yes': True})
        self.assertEqual(self.said[-1]['run'], ['nimbus-mode', 'game'])
        for id, at, line in (('start', 0, 'NIMBUS_START_MODE=desktop'), ('pad', 1, 'HEARTH_ON_CONTROLLER=ask'), ('over', 2, 'HEARTH_GAME_OVERLAY=full')):
            pg.did(id, {'at': at})
            self.assertIn(line, self.conf().replace('"', '').replace("'", ''))
        pg.did('side', {'on': False})
        r = rows(self.blocks(pg))
        self.assertEqual((r['When this PC turns on, open']['controls'][0]['at'], r['When a controller is turned on']['controls'][0]['at'], r['Show speed and heat over the game']['controls'][0]['at'], r['Brackhorn in the side menu']['controls'][0]['on']), (0, 1, 2, False))
        for id, m, what in (('size', {'at': 1}, {'w': 2560, 'h': 1440, 'r': 180}), ('limit', {'at': 3}, {'limit': 60}), ('hdr', {'on': False}, {'hdr': False})):
            pg.did(id, m)
            self.assertEqual(json.loads(next(c for c, _ in reversed(self.ran) if 'set' in c)[-1]), what)
        pg.did('stores', {})
        self.assertIn('GOG', rows(self.blocks(pg)))
        pg.did('store:gog', {'on': False})
        r = rows(self.blocks(pg))
        self.assertEqual((r['GOG']['controls'][0]['on'], r['Epic']['controls'][0]['on']), (False, True))
        pg.did('others', {'on': False})
        self.assertFalse(rows(self.blocks(pg))['Games from other stores']['controls'][1]['on'])
        pg.did('follow', {'on': False})
        self.assertEqual(self.ran[-1][0][-2:], ['saves-set', 'off'])

    def test_game_mode_says_what_isnt_here(self):
        pg = self.game(decky=False, screen={'hdr': False, 'modes': []})
        self.p.shutil = mock.Mock(which=lambda n: None)
        r = rows(self.blocks(pg))
        self.assertEqual(r['Game Mode']['controls'][0]['id'], 'get')
        self.assertFalse(r['HDR']['controls'][0]['able'])
        self.assertFalse(r['Brackhorn in the side menu']['controls'][0]['able'])

    def remote(self, **v):
        self.answers['hearth-remote-desktop'] = json.dumps({'installed': True, 'on': True, 'running': True, 'reach': 'tailscale', 'screenOff': True, 'keepAwake': True, 'gpu': 'nvidia', 'picture': 'balanced',
            'clients': [{'name': 'Living room TV', 'uuid': 'aa-1'}, {'name': 'ROG Ally', 'uuid': 'aa-2'}],
            'stream': {'on': True, 'who': 'Living room TV', 'width': 3840, 'height': 2160, 'fps': 60}, **v})
        self.answers['hearth-link-settings'] = json.dumps({'peers': [{'id': 'a' * 32, 'name': 'Main PC', 'relation': 'mine', 'online': True}, {'id': 'b' * 32, 'name': 'Old PC', 'relation': 'mine', 'online': False, 'canWake': True}]})
        self.answers['hearth-vnc'] = json.dumps({'on': False, 'password': False, 'clients': []})
        return self.page('remote')

    def test_remote_play_is_the_picture(self):
        b = self.blocks(self.remote(), 'remote')
        self.assertEqual(headings(b), ['Devices that can play', 'While somebody plays from away', 'This PC\'s desktop, and your other PCs'])
        r = rows(b)
        self.assertEqual(r['Living room TV']['sub'], 'Playing now. 4K, 60 a second.')
        self.assertEqual([c['id'] for c in r['Living room TV']['controls']], ['stop', 'gone:aa-1'])
        self.assertEqual(r['Play your other PCs from here']['sub'], '2 found. One is asleep or off and can be woken.')

    def test_remote_play_every_control_does_something(self):
        pg = self.remote()
        with mock.patch.object(self.p.hearth_panel_ours.threading, 'Thread', lambda target, daemon: mock.Mock(start=target)):
            for id, m, asked in (('on', {'on': False}, ['set', 'on', 'off']), ('who', {'at': 1}, ['set', 'reach', 'home']), ('again', {}, ['start'])):
                pg.did(id, m)
                self.assertEqual(self.ran[-1][0][2:], asked)
        pg.did('stop', {})
        self.assertEqual(self.ran[-1][0][2:], ['stop'])
        pg.did('dark', {'on': False})
        self.assertEqual(self.ran[-1][0][2:], ['set', 'screenOff', 'off'])
        pg.did('add', {})
        self.assertEqual(self.said[-1]['is'], 'dialog')
        with self.assertRaises(self.p.Fail):
            pg.did('add', {'text': '12'})
        pg.did('picture', {'at': 2})
        self.assertEqual(self.ran[-1][0][2:], ['set', 'picture', 'best'])
        pg.did('desk', {'on': True})
        self.assertTrue(self.said[-1]['field']['secret'], 'it needs a password first')
        pg.did('word', {'text': 'hunter2222'})
        self.assertEqual(self.ran[-2][1], 'hunter2222')
        self.assertEqual(self.ran[-1][0][2:], ['set', 'on', 'on'])
        self.assertFalse(any('hunter2222' in ' '.join(c) for c, _ in self.ran), 'never on a command line')
        pg.did('add', {'text': '12 34'})
        self.assertEqual(self.ran[-1][0][2:], ['pin', '1234'])
        pg.did('gone:aa-2', {})
        self.assertEqual(self.said[-1]['id'], 'gone:aa-2')
        pg.did('gone:aa-2', {'yes': True})
        self.assertEqual(self.ran[-1][0][2:], ['unpair', 'aa-2'])

    def test_remote_play_off_or_stopped_says_so(self):
        r = rows(self.blocks(self.remote(running=False, stream={'on': False})))
        self.assertIn('stopped by itself', r['Play this PC\'s games somewhere else']['sub'])
        self.assertEqual(r['Play this PC\'s games somewhere else']['controls'][0]['id'], 'again')
        r = rows(self.blocks(self.remote(on=False, running=False, stream={'on': False})))
        self.assertFalse(r['Add a device']['controls'][0]['able'])

    def devices(self, **v):
        main, ally = 'a' * 32, 'b' * 32
        self.answers['hearth-link-settings status'] = json.dumps({'me': {'name': 'chris-hearth-laptop'}, 'settings': {'network': True, 'clipboard': True, 'filesReceive': True, 'filesAsk': False, 'copies': True},
            'peers': [{'id': main, 'name': 'Main PC', 'relation': 'mine', 'online': True, 'kind': 'desktop'}, {'id': ally, 'name': 'ROG Ally', 'relation': 'mine', 'online': False, 'canWake': True, 'kind': 'handheld', 'lastSeen': (time.time() - 7200) * 1000}], **v})
        self.answers['hearth-link-settings'] = '{}'
        self.answers['hearth-device-status'] = json.dumps({'devices': [{'id': main, 'status': {'playing': {'title': 'Hades II'}, 'gpu': {'temp': 65}}}]})
        self.answers['hearth-phone'] = json.dumps({'state': {'devices': [{'id': 'p1', 'name': 'Phone', 'paired': True, 'reachable': True, 'battery': {'charge': 38}}]}})
        self.answers['hearth-link-settings saves-'] = json.dumps({'on': True, 'holder': {'name': 'Main PC'}, 'last': {'at': (time.time() - 240) * 1000}, 'games': []})
        self.answers['hearth-ai-share'] = json.dumps({'settings': {'on': False}})
        return self.page('devices')

    def test_your_devices_are_the_picture(self):
        b = self.blocks(self.devices(), 'devices')
        r = rows(b)
        self.assertEqual(headings(b), ['Your devices', 'What they share'])
        self.assertEqual(r['Main PC']['sub'], 'On. Playing Hades II, graphics card at 149 °F.')
        self.assertEqual(r['ROG Ally']['sub'], 'Asleep or off, last here 2 hours ago')
        self.assertEqual(r['ROG Ally']['controls'][0]['text'], 'Wake it')
        self.assertEqual(r['Phone']['sub'], 'On. Battery 38%.')
        self.assertEqual(r['Saves']['sub'], 'Kept on Main PC. All the same, 4 minutes ago.')
        self.assertEqual(r['Files']['controls'][0]['at'], 1)

    def test_your_devices_every_control_does_something(self):
        main, ally = 'a' * 32, 'b' * 32
        pg = self.devices()
        last = lambda: self.ran[-1][0][2:]
        for id, m, asked in (('net', {'on': False}, ['net-set', 'off']), ('add', {}, ['pair-open']), ('send:' + main, {}, ['files-send', main]), ('clip', {'on': False}, ['set', 'clipboard', 'off']),
                             ('games', {'on': False}, ['set', 'copies', 'off']), ('follow', {'on': False}, ['saves-set', 'off']), ('ai', {'on': True}, ['set', 'on', 'on']), ('files', {'at': 2}, ['files-receive', 'off']),
                             ('files', {'at': 0}, ['set', 'filesAsk', 'on']), ('take:' + main, {'on': True}, ['accept', main, 'on']), ('name', {'text': ' Den '}, ['set', 'name', 'Den']), ('gone:' + main, {'yes': True}, ['unpair', main])):
            pg.did(id, m)
            self.assertEqual(last(), asked, id)
        with mock.patch.object(self.p.hearth_panel_ours.threading, 'Thread', lambda target, daemon: mock.Mock(start=target)):
            pg.did('wake:' + ally, {})
        self.assertEqual(last(), ['wake', ally])
        pg.did('ring:p1', {})
        self.assertEqual((last(), self.ran[-1][1]), (['call', 'ring'], '{"id": "p1"}'))
        pg.did('more:' + main, {})
        self.assertIn('Games it sends start without asking', rows(self.blocks(pg)))

    def test_a_code_is_never_on_a_command_line(self):
        pg = self.devices(nearby=[{'id': 'c' * 32, 'name': 'New', 'pairing': True}])
        pg.did('join', {'text': '123 456'})
        self.assertEqual((self.ran[-1][0][2:], self.ran[-1][1]), (['join', 'c' * 32], '123456'))
        pg.did('join', {'text': 'K7M-4QX-92HC'})
        self.assertEqual((self.ran[-1][0][2:], self.ran[-1][1]), (['join-code'], 'K7M-4QX-92HC'))
        self.assertFalse(any('123456' in ' '.join(c) for c, _ in self.ran))

    def test_devices_that_dont_answer_have_a_way_out(self):
        pg = self.devices()
        self.answers['hearth-link-settings status'] = (1, 'error: it isn\'t running\n', '')
        self.assertEqual(rows(self.blocks(pg))['Your devices aren\'t answering']['controls'][0]['id'], 'start')

    def help(self, **desk):
        self.p.hearth_panel_ours.CRASHES = str(self.d / 'crashes')
        at = time.time() - 3600
        self.put('crashes/%d.jsonl' % os.getuid(), json.dumps({'COREDUMP_EXE': '/usr/bin/paint', '__REALTIME_TIMESTAMP': str(int(at * 1e6))}) + '\nrubbish\n')
        self.answers.update({'update-status': json.dumps({'rollback': {'version': 'Brackhorn 1.0'}}), 'connectivity': 'full\n', 'hearth-log show': '2026-12-29 17:40:03.123 -0600 | 12.3 | ERROR | sound[150] | x | y\n'})
        pg = self.page('help')
        pg.desk = mock.Mock(view=lambda: {'log_more_until': 0, **desk}, set=lambda *a: self.ran.append((list(a), None)))
        return pg

    def test_help_is_the_picture(self):
        b = self.blocks(self.help(), 'help')
        r = rows(b)
        self.assertEqual(headings(b), ['Something isn\'t right?', 'Getting it back', 'Help'])
        self.assertIn('paint closed by itself', r['What went wrong lately']['sub'])
        self.assertEqual(r['The version before this one']['sub'], 'Brackhorn 1.0, still here. Your files stay as they are.')
        self.assertEqual(r['Read the logs']['controls'][0]['names'], ['Everything, by time', 'sound'])
        self.assertIn('Everything is working', r)

    def test_help_says_what_isnt_working(self):
        self.answers.update({'list-units': 'cups.service loaded failed failed Printing\n', 'pactl': (1, '', 'no')})
        r = rows(self.blocks(self.help()))
        self.assertIn('3 things need a look', r)
        self.assertIn('A part of the system stopped: cups', r)
        self.assertIn('Sound doesn\'t answer', r)

    def test_help_every_control_does_something(self):
        pg = self.help()
        self.blocks(pg)
        pg.did('report', {})
        self.assertEqual(self.said[-1]['is'], 'dialog')
        self.answers['hearth-send-logs'] = 'sent\ncode: AB12\n'
        with mock.patch.object(self.p.hearth_panel_ours.threading, 'Thread', lambda target, daemon: mock.Mock(start=target)):
            pg.did('report', {'text': 'no sound'})
            self.assertIn('AB12', self.said[-1]['text'])
            pg.did('back', {'yes': True})
        self.assertIn('rollback', [c[-1] for c, _ in self.ran])
        pg.did('part', {'at': 1})
        with mock.patch.dict(os.environ, {'XDG_RUNTIME_DIR': str(self.d)}):
            pg.did('read', {})
        self.assertEqual(self.said[-1]['run'][0], 'brackhorn-notepad')
        self.assertIn('ERROR', pathlib.Path(self.said[-1]['run'][1]).read_text())
        pg.did('seen', {})
        self.assertIn('paint', rows(self.blocks(pg)))
        pg.did('more', {'on': True})
        self.assertEqual(self.ran[-1][0], ['log-more', True])
        for id, what in (('stick', 'hearth-disks'), ('keys', 'brackhorn-settings'), ('people', 'xdg-open')):
            pg.did(id, {})
            self.assertEqual(self.said[-1]['run'][0], what)
        pg.did('bring', {})
        self.assertEqual(self.said[-1]['is'], 'pick')
        self.answers['hearth-settings-keep'] = json.dumps({'from': 'Den', 'at': time.time(), 'many': 4, 'file': '/d/Brackhorn settings 2027-01-01.tar.gz'})
        pg.did('bring', {'path': '/x/a.tar.gz'})
        self.assertIn('from Den', self.said[-1]['text'])
        pg.did('bring', {'yes': True})
        self.assertEqual(self.ran[-1][0][-2:], ['back', '/x/a.tar.gz'])
        pg.did('save', {})
        self.assertIn('Brackhorn settings 2027-01-01', self.said[-1]['text'])

    def test_settings_are_saved_and_come_back_and_nothing_else(self):
        import subprocess, tarfile
        home = self.d / 'h'
        env = dict(os.environ, HOME=str(home))
        def go(*a):
            r = subprocess.run([sys.executable, str(SHELL / 'hearth-settings-keep'), *a], capture_output=True, text=True, env=env)
            return r.returncode, r.stdout
        def put(n, t):
            (home / n).parent.mkdir(parents=True, exist_ok=True)
            (home / n).write_text(t)
        put('.config/brackhorn/config.toml', 'a = 1\n')
        put('.config/nimbus/session.conf', 'NIMBUS_START_MODE=desktop\n')
        for n in ('.config/nimbus/passwords.json', '.config/nimbus/remote-play.json', '.config/nimbus/accounts.json', '.local/share/nimbus/library.json', '.ssh/id'):
            put(n, '{"hunter22": 1}')
        code, out = go('save')
        self.assertEqual(code, 0, out)
        f = json.loads(out)['file']
        with tarfile.open(f) as t:
            self.assertEqual(sorted(t.getnames()), ['.config/brackhorn/config.toml', '.config/nimbus/session.conf', 'brackhorn-settings.json'])
        put('.config/brackhorn/config.toml', 'a = 2\n')
        self.assertEqual(go('back', f)[0], 0)
        self.assertEqual((home / '.config/brackhorn/config.toml').read_text(), 'a = 1\n')
        self.assertEqual((home / '.config/brackhorn/config.toml.before-settings').read_text(), 'a = 2\n')
        # one somebody made by hand can't write anywhere else, and a damaged one changes nothing
        import io
        def made(name, files):
            with tarfile.open(name, 'w:gz') as t:
                for n, b in {'brackhorn-settings.json': b'{"kind": 1}', **files}.items():
                    i = tarfile.TarInfo(n)
                    i.size = len(b)
                    t.addfile(i, io.BytesIO(b))
            return str(name)
        bad = made(self.d / 'bad.tar.gz', {'.bashrc': b'x', '.config/nimbus/../../.profile': b'x', '/etc/passwd': b'x'})
        self.assertEqual(go('back', bad)[0], 1)
        self.assertFalse((home / '.bashrc').exists() or (home / '.profile').exists())
        half = made(self.d / 'half.tar.gz', {'.config/nimbus/session.conf': b'new', '.config/brackhorn/config.toml': b'a = '})
        self.assertEqual(go('back', half)[0], 1)
        self.assertEqual((home / '.config/nimbus/session.conf').read_text(), 'NIMBUS_START_MODE=desktop\n')

    def lights(self, mode='balanced', fans=True):
        self.real_conf()
        self.fan = {'mode': mode, 'own': [30, 35, 50, 70, 90], 'held': {'n-3': 70}, 'processor': 47.8, 'graphics': 40, 'running': True,
                    'fans': [{'id': 'n-1', 'name': 'Processor', 'turns': 820, 'percent': 34, 'pump': False}, {'id': 'n-2', 'name': 'Case, front', 'turns': 640, 'percent': 30, 'pump': False},
                             {'id': 'n-3', 'name': 'Cooler\'s pump', 'turns': 2100, 'percent': 70, 'pump': True}] if fans else []}
        self.answers['hearth-fans'] = self.answers['hearth-admin fans'] = lambda c: json.dumps(self.fan)
        return self.page('lights')

    def test_lights_and_fans_are_the_picture(self):
        pg = self.lights()
        pg.did('color', {'at': 0})
        pg.did('does', {'at': 0})
        pg.did('bright', {'at': 0.6})
        b = self.blocks(pg, 'lights')
        r = rows(b)
        self.assertEqual(headings(b), ['Each fan', 'Lights', 'More'])
        self.assertEqual(r['Fans']['sub'], 'Processor 118 °F, graphics 104 °F. Full speed from 185 °F, whatever is chosen.')
        self.assertEqual(r['Cooler\'s pump']['sub'], '2,100 turns a minute, held there')
        self.assertEqual(r['All the lights']['controls'][1]['at'], 0)
        self.assertEqual((r['What they do']['controls'][0]['at'], r['How bright']['controls'][0]['says']), (0, '60%'))

    def test_lights_and_fans_every_control_does_something(self):
        pg = self.lights()
        last = lambda: json.loads(self.ran[-1][0][-1])
        for id, m, asked in (('fan', {'at': 2}, {'mode': 'cool'}), ('fan-pc', {}, {'mode': 'pc'}), ('hold:n-1', {'at': 0.5}, {'hold': {'n-1': 65}}), ('let:n-3', {}, {'hold': {'n-3': None}}),
                             ('own:2', {'at': 0.0}, {'own': [30, 30, 30, 70, 90], 'mode': 'own'})):
            pg.did(id, m)
            self.assertEqual(last(), asked, id)
        n = len(self.ran)
        pg.did('hold:n-1', {'at': 0.9, 'last': False})
        self.assertEqual(len(self.ran), n, 'not while the hand is still on it')
        pg.did('draw', {})
        self.assertIn('At 104 °F', rows(self.blocks(pg)))
        pg.did('does', {'at': 3})
        pg.did('lights', {'on': False})
        r = rows(self.blocks(pg))
        self.assertFalse(r['All the lights']['controls'][2]['on'])
        self.assertEqual(r['What they do']['controls'][0]['at'], 3)
        for id, app in (('each-light', 'hearth-lights-app'), ('cooler', 'hearth-cooler-screen-app'), ('keys', 'hearth-g15-app')):
            pg.did(id, {})
            self.assertEqual(self.said[-1]['run'], [app])

    def test_a_pc_whose_fans_cant_be_set_says_so(self):
        pg = self.lights(fans=False)
        self.p.shutil = mock.Mock(which=lambda n: None)
        r = rows(self.blocks(pg))
        self.assertEqual(r['Fans']['controls'], [])
        self.assertEqual(r['All the lights']['controls'][0]['id'], 'get-lights')
        pg.did('keys', {})
        self.assertEqual(self.said[-1]['run'][1:], ['--app', 'g15'])

    # ---- the home server and the five pages behind it
    def server(self, view=''):
        now = time.time()
        day = 86400
        one = lambda i, n, sub, on=True, **k: {'id': i, 'name': n, 'sub': sub, 'installed': True, 'on': on, 'active': on, 'wrong': '', 'open': '' if i == 'chat' else 'http://localhost:1', 'page': 'hs-services', **k}
        self.answers.update({
            'hearth-link-settings': '{"here": {"models": []}}', 'hearth-home-server': '{}', 'hearth-server-apps': '{}', 'hearth-server-dns': '{}', 'hearth-server-rules': '{}', 'hearth-home-panel': '{}',
            'hearth-home-panel show': json.dumps({'on': True, 'since': now - 3 * day, 'running': 7, 'link': 'http://pc.hearth:8097', 'held': False, 'pause': {'on': True}, 'backup': {'jobs': 2, 'last': now - 7200, 'running': False},
                'services': [one('movies', 'Movies and shows', 'Jellyfin'), one('files', 'Files on the web', 'Your folders in a browser'), one('chat', 'AI chat', 'Runs on this PC'), one('studio', 'Voice Studio', 'Paused while you play'), one('photos', 'Photo backup', 'From your phone', False)]}),
            'hearth-home-server status': json.dumps({'shares': [{'id': 'm1', 'name': 'Movies', 'on': True, 'there': True, 'write': True, 'reach': 'home', 'snapOk': True, 'people': {'Dad': 'read', 'Kit': 'read'}}, {'id': 'f1', 'name': 'Family', 'on': True, 'there': True, 'reach': 'tailscale', 'snapOk': True, 'people': {'Dad': 'write'}}],
                'people': [{'name': 'Dad', 'account': True}, {'name': 'Kit', 'account': True, 'quotaGb': 50}], 'ups': '', 'services': {'guardTripped': 0},
                'backups': [{'id': 'b1', 'name': 'To the USB drive', 'every': 'daily', 'at': '01:00', 'on': True, 'target': {'kind': 'drive'}, 'state': {'lastOk': now - 7200}}, {'id': 'b2', 'name': 'To Main PC', 'every': 'weekly', 'on': True, 'state': {'lastOk': now - 5 * day}}],
                'settings': {'snapshots': True, 'guard': {'on': True}, 'dropoff': {'on': True}, 'ai': {'on': True, 'pause': False, 'small': True}, 'alerts': {'on': True, 'smart': True, 'backup': True}, 'power': {'sleepIdle': 0}}}),
            'hearth-home-server files': json.dumps({'dropoff': {'urls': ['http://pc.hearth:8097/d/x']}, 'links': [{'id': 'l1', 'label': 'Vacation pictures', 'count': 4, 'expires': (now + 2 * day) * 1000, 'urls': ['http://pc.hearth:8097/l/y/']}]}),
            'hearth-home-server drives': json.dumps({'drives': [{'name': 'nvme0n1', 'model': 'A drive', 'sizeText': '2 TB', 'system': True, 'used': 61, 'total': 100, 'smart': {'level': 'ok', 'temp': 40}, 'mounts': ['/'], 'kind': 'NVMe'},
                {'name': 'sda', 'model': 'Big one', 'sizeText': '8 TB', 'used': 34, 'total': 100, 'smart': {'level': 'watch', 'signs': ['3 sectors moved']}}, {'name': 'sdb', 'empty': True}]}),
            'hearth-home-server backup-snapshots': json.dumps({'snapshots': [{'id': 's1', 'time': '2026-12-30T01:10:00.123456789-06:00', 'paths': ['/home/x/Family']}]}),
            'hearth-server-apps list': json.dumps({'apps': [{'id': 'minecraft', 'name': 'Minecraft', 'installed': True, 'on': True, 'running': True, 'reach': 'tailscale', 'eula': True, 'opts': [{'key': 'players', 'label': 'Players', 'value': '10', 'choices': ['5', '10']}], 'password': None, 'addresses': [{'where': 'This PC', 'url': 'localhost:25565'}]},
                {'id': 'vaultwarden', 'name': 'Passwords', 'installed': True, 'on': True, 'running': True, 'reach': 'tailscale', 'opts': [], 'password': {'set': False, 'min': 8, 'required': True}, 'addresses': [{'where': 'This PC', 'url': 'http://localhost:8222'}]},
                {'id': 'immich', 'name': 'Immich', 'desc': 'Photos from everyone\'s phones', 'size': '2 GB'}, {'id': 'horizon', 'name': 'Horizon', 'desc': 'x', 'eula': False, 'eulaUrl': 'https://a.b'}]}),
            'hearth-server-apps worlds': json.dumps({'servers': [{'id': 'minecraft', 'backups': [{'at': now - 3700}]}]}),
            'hearth-server-apps ntfy': json.dumps({'settings': {'on': True, 'topic': 'abc', 'apps': True}, 'url': 'https://ntfy.sh/abc', 'last': None}),
            'hearth-server-dns status': json.dumps({'ads': {'on': True, 'running': True, 'pausedUntil': 0, 'view': {'today': {'percent': 18}, 'devices': [{'id': 'pc', 'name': 'pc', 'on': True, 'state': 'Using it'}]}},
                'cache': {'on': True, 'running': True, 'sizeGB': 500, 'dir': '/var/cache/x', 'stores': {'steam': True, 'xbox': False}, 'storeNames': {'steam': 'Steam', 'xbox': 'Xbox'}, 'view': {'savedWeek': 212e9, 'used': 90e9, 'bars': [{'day': 'Mon', 'saved': 5e9}]}}}),
            'hearth-server-rules status': json.dumps({'quiet': [{'id': 'q1', 'name': 'Quiet hours', 'from': '22:00', 'to': '07:00', 'daysText': 'Every day', 'on': True}], 'now': {},
                'rules': [{'id': 'r1', 'on': True, 'whenText': 'someone is watching Jellyfin', 'doText': 'downloads at half speed'}, {'id': 'r2', 'on': True, 'whenText': 'a drive is over 50 °C', 'doText': 'tell my phone'}]})})
        pg = self.page('server')
        pg.desk = mock.Mock(view=lambda: {'server_screen': 'ask'}, set=lambda *a: self.ran.append((list(a), None)))
        self.blocks(pg)
        if view:
            pg.did('to:' + view, {})
        return pg

    def test_the_home_server_is_the_picture(self):
        b = self.blocks(self.server(), 'server')
        r = rows(b)
        self.assertEqual(headings(b), ['Services', 'While you play', 'The rest of it'])
        self.assertEqual(r['Home server']['sub'], 'On, for 3 days. 7 things running. Nothing needs you.')
        self.assertEqual(r['Voice Studio and Photo backup']['sub'], '1 on')
        self.assertEqual(r['Drives and backups']['sub'], 'Backed up 2 hours ago')

    def test_the_pages_behind_it_are_the_pictures(self):
        for view, title, want in (
                ('folders', 'Folders and people', {'Movies': 'You, Dad and Kit can change it. Everyone at home who has a name here.', 'Kit': 'Movies only. Up to 50 GB.', 'Dad': 'Movies and Family.'}),
                ('drives', 'Drives and backups', {'Main drive': '2 TB, 61% full. Healthy.', 'Big one': '8 TB, 34% full. Watch it: 3 sectors moved.', 'Add a drive': 'One is plugged in and isn\'t used yet'}),
                ('apps', 'Server apps and games', {'Minecraft': 'Running. World backed up an hour ago.', 'Passwords': 'Running'}),
                ('house', 'For the whole house', {'Ad blocker': '18% of what was asked for today was an ad', 'This week': '212 GB not downloaded again', 'Who uses it': '1 device. They go back to normal by themselves when this PC is off.'}),
                ('rules', 'When, and what then', {'Quiet hours': '10:00 PM to 7:00 AM, every day. Fans low, big jobs wait.', 'When a drive is over 122 °F': 'Tell my phone', 'Battery backup': 'None plugged in'})):
            b = self.blocks(self.server(view), 'server-' + view)
            self.assertEqual(b[0], {'back': title})
            r = rows(b)
            for k, sub in want.items():
                self.assertEqual(r[k]['sub'], sub)

    def test_the_home_server_every_control_does_something(self):
        """Every control on all six pages, and behind every button that opens something, is used once: it asks a program, opens something or changes the page."""
        main = mock.patch.object(self.p.hearth_panel_server.threading, 'Thread', lambda target, daemon: mock.Mock(start=target))
        with main:
            for view in ('', 'folders', 'drives', 'apps', 'house', 'rules'):
                done, left = set(), True
                while left:
                    pg = self.server(view)
                    for opener in sorted(x for x in done if x.partition(':')[0] in ('who', 'person', 'drive', 'back', 'app', 'every', 'users', 'week', 'stores', 'make', 'bring')):
                        before = pg.blocks()
                        if opener == 'back':
                            continue
                        pg.did(opener, {})
                        new = [c for b in pg.blocks() for r in b.get('card', []) for c in r['controls'] if c['kind'] != 'note' and c['able'] and c['id'] not in done]
                        if new:
                            break
                        if opener.partition(':')[0] != 'bring':
                            pg.open_row, pg.all = '', False
                    new = [c for b in pg.blocks() for r in b.get('card', []) for c in r['controls'] if c['kind'] != 'note' and c['able'] and c['id'] not in done]
                    left = bool(new)
                    if not new:
                        break
                    c = new[0]
                    done.add(c['id'])
                    ran, said, was = len(self.ran), len(self.said), json.dumps(pg.blocks())
                    ran = len(self.ran)
                    m = {'switch': {'on': True}, 'choice': {'at': 0}, 'list': {'at': 0}}.get(c['kind'], {})
                    pg.did(c['id'], m)
                    did = len(self.ran) > ran or len(self.said) > said
                    self.assertTrue(did or json.dumps(pg.blocks()) != was or c['id'] in ('again', 'when', 'then', 'every'), (view, c['id']))
                self.assertGreater(len(done), 5, view)

    def test_when_the_server_screen_comes(self):
        pg = self.server()
        pg.did('comes', {'at': 1})
        self.assertIn((['server-screen', 'away'], None), self.ran)
        pg.desk.view = lambda: {}
        self.assertNotIn('When nobody', json.dumps(pg.blocks()), 'an older desktop does not know it')

    def test_what_the_home_server_is_told(self):
        pg = self.server('folders')
        last = lambda: [a for a in self.ran[-1][0][1:] if not a.startswith('/')]
        for id, m, asked in (('may:m1:Kit', {'at': 0}, ['person-access', 'Kit', 'm1', 'none']), ('write:f1', {'at': 1}, ['share-set', 'f1', 'write', 'on']), ('unlink:l1', {}, ['link-remove', 'l1']), ('drop', {'on': False}, ['dropoff', 'off'])):
            pg.did(id, m)
            self.assertEqual(last(), asked, id)
        pg.did('someone', {'text': 'Robin'})
        self.assertEqual((self.said[-1]['id'], self.said[-1]['field']['secret']), ('someone:Robin', True))
        pg.did('someone:Robin', {'text': 'hunter2222'})
        self.assertEqual((last(), self.ran[-1][1]), (['person-add', 'Robin'], 'hunter2222'))
        self.assertFalse(any('hunter2222' in ' '.join(c) for c, _ in self.ran), 'a password is never on a command line')
        for id in ('bye:Kit', 'drop:b1', 'app-gone:minecraft'):
            pg.list = [{'id': 'minecraft', 'name': 'Minecraft'}]
            n = len(self.ran)
            pg.did(id, {})
            self.assertEqual((len(self.ran), self.said[-1]['is']), (n, 'dialog'), 'asked first')
        pg = self.server('rules')
        for bad in ('ten', '10 PM', '10 PM to 10 PM', '25:00 to 3', '13 PM to 2 AM'):
            with self.assertRaises(self.p.Fail, msg=bad):
                pg.did('hours:', {'text': bad})
        pg.did('hours:q1', {'text': '10:30 pm to 6 am'})
        asked = [c[2:] for c, _ in self.ran if 'quiet-add' in c][-1]
        self.assertEqual(asked, ['quiet-add', 'Quiet hours', '22:30', '06:00', 'all'])
        pg = self.server('house')
        pg.did('allow', {'text': 'https://www.Example.com/page'})
        self.assertEqual(self.ran[-1][0][-2:], ['allow', 'example.com'])
        for bad in ('x', 'a b.com', '-rf', 'example.com; rm'):
            with self.assertRaises(self.p.Fail, msg=bad):
                pg.did('allow', {'text': bad})

    def test_a_home_server_that_doesnt_answer_has_a_way_out(self):
        pg = self.server()
        self.answers['hearth-home-panel show'] = (1, '{"error": "no"}', '')
        self.assertEqual(rows(self.blocks(pg))['Home server']['controls'][0]['id'], 'again')

    # ---- Printers
    def printers(self):
        self.answers.update({
            'hearth-system printers': json.dumps({'cups': True, 'printers': [
                {'name': 'Office_printer', 'uri': 'ipp://a', 'default': True, 'state': 'idle', 'enabled': True, 'reason': '', 'info': 'Office printer', 'location': ''},
                {'name': 'Label_printer', 'uri': 'ipp://b', 'default': False, 'state': 'idle', 'enabled': True, 'reason': 'Out of paper', 'info': 'Label printer', 'location': 'Shop'}]}),
            'hearth-printq jobs': json.dumps({'jobs': [{'id': 'Office_printer-7', 'printer': 'Office_printer', 'state': 'printing', 'title': 'Invoice.pdf', 'mine': True}, {'id': 'Office_printer-8', 'printer': 'Office_printer', 'state': 'waiting', 'title': '', 'mine': False}]}),
            'printer-discover': json.dumps({'devices': [{'uri': 'ipp://b', 'info': 'Label printer'}, {'uri': 'dnssd://c', 'info': 'Photo printer (den)', 'makeModel': 'Photo 100'}]})})
        pg = self.page('printers')
        pg.threed, pg.threed_at = [{'name': 'Flashforge Adventurer 5M', 'kind': 'flashforge-5m', 'state': 'printing', 'progress': 42, 'left': 3700}], time.time()
        return pg

    def test_printers_are_the_picture(self):
        pg = self.printers()
        b = self.blocks(pg, 'printers')
        r = rows(b)
        self.assertEqual(headings(b), ['Your printers', 'Waiting to print', '3D printers'])
        self.assertEqual((r['Office printer']['sub'], [c['text'] for c in r['Office printer']['controls']]), ('Ready. Used when you just press Print.', ['Print a test page', 'Options']))
        self.assertEqual((r['Label printer']['sub'], [c['text'] for c in r['Label printer']['controls']]), ('Out of paper', ['Use this one first', 'Options']))
        self.assertEqual((r['Invoice.pdf']['sub'], len(r['Invoice.pdf']['controls']), len(r['Something']['controls'])), ('Printing, on Office printer', 1, 0))
        self.assertEqual(r['Flashforge Adventurer 5M']['sub'], 'Printing, 42%. About 1 hour left.')

    def test_printers_every_control_does_something(self):
        pg = self.printers()
        pg.blocks()
        pg.did('look', {})
        b = pg.blocks()
        self.assertIn('Photo printer (den)', rows(b))
        self.assertEqual(headings(b)[0], 'Found')
        pg.did('add:1', {})
        self.assertIn((['pkexec', self.p.ADMIN, 'printer-add', 'Photo_printer_den', 'dnssd://c', '--info', 'Photo printer (den)'], None), self.ran)
        pg.did('more:Label_printer', {})
        self.assertTrue({'Try it', 'Printing', 'Where it is', 'Remove this printer'} <= set(rows(self.blocks(pg))))
        for id, m, end in (('first:Label_printer', {}, 'printer-default Label_printer'), ('hold:Label_printer', {}, 'printer-pause Label_printer'), ('go:Label_printer', {}, 'printer-resume Label_printer'),
                           ('test:Office_printer', {}, 'printer-test Office_printer'), ('cancel:Office_printer-7', {}, 'cancel Office_printer-7'), ('remove-yes:Label_printer', {'yes': True}, 'printer-remove Label_printer')):
            pg.did(id, m)
            self.assertTrue(' '.join(self.ran[-1][0]).endswith(end), id)
        n = len(self.ran)
        pg.did('remove:Label_printer', {})
        self.assertEqual((self.said[-1]['is'], len(self.ran)), ('dialog', n))
        self.answers['hearth-system printers'] = '{"cups": false, "printers": []}'
        r = rows(self.blocks(pg))
        self.assertEqual(r['Add a printer']['controls'][0]['id'], 'start')
        self.assertIn('None yet', r)

    # ---- Apps
    def apps(self):
        self.put('d/hearth/parts/hearth-forge/2/share/applications/forge.desktop', '[Desktop Entry]\nType=Application\nName=Forge\nComment=Make 3D models\n')
        self.put('d/hearth/parts/mantel/1/x.txt', 'no menu entry')
        self.p.hearth_panel_pages.os.environ['XDG_DATA_DIRS'] = str(self.d / 'none')
        self.addCleanup(self.p.hearth_panel_pages.os.environ.pop, 'XDG_DATA_DIRS', None)
        self.answers.update({
            'hearth-flatpak installed': json.dumps({'apps': [{'id': 'com.valvesoftware.Steam', 'name': 'Steam', 'size': '12.0 GB'}, {'id': 'org.blender.Blender', 'name': 'Blender', 'size': '1.4\u00a0GB'}]}),
            'hearth-debbox list': json.dumps({'packages': [{'package': 'discord', 'apps': [{'name': 'Discord'}]}]}), 'du -sbx': '420000000\t/x\n',
            'hearth-system defaults': json.dumps({'kinds': [{'kind': 'browser', 'current': 'firefox.desktop', 'options': [{'id': 'firefox.desktop', 'name': 'Firefox'}, {'id': 'b.desktop', 'name': 'Another'}]},
                                                            {'kind': 'image', 'current': 'v.desktop', 'options': [{'id': 'v.desktop', 'name': 'Photos'}]}, {'kind': 'maps', 'current': None, 'options': [{'id': 'm', 'name': 'M'}]}]}),
            'hearth-tasks startup': json.dumps({'items': [{'id': 'discord.desktop', 'name': 'Discord', 'on': True, 'canChange': True, 'added': 2.1}, {'id': 'x', 'name': 'Backup', 'on': False, 'canChange': False}]})})
        return self.page('apps')

    def test_apps_are_the_picture(self):
        pg = self.apps()
        b = self.blocks(pg, 'apps')
        r = rows(b)
        self.assertEqual(headings(b), ['Biggest first', 'Which app opens it', 'When you sign in'])
        self.assertEqual([t for t in r if t in ('Steam', 'Blender', 'Forge', 'Discord')][:3], ['Steam', 'Blender', 'Forge'])
        self.assertEqual((r['Steam']['sub'], [c['text'] for c in r['Steam']['controls']]), ('12 GB, from the Store', ['Options', 'Remove']))
        self.assertEqual((r['Forge']['sub'], r['Web pages']['controls'][0]['at']), ('420 MB, from the Store', 0))
        self.assertEqual([x['sub'] for x in b[-1]['card']], ['Starts by itself, takes 2 seconds', 'Doesn\'t start by itself'])
        self.assertFalse(b[-1]['card'][1]['controls'][0]['able'])
        self.assertNotIn('Maps', r)

    def test_apps_every_control_does_something(self):
        pg = self.apps()
        pg.blocks()
        pg.did('find', {})
        self.assertEqual(self.said[-1]['id'], 'find-this')
        pg.did('find-this', {'text': '3d models'})
        b = pg.blocks()
        self.assertEqual([x['title'] for x in b[2]['card']], ['Forge'])
        pg.did('all-again', {})
        pg.did('more:flat:org.blender.Blender', {})
        self.assertTrue({'What it may use', 'In the Store'} <= set(rows(self.blocks(pg))))
        pg.did('see:flat:org.blender.Blender', {})
        self.assertEqual(self.said[-1]['run'][-1], 'org.blender.Blender')
        for id, end in (('flat:org.blender.Blender', 'hearth-flatpak remove org.blender.Blender'), ('part:hearth-forge', 'hearth-part remove hearth-forge'), ('deb:discord', 'hearth-debbox remove discord')):
            pg.blocks()
            n = len(self.ran)
            pg.did('remove:' + id, {})
            self.assertEqual((self.said[-1]['is'], len(self.ran)), ('dialog', n), 'asked first')
            pg.did('remove-yes:' + id, {'yes': True})
            self.assertTrue(' '.join(self.ran[-1][0]).endswith(end), id)
        pg.blocks()
        pg.did('opens:browser', {'at': 1})
        self.assertTrue(' '.join(self.ran[-1][0]).endswith('default-set browser b.desktop'))
        pg.did('starts:0', {'on': False})
        self.assertTrue(' '.join(self.ran[-1][0]).endswith('startup-set discord.desktop off'))
        self.answers['hearth-flatpak remove'] = (1, 'progress: 10 Removing\nerror: it\'s open\n', '')
        pg.blocks()
        with self.assertRaisesRegex(self.p.Fail, 'it\'s open'):
            pg.did('remove-yes:flat:org.blender.Blender', {'yes': True})
        self.assertEqual(pg.busy, {})

    # ---- Accounts
    def accounts(self, admin=True):
        self.answers.update({'hearth-system users': json.dumps({'admin': admin, 'users': [{'name': 'robin', 'fullname': 'Robin', 'me': True, 'admin': admin, 'player': False}, {'name': 'sam', 'fullname': 'Sam', 'me': False, 'admin': False, 'player': False},
                                                                                          {'name': 'hearth-p2', 'fullname': 'x', 'me': False, 'admin': False, 'player': True}]}),
                             'hearth-fingerprint status': '{"reader": false, "fingers": []}', 'tailscale status': '{"BackendState": "Running"}'})
        self.p.hearth_panel_pages.NO_AUTOLOGIN = str(self.put('no-autologin', ''))
        return self.page('accounts')

    def test_accounts_are_the_picture(self):
        with mock.patch.object(self.p.Desk, 'view', return_value={'lock_after_sleep': True}):
            b = self.blocks(self.accounts(), 'accounts')
        r = rows(b)
        self.assertEqual(headings(b), ['Signing in', 'Other people', 'Signed in to'])
        self.assertEqual(list(r), ['Robin', 'Sign in by itself', 'Fingerprint', 'Ask for the password after sleep', 'Sam', 'Add someone', 'Steam', 'Tailscale'])
        self.assertEqual((r['Robin']['sub'], [c['text'] for c in r['Robin']['controls']]), ('You. Can change this PC.', ['Change picture', 'Change password']))
        self.assertFalse(r['Sign in by itself']['controls'][0]['on'])
        self.assertEqual((r['Fingerprint']['sub'], r['Fingerprint']['controls'][0]['able']), ('This PC has no reader', False))
        r = rows(self.accounts(False).blocks())
        self.assertFalse(any(c['able'] for t in ('Sign in by itself', 'Sam', 'Add someone') for c in r[t]['controls']))

    def test_a_password_is_never_on_a_command_line(self):
        pg = self.accounts()
        pg.blocks()
        for id, m in (('password', {}), ('password-old', {'text': 'old one'}), ('password-new', {'text': 'new one'}), ('password-same', {'text': 'new one'})):
            pg.did(id, m)
        self.assertEqual((self.ran[-1][0][2:], json.loads(self.ran[-1][1])), (['password'], {'old': 'old one', 'new': 'new one'}))
        n = len(self.ran)
        for id, m in (('password-old', {'text': 'a'}), ('password-new', {'text': 'new one'})):
            pg.did(id, m)
        with self.assertRaisesRegex(self.p.Fail, 'weren\'t the same'):
            pg.did('password-same', {'text': 'new on'})
        self.assertEqual(len(self.ran), n)
        for id, m in (('add', {}), ('add-name', {'text': 'Kit  Jones'}), ('add-password', {'text': 'secret'})):
            pg.did(id, m)
        self.assertEqual((self.ran[-1][0][2:], json.loads(self.ran[-1][1])), (['user-add', 'kit', 'standard'], {'password': 'secret', 'fullname': 'Kit Jones'}))
        self.assertFalse(any(w in ' '.join(c) for c, _ in self.ran for w in ('old one', 'new one', 'secret')))
        with self.assertRaisesRegex(self.p.Fail, 'already'):
            pg.did('add-name', {'text': 'Sam'})

    def test_accounts_every_control_does_something(self):
        pg = self.accounts()
        pg.blocks()
        for ask, yes, end in (('by-itself', 'by-itself-yes', 'autologin on'), ('remove:sam', 'remove-yes:sam', 'user-remove sam keep-home'), ('wipe:sam', 'wipe-yes:sam', 'user-remove sam delete-home'), ('tail-out', 'tail-out-yes', 'tailscale logout'), ('finger-off', 'finger-off-yes', 'delete all')):
            n = len(self.ran)
            pg.did(ask, {'on': True})
            self.assertEqual((self.said[-1]['id'], len(self.ran)), (yes, n), 'asked first')
            pg.did(yes, {'yes': True})
            self.assertTrue(' '.join(self.ran[-1][0]).endswith(end), ask)
        pg.did('by-itself', {'on': False})
        self.assertTrue(' '.join(self.ran[-1][0]).endswith('autologin off'))
        pg.did('more:sam', {})
        self.assertTrue({'May change this PC', 'Remove with their files'} <= set(rows(self.blocks(pg))))
        pg.did('admin:sam', {'on': True})
        self.assertTrue(' '.join(self.ran[-1][0]).endswith('user-type sam admin'))
        pg.did('picture-file', {'path': '/home/robin/me.png'})
        self.assertTrue(' '.join(self.ran[-1][0]).endswith('picture-set /home/robin/me.png'))
        pg.did('admin:nobody', {'on': True})
        self.assertNotIn('nobody', ' '.join(self.ran[-1][0]))
        self.answers['autologin'] = (126, '', 'Request dismissed')
        with self.assertRaisesRegex(self.p.Fail, 'administrator'):
            pg.did('by-itself', {'on': False})

    # ---- Time and language
    def when(self, **desk):
        view = {'time': {'hours_24': False, 'monday': False}, 'input': {'more': []}}
        view.update(desk)
        self.sets = []
        for n, f in (('view', lambda d: view), ('set', lambda d, k, v: self.sets.append((k, v)))):
            m = mock.patch.object(self.p.Desk, n, f)
            m.start()
            self.addCleanup(m.stop)
        now = time.struct_time((2026, 12, 30, 19, 5, 0, 2, 364, 0))
        m = mock.patch.object(self.p.hearth_panel_pages, 'time', mock.Mock(time=time.time, localtime=lambda: now, strftime=time.strftime))
        m.start()
        self.addCleanup(m.stop)
        self.answers.update({
            'hearth-system timezones': json.dumps({'zones': [{'zone': 'Europe/Berlin', 'region': 'Europe', 'city': 'Berlin', 'offset': '+01:00'}, {'zone': 'America/Los_Angeles', 'region': 'America', 'city': 'Los Angeles', 'offset': '-08:00'}, {'zone': 'America/Chicago', 'region': 'America', 'city': 'Chicago', 'offset': '-06:00'}]}),
            'hearth-system time': '{"timezone": "America/Chicago", "ntp": true, "canNtp": true}', 'hearth-region spell': '{"dictionaries": [{"id": "en_US"}], "settings": {}}',
            'hearth-region status': json.dumps({'lang': 'en_US.UTF-8', 'formats': {'LC_TIME': 'en_US.UTF-8'}, 'locales': [{'id': 'en_US.UTF-8', 'name': 'English (United States)'}, {'id': 'en_GB.UTF-8', 'name': 'English (United Kingdom)'}, {'id': 'C.UTF-8', 'name': 'x'}]}),
            'keyboard-layouts': json.dumps({'layouts': [{'layout': 'de', 'variant': '', 'name': 'German'}, {'layout': 'de', 'variant': 'neo', 'name': 'German (Neo 2)'}]})})
        return self.page('time')

    def test_time_is_the_picture(self):
        self.put('d/hearth/listen/models/ggml-base.bin', 'x')
        self.p.hearth_panel_pages.LISTEN = str(self.d / 'd/hearth/listen')
        b = self.blocks(self.when(), 'time')
        r = rows(b)
        self.assertEqual(headings(b), ['Language', 'Typing'])
        self.assertEqual(list(r), ['7:05 PM, Wednesday, December 30', 'Time zone', 'Clock', 'A week starts on', 'Language', 'Measurements', 'Check spelling', 'Other languages to type in', 'Type by talking'])
        self.assertEqual((r['Time zone']['controls'][0]['names'], r['Time zone']['controls'][0]['at']), (['Central (Chicago)', 'Pacific (Los Angeles)', 'Berlin, Europe (+01:00)'], 0))
        self.assertEqual((r['Clock']['controls'][0]['names'], r['Clock']['controls'][0]['at']), (['7:05 PM', '19:05'], 0))
        self.assertEqual((r['Language']['controls'][0]['at'], r['Measurements']['controls'][0]['at'], r['Check spelling']['controls'][0]['on']), (0, 0, True))
        self.assertEqual((r['Type by talking']['sub'], r['Type by talking']['controls'][0]['text']), ('Runs on this PC, nothing is sent away', 'Super + H'))

    def test_time_every_control_does_something(self):
        pg = self.when(input={'more': ['de']})
        self.assertIn('German', rows(self.blocks(pg)))
        pg.did('add', {})
        self.assertEqual(rows(self.blocks(pg))['Which one']['controls'][0]['names'], ['German (Neo 2)'])
        pg.did('layout', {'at': 0})
        pg.did('drop:0', {})
        pg.did('hours', {'at': 1})
        pg.did('week', {'at': 1})
        self.assertEqual(self.sets, [('more-layouts', ['de', 'de neo']), ('more-layouts', []), ('hours-24', True), ('week-monday', True)])
        for id, m, end in (('ntp', {'on': False}, 'ntp off'), ('zone', {'at': 2}, 'timezone Europe/Berlin'), ('lang', {'at': 1}, 'locale LANG=en_GB.UTF-8 LC_TIME=en_US.UTF-8'),
                           ('measure', {'at': 1}, 'locale LANG=en_US.UTF-8 LC_TIME=en_US.UTF-8 LC_MEASUREMENT=en_GB.UTF-8'), ('spell', {'on': False}, 'hearth-region spell-set')):
            pg.did(id, m)
            self.assertTrue(' '.join(self.ran[-1][0]).endswith(end), (id, self.ran[-1]))
        self.assertEqual(json.loads(self.ran[-1][1]), {'checkerEnabledByDefault': False, 'backgroundCheckerEnabled': False})

    # ---- Accessibility
    def access(self):
        self.sets = []
        view = {'access': {'text': 110, 'zoom': True, 'contrast': False, 'one_key': False, 'keyboard': True, 'colors': 'green', 'flash': False, 'keyboard_by_itself': True}}
        for n, f in (('view', lambda d: view), ('set', lambda d, k, v: self.sets.append((k, v)))):
            m = mock.patch.object(self.p.Desk, n, f)
            m.start()
            self.addCleanup(m.stop)
        self.answers['hearth-access status'] = json.dumps({'settings': {'monoAudio': False}, 'available': {'orca': True}, 'orcaRunning': False})
        self.answers['hearth-access set'] = '{"problems": {}}'
        return self.page('access')

    def test_accessibility_is_the_picture(self):
        b = self.blocks(self.access(), 'access')
        r = rows(b)
        self.assertEqual(headings(b), ['Hearing', 'Hands'])
        self.assertEqual(list(r), ['Bigger text', 'Zoom in', 'Stronger contrast', 'Colors I can\'t tell apart', 'Flash the screen for sounds', 'Same sound in both ears', 'Words for what is said', 'One key at a time', 'Keyboard on the screen', 'Read the screen out loud'])
        self.assertEqual(r['Bigger text']['controls'][0]['says'], '110%')
        self.assertTrue(all(c['able'] for x in r.values() for c in x['controls']))
        self.assertEqual((r['Colors I can\'t tell apart']['controls'][0]['at'], r['Flash the screen for sounds']['controls'][0]['on'], [c.get('text', c.get('on')) for c in r['Keyboard on the screen']['controls']]), (1, False, ['Put it away', True]))

    def test_accessibility_every_control_does_something(self):
        pg = self.access()
        pg.did('text', {'at': 0.3, 'last': False})
        self.assertEqual(self.sets, [])
        for id, m in (('text', {'at': 0.66, 'last': True}), ('contrast', {'on': True}), ('zoom', {'on': False}), ('one-key', {'on': True}), ('keyboard', {'on': False}), ('keyboard-now', {}), ('flash', {'on': True}), ('colors', {'at': 3})):
            pg.did(id, m)
        self.assertEqual(self.sets, [('text-size', 120), ('contrast', True), ('zoom', False), ('one-key', True), ('keyboard-by-itself', False), ('screen-keyboard', False), ('flash', True), ('colors', 'blue')])
        told = [json.loads(c[-1]) for c, _ in self.ran if 'set' in c]
        self.assertEqual(told, [{'textScale': 1.2}, {'highContrast': True}])
        pg.did('mono', {'on': True})
        self.assertEqual(json.loads(self.ran[-1][0][-1]), {'monoAudio': True})
        self.answers['hearth-access set'] = '{"problems": {"screenReader": "Orca isn\'t here"}}'
        with self.assertRaisesRegex(self.p.Fail, 'Orca'):
            pg.did('reader', {'on': True})

    # ---- Privacy and security
    def privacy(self, on=True):
        self.sets = []
        for n, f in (('view', lambda d: {'lock_after_sleep': True, 'lock_when_away': True}), ('set', lambda d, k, v: self.sets.append((k, v)))):
            m = mock.patch.object(self.p.Desk, n, f)
            m.start()
            self.addCleanup(m.stop)
        self.p.hearth_panel_pages.NO_AUTOLOGIN = str(self.put('no-autologin', ''))
        self.p.hearth_panel_pages.COUNT = str(self.d / 'd/nimbus/desktop.json')
        self.answers.update({'hearth-firewall status': json.dumps({'installed': True, 'on': on}), 'hearth-update status': '{"waiting": null}', 'list sources': json.dumps([{'name': 'mic', 'mute': False}, {'name': 'x.monitor', 'mute': False}])})
        return self.page('privacy')

    def test_privacy_is_the_picture(self):
        pg = self.privacy()
        b = self.blocks(pg, 'privacy')
        r = rows(b)
        self.assertEqual(headings(b), ['What apps may use', 'Protection', 'What we get'])
        self.assertEqual(list(r), ['This PC is protected', 'Camera', 'Microphone', 'Where I am', 'Firewall', 'Lock when I\'m away', 'Forget what I opened', 'Send counts of what\'s used'])
        self.assertEqual((r['Camera']['sub'], [c['able'] for c in r['Camera']['controls']]), ('This PC has none', [True, False]))
        self.assertEqual((r['Firewall']['controls'][1]['on'], r['Microphone']['controls'][1]['on'], r['Send counts of what\'s used']['controls'][0]['on']), (True, True, False))
        r = rows(self.privacy(False).blocks())
        self.assertEqual(r['This PC could be safer']['sub'], '1 thing to look at')

    def test_privacy_every_control_does_something(self):
        pg = self.privacy()
        pg.blocks()
        for id, m, end in (('wall', {'on': True}, 'firewall-on'), ('wall-off', {'yes': True}, 'firewall-off'), ('mic', {'on': False}, 'set-source-mute mic 1'), ('forget-yes', {'yes': True}, 'hearth-clipboard clear')):
            pg.did(id, m)
            self.assertTrue(' '.join(self.ran[-1][0]).endswith(end), id)
        self.assertTrue(any(' '.join(c).endswith('recent-forget all') for c, _ in self.ran))
        n = len(self.ran)
        for id in ('wall', 'forget'):
            pg.did(id, {'on': False})
            self.assertEqual((self.said[-1]['is'], len(self.ran)), ('dialog', n), 'asked first')
        pg.did('away', {'on': False})
        self.assertEqual(self.sets, [('lock-when-away', False)])
        pg.did('count', {'on': True})
        self.assertTrue(rows(pg.blocks())['Send counts of what\'s used']['controls'][0]['on'])
        pg.did('each', {})
        self.assertTrue({'Signing in', 'After sleep', 'Updates'} <= set(rows(self.blocks(pg))))

    def test_the_camera_is_off_for_everybody_and_can_come_back(self):
        pg = self.privacy()
        for n, c, s in (('1-4:1.0', '0e', '01'), ('1-4:1.1', '0e', '02'), ('1-5:1.0', '03', '01')):
            for f, v in (('bInterfaceClass', c), ('bInterfaceSubClass', s), ('authorized', '1')):
                self.put('sys/bus/usb/devices/%s/%s' % (n, f), v + '\n')
        self.answers['list source-outputs'] = json.dumps([{'properties': {'application.name': 'Discord'}}, {'properties': {'application.name': 'Brackhorn-Microphone-Test'}}])
        r = rows(pg.blocks())
        self.assertTrue(r['Camera']['controls'][1]['on'])
        self.assertEqual(r['Microphone']['sub'], 'Discord hears you now')
        pg.did('camera', {'on': False})
        self.assertEqual(self.ran[-1][0][-2:], ['camera', 'off'])
        admin = load(ROOT / 'os/system_files/usr/libexec/nimbus/hearth-sysset-admin', 'sysset_c')
        admin.subprocess = mock.Mock()
        at = lambda n: (self.d / 'sys/bus/usb/devices' / n / 'authorized').read_text().strip()
        self.assertEqual(admin.camera('off', str(self.d / 'rules'), str(self.d / 'sys')), {'ok': True, 'on': False, 'cameras': 2})
        self.assertEqual([at(n) for n in ('1-4:1.0', '1-4:1.1', '1-5:1.0')], ['0', '0', '1'])
        self.assertIn('ATTR{bInterfaceClass}=="0e", ATTR{authorized}="0"', (self.d / 'rules/60-camera-off.rules').read_text())
        r = rows(pg.blocks())['Camera']
        self.assertEqual((r['controls'][1]['on'], r['controls'][1]['able'], r['sub']), (False, True, 'Off for everybody, capture cards too'))
        self.put('sys/bus/usb/drivers_probe', '')
        self.assertTrue(admin.camera('on', str(self.d / 'rules'), str(self.d / 'sys'))['on'])
        self.assertEqual((at('1-4:1.0'), list((self.d / 'rules').iterdir())), ('1', []))
        with self.assertRaises(ValueError):
            admin.camera('maybe', str(self.d / 'rules'), str(self.d / 'sys'))

    def test_type_by_talking_gets_its_voice_once_and_checks_it(self):
        pages, pg = self.p.hearth_panel_pages, self.page('time')
        pages.LISTEN = str(self.d / 'listen')
        pages.VOICE_GETS.clear()
        self.assertEqual(pg.talking()['controls'][0]['text'], 'Get it')
        pages.VOICE_URL = 'file://' + str(self.put('voice', 'a voice'))
        run = lambda: mock.patch.object(pages.threading, 'Thread', lambda target, daemon: mock.Mock(start=target))
        with run():
            pg.did('talk-get', {})
        self.assertIn('isn\'t the file', pg.talking()['sub'])
        self.assertFalse(list((self.d / 'listen/models').iterdir()), 'what was wrong is thrown away')
        pages.VOICE_SHA1 = pages.hashlib.sha1(b'a voice').hexdigest()
        with run():
            pg.did('talk-get', {})
        self.assertEqual((pg.talking()['sub'], pg.talking()['controls'][0]['text']), ('Runs on this PC, nothing is sent away', 'Super + H'))
        self.p.shutil = mock.Mock(which=lambda n: None)
        self.assertEqual(pg.talking()['controls'], [])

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
            'tailscale status': '{"BackendState": "Running"}', 'Powered': '', 'bluetoothctl show': 'Controller x\n\tPowered: yes\n',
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
        self.answers.update({'-f WIFI radio': 'disabled\n', 'bluetoothctl show': 'Controller x\n\tPowered: no\n'})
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
        self.answers.update({'bluetoothctl show': 'Controller x\n\tAlias: chris-pc\n\tPowered: yes\n', 'devices Paired': ''.join('Device %s d%d\n' % (MAC % i, i) for i in (1, 2, 3)),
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


class AtOnce(unittest.TestCase):
    """"The Setting app needs to load the setting when clicked on instantly" (the owner, Jan 1, 2027): Bluetooth took 8 seconds on his laptop, Your devices 7."""
    def setUp(self):
        self.p = load(SHELL / 'hearth-pc-panel', 'hearth_pc_panel_once')

    def test_nothing_waits_out_bluetoothctls_own_timeout(self):
        for f in ('hearth-pc-panel', 'hearth-bt'):
            self.assertNotIn("'bluetoothctl', '--timeout'", (SHELL / f).read_text())

    def test_what_takes_long_doesnt_hold_the_page_up_and_isnt_asked_over_and_over(self):
        go, n, woke = self.p.threading.Event(), [], self.p.threading.Event()
        pg = self.p.Page(lambda v: None)
        pg.wake = woke.set

        def slow():
            n.append(1)
            go.wait(5)
            return {'a': 1}
        t = time.monotonic()
        self.assertIsNone(pg.later('x', slow))
        self.assertLess(time.monotonic() - t, 0.5)
        pg.later('x', slow)
        go.set()
        self.assertTrue(woke.wait(5))
        for _ in range(20):
            self.assertEqual(pg.later('x', slow), {'a': 1})
        self.assertEqual(len(n), 1)

    def test_every_page_is_said_once_at_first_and_one_that_breaks_takes_nothing_with_it(self):
        heard, mic = [], []

        class Good(self.p.Page):
            def hear(self, source):
                mic.append(source)

            def blocks(self):
                self.hear('the microphone')
                return [self.later('x', lambda: 'answered')]

        class Bad(self.p.Page):
            def blocks(self):
                raise RuntimeError('no')
        with mock.patch.dict(self.p.PAGES, {'good': Good, 'bad': Bad}, clear=True):
            self.p.first(heard.append)
        self.assertEqual(heard, [{'is': 'first', 'page': 'good', 'blocks': ['answered']}])
        self.assertEqual(mic, [], 'nobody listens to the microphone for a page that isn\'t open')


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

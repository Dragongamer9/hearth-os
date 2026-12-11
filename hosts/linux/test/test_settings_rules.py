"""Bug hunt (Dec 2026, pass 4 b): Settings › Power, Sound, Scan to PDF and Bluetooth (hearth-workspace issues 101-110,
116-121). The pages' small rules live in settings-rules.js and run here with node; the helpers (hearth-powerset,
hearth-buttons, hearth-scan) run here with Python; what can only be seen in the QML is checked in its source."""
import importlib.machinery
import importlib.util
import json
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import unittest
from unittest import mock

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts' / 'linux' / 'desktop' / 'shell'
FIX = pathlib.Path(__file__).resolve().parent / 'fixtures' / 'settings-more'
NODE = shutil.which('node')


def load(path, name):
    loader = importlib.machinery.SourceFileLoader(name, str(path))
    spec = importlib.util.spec_from_loader(name, loader)
    m = importlib.util.module_from_spec(spec)
    loader.exec_module(m)
    return m


def js(body):
    src = (SHELL / 'settings-rules.js').read_text().replace('.pragma library', '')
    r = subprocess.run([NODE, '-e', src + '\n;' + body], capture_output=True, text=True, timeout=30)
    if r.returncode != 0:
        raise AssertionError(r.stderr)
    return json.loads(r.stdout.strip().splitlines()[-1])


def code(name):
    """A QML file without // comments (a comment can't satisfy a check)."""
    return re.sub(r'(?m)(^|\s)//.*$', '', (SHELL / name).read_text())


@unittest.skipUnless(NODE, 'node runs the pages\' rules')
class PowerRules(unittest.TestCase):
    def test_101_a_second_lid_change_builds_on_the_first(self):
        r = js('''
            const read = {battery: "suspend", ac: "suspend", docked: "ignore"};
            const a = lidNext(null, read, "battery", "hibernate");
            const b = lidNext(a, read, "ac", "lock");          // before the first was read back
            console.log(JSON.stringify([a, b, lidNext(null, null, "docked", "suspend")]));''')
        self.assertEqual(r[0], {'battery': 'hibernate', 'ac': 'suspend', 'docked': 'ignore'})
        self.assertEqual(r[1], {'battery': 'hibernate', 'ac': 'lock', 'docked': 'ignore'})
        self.assertEqual(r[2], {'battery': 'suspend', 'ac': 'suspend', 'docked': 'suspend'})
        src = code('SetPowerProfiles.qml')
        self.assertIn('R.lidNext(page.lidPending, page.st ? page.st.lid : null, k, v)', src)
        self.assertIn('current: page.lidShown("battery", "suspend")', src)
        self.assertNotIn('current: page.st ? page.st.lid.', src)

    def test_103_a_failed_awake_check_is_not_nothing(self):
        r = js('''console.log(JSON.stringify([
            awakeState({inhibitors: [], inhibitorsOk: false, inhibitorsWhy: "busctl isn't on this system"}),
            awakeState(null, "Couldn't start hearth-powerset"),
            awakeState({inhibitors: [{mode: "block"}], inhibitorsOk: true}),
            awakeState({inhibitors: []})]));''')
        self.assertEqual((r[0]['ok'], r[0]['why']), (False, "busctl isn't on this system"))
        self.assertEqual((r[1]['ok'], r[1]['why']), (False, "Couldn't start hearth-powerset"))
        self.assertEqual((r[2]['ok'], len(r[2]['list'])), (True, 1))
        self.assertTrue(r[3]['ok'])                     # an older helper without inhibitorsOk
        awake = code('SetPowerAwake.qml')
        self.assertIn('page.failed !== "" ? "Couldn\'t check what\'s keeping it awake"', awake)
        self.assertIn('visible: !!page.list && page.failed === "" && page.blocking.length === 0', awake)
        self.assertIn('onActivated: page.load()', awake)        # Check again: never a dead end
        self.assertIn('"Couldn\'t check right now (" + page.awakeNow.why + ")"', code('SetPower.qml'))

    def test_104_the_real_charge_limit(self):
        r = js('console.log(JSON.stringify([chargeLimitOptions(95), chargeLimitCurrent(95), chargeLimitOptions(80).length, chargeLimitCurrent(null), chargeLimitCurrent(75)]));')
        self.assertEqual([o['value'] for o in r[0]], [60, 80, 95, 100])
        self.assertIn('95%', [o['label'] for o in r[0]][2])
        self.assertEqual((r[1], r[2], r[3], r[4]), (95, 3, 100, 75))
        src = code('SetPower.qml')
        self.assertIn('current: R.chargeLimitCurrent(page.bat ? page.bat.limit : null)', src)
        self.assertNotIn('limit >= 95 ? 100', src)

    def test_105_a_failed_power_mode_change_reads_the_real_one_back(self):
        r = js('''console.log(JSON.stringify([
            powerReply(["mode", "performance"], ""),
            powerReply(["mode", "performance"], "Traceback...\\nKeyError"),
            powerReply(["mode", "performance"], "error: the power service said no"),
            powerReply(["status"], ""),
            powerReply(["status"], "error: no power modes"),
            powerReply(["mode", "balanced"], '{"mode": {"supported": true, "available": ["balanced"], "active": "balanced"}, "tdp": {}}')]));''')
        for x in r[:3]:
            self.assertTrue(x['error'])
            self.assertTrue(x['again'])                 # reads the real mode back
        self.assertEqual((bool(r[3]['error']), r[3]['again'], r[3]['unknown']), (True, False, True))   # never loops
        self.assertEqual((r[4]['again'], r[4]['unknown']), (False, True))
        self.assertEqual((r[5]['error'], r[5]['again'], r[5]['mode']['active']), ('', False, 'balanced'))
        src = code('SetPower.qml')
        self.assertIn('const r = R.powerReply(pw.ran, text);', src)
        self.assertIn('if (r.unknown) page.profile = "";', src)
        self.assertIn('if (r.again) page.power(["status"]);', src)


@unittest.skipUnless(NODE, 'node runs the pages\' rules')
class SoundRules(unittest.TestCase):
    def test_106_107_the_routes_shown_are_the_live_ones(self):
        r = js('''
            const node = {id: 1}, spk = {id: 2}, mic = {id: 3};
            console.log(JSON.stringify([
                linkedPeer([{source: node, target: spk}], node, false) === spk,
                linkedPeer([{source: mic, target: node}], node, true) === mic,
                linkedPeer([], node, false),
                shownOut("Headphones", "Speakers", "TV"), shownOut("", "Speakers", "TV"), shownOut("", "", "TV"),
                shownMic("USB mic", "", "Webcam"), shownMic("Webcam", "", "Webcam"), shownMic("Webcam", "Webcam", "Webcam"), shownMic("", "USB mic", "Webcam")]));''')
        self.assertEqual(r, [True, True, None, 'Headphones', 'Speakers', 'TV', 'USB mic', '', 'Webcam', 'USB mic'])
        mixer = code('Mixer.qml')
        # a move asked for while one runs waits its turn; the label changes only once a move worked; failures are said
        self.assertIn('if (mover.running) { mover.next = { key: key, o: o }; return; }', mixer)
        self.assertIn('if (j && code === 0) { const s = Object.assign({}, mx.sent); s[j.key] = j.name; mx.sent = s; }', mixer)
        self.assertIn('SettingsNav.toast("Couldn\'t move " + j.key', mixer)
        self.assertIn('if (inMover.running) { inMover.next = { key: key, o: o }; return; }', mixer)
        self.assertIn('if (j && code === 0 && !t.startsWith("error: "))', mixer)
        # sendTo no longer changes `sent` before the move (only the stand-in for the test pictures does)
        send = mixer[mixer.index('function sendTo('):mixer.index('Process {', mixer.index('function sendTo('))]
        self.assertEqual(send.count('sent = s'), 1)
        self.assertIn('if (mx.fix) {', send.split('sent = s')[0])
        apps = code('SetSoundApps.qml')
        self.assertIn('PwNodeLinkTracker { id: outLinks; node: app.firstNode }', apps)
        self.assertIn('current: app.out', apps)
        self.assertIn('PwNodeLinkTracker { id: inLinks; node: rec.firstNode }', apps)
        self.assertIn('current: rec.mic', apps)
        self.assertNotIn('page.mixer.inOf(', apps)
        self.assertNotIn('page.mixer.outOf(', apps)


@unittest.skipUnless(NODE, 'node runs the pages\' rules')
class BluetoothRules(unittest.TestCase):
    def test_121_a_bluetooth_search_that_failed_says_so(self):
        r = js('''console.log(JSON.stringify([
            btScan("#@scan 1\\nFailed to start discovery: org.bluez.Error.NotReady\\n#@list\\nDevice 11:22:33:44:55:66 Mouse\\n"),
            btScan("#@scan 0\\nDiscovery started\\n#@list\\nDevice 11:22:33:44:55:66 Mouse\\n"),
            btScan("#@scan 1\\n#@list\\n")]));''')
        self.assertEqual(r[0]['failed'], 'Failed to start discovery: org.bluez.Error.NotReady')
        self.assertIn('Mouse', r[0]['list'])
        self.assertEqual(r[1]['failed'], '')
        self.assertIn('code 1', r[2]['failed'])
        bt = code('SetBluetooth.qml')
        self.assertIn('command: ["sh", "-c", R.BT_SCAN]', bt)
        self.assertIn('if (r.failed) page.message = "Couldn\'t look for new devices: "', bt)

    def test_121_the_look_runs_in_a_shell(self):
        """BT_SCAN with a stand-in bluetoothctl that can't start discovery: the failure and the known devices come
        through, in the sections btScan reads."""
        script = js('console.log(JSON.stringify(BT_SCAN));')
        with tempfile.TemporaryDirectory() as d:
            fake = os.path.join(d, 'bluetoothctl')
            with open(fake, 'w') as f:
                f.write('#!/bin/sh\ncase "$*" in *scan*) echo "[NEW] Device AA:BB:CC:DD:EE:FF Phone"; '
                        'echo "Failed to start discovery: org.bluez.Error.NotReady"; exit 1;; '
                        '*devices*) echo "Device 11:22:33:44:55:66 Mouse";; esac\n')
            os.chmod(fake, 0o755)
            out = subprocess.run(['sh', '-c', script], capture_output=True, text=True, timeout=20,
                                 env=dict(os.environ, PATH=d + os.pathsep + os.environ.get('PATH', ''))).stdout
        r = js('console.log(JSON.stringify(btScan(%s)));' % json.dumps(out))
        self.assertEqual(r['failed'], 'Failed to start discovery: org.bluez.Error.NotReady')
        self.assertIn('Device 11:22:33:44:55:66 Mouse', r['list'])


class Speakers(unittest.TestCase):
    def setUp(self):
        self.src = code('SetSoundSpeakers.qml')

    def test_108_a_waiting_balance_goes_to_the_output_it_was_moved_on(self):
        self.assertIn('page.balFor = page.cur.name; page.balValue = v; balApply.restart();', self.src)
        self.assertIn('const name = page.balFor, n = Math.round(page.balValue * 200 - 100);', self.src)
        self.assertIn('setter.run(["balance", name, String(n)]', self.src)
        self.assertNotIn('setter.run(["balance", page.cur.name, String(', self.src)

    def test_109_centre_shows_once_the_balance_is_off_centre(self):
        # The page's copy of the output takes the balance that was set, then the outputs are read again.
        self.assertIn('Object.assign({}, o, { balance: r.balance })', self.src)
        self.assertIn('r => page.took(r)', self.src)
        self.assertIn("return {'ok': True, 'sink': sink, 'balance': value}", (SHELL / 'hearth-sound').read_text())

    def test_110_a_speaker_lights_when_its_tone_starts(self):
        test = self.src[self.src.index('function test(id)'):]
        test = test[:test.index('\n    }\n') + 6]
        self.assertIn('() => { page.playing = id; stopGlow.restart(); }', test)
        self.assertIn('if (page.playing === id) page.playing = "";', test)
        # nothing lights a speaker before the helper answered
        self.assertEqual(len(re.findall(r'page\.playing = (?:modelData|c)\.id', self.src)), 0)


class AwakeHelper(unittest.TestCase):
    def setUp(self):
        self.p = load(SHELL / 'hearth-powerset', 'hearth_powerset_rules')

    def test_103_a_failed_check_says_why(self):
        with mock.patch.object(self.p.shutil, 'which', return_value=None):
            self.assertEqual(self.p.inhibitors(), ([], "busctl isn't on this system"))
        with mock.patch.object(self.p.shutil, 'which', return_value='/usr/bin/busctl'):
            with mock.patch.object(self.p, 'run', return_value=(1, '')):
                self.assertEqual(self.p.inhibitors()[1], "the system didn't answer (logind)")
            with mock.patch.object(self.p, 'run', return_value=(0, 'not json')):
                self.assertEqual(self.p.inhibitors()[1], "the system's answer couldn't be read")
            with mock.patch.object(self.p, 'run', return_value=(0, json.dumps({'type': 'a(ssssuu)', 'data': [[]]}))):
                self.assertEqual(self.p.inhibitors(), ([], None))
        with mock.patch.object(self.p, 'inhibitors', return_value=([], 'busctl missing')), \
                mock.patch.object(self.p, 'hibernate_check', return_value={'can': False}), \
                mock.patch.object(self.p, 'hybrid_check', return_value={'can': False}), \
                mock.patch.object(self.p, 'batteries', return_value=[]), \
                mock.patch.object(self.p, 'lid', return_value={}), mock.patch.object(self.p, 'has_lid', return_value=False):
            r = self.p.status()
        self.assertEqual((r['inhibitors'], r['inhibitorsOk'], r['inhibitorsWhy']), ([], False, 'busctl missing'))


class SleepAnyway(unittest.TestCase):
    def setUp(self):
        self.hb = load(SHELL / 'hearth-buttons', 'hearth_buttons_rules')

    def go(self, since, answer):
        said, logged, ran = [], [], []
        def call(cmd):
            ran.append(cmd)
            if isinstance(answer, Exception):
                raise answer
            return answer
        rc = self.hb.sleep_anyway('Settings', since=lambda: since, call=call, log=logged.append, out=said.append)
        return rc, said, logged, ran

    def test_102_sleeps_even_while_apps_keep_it_awake(self):
        rc, said, logged, ran = self.go(None, (0, ''))
        self.assertEqual(rc, 0)
        self.assertEqual(ran, [['systemctl', 'suspend', '--check-inhibitors=no']])
        self.assertEqual(json.loads(said[0]), {'ok': True})
        self.assertIn('Settings → sleep', logged[0])

    def test_102_says_why_it_stayed_awake(self):
        rc, said, _, _ = self.go(None, (1, 'Call to Suspend failed: Access denied'))
        self.assertEqual(rc, 1)
        self.assertEqual(said, ['error: The PC stayed awake: Call to Suspend failed: Access denied'])
        rc, said, _, _ = self.go(None, FileNotFoundError('systemctl'))
        self.assertTrue(said[0].startswith('error: The PC stayed awake'))
        rc, said, _, ran = self.go(0.5, (0, ''))
        self.assertEqual((rc, ran), (3, []))
        self.assertIn('Press Sleep now again', said[0])

    def test_102_the_page_waits_for_it(self):
        src = code('SetPowerAwake.qml')
        self.assertIn('sleeper.run(["sleep-anyway", "Desktop Mode: Settings › Power › Apps keeping it awake"], () => {}, e => page.sleepSaid = e)', src)
        self.assertIn('SetJob { id: sleeper; helper: "hearth-buttons" }', src)
        self.assertNotIn('Buttons.sleep(', src)


class ScanPages(unittest.TestCase):
    def setUp(self):
        self.home = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.home, True)
        self.s = load(SHELL / 'hearth-scan', 'hearth_scan_rules')
        self.s.RUN = os.path.join(self.home, 'hearth-scan')
        self.s.LIST = os.path.join(self.s.RUN, 'pages.json')
        os.makedirs(self.s.RUN)
        self.jpg = (FIX / 'scan-page-1.jpg').read_bytes()

    def put(self, name, data=None):
        with open(os.path.join(self.s.RUN, name), 'wb') as f:
            f.write(self.jpg if data is None else data)

    def test_117_a_list_that_cant_be_read_keeps_the_pages(self):
        for n in ('page-1000.jpg', 'page-2000.jpg'):
            self.put(n)
        self.s.save_list([{'file': 'page-1000.jpg', 'dpi': 300}])
        self.s.save_list([{'file': 'page-1000.jpg', 'dpi': 300}, {'file': 'page-2000.jpg', 'dpi': 300}])   # the first is the .bak
        with open(self.s.LIST, 'w') as f:
            f.write('{"half a list')                     # damaged
        self.put('page-3000.jpg')
        scanned = os.path.join(self.s.RUN, 'page-9000.jpg')

        def fake_run(cmd, timeout=300):
            with open(scanned, 'wb') as f:
                f.write(self.jpg)
            return 0, '', ''
        with mock.patch.object(self.s, 'need'), mock.patch.object(self.s, 'run', side_effect=fake_run), \
                mock.patch.object(self.s.time, 'time', return_value=9.0):
            r = self.s.page('dev', '300', '', '')
        self.assertEqual([p['file'] for p in r['pages']], ['page-1000.jpg', 'page-2000.jpg', 'page-3000.jpg', 'page-9000.jpg'])
        self.assertTrue(all(p['dpi'] == 300 for p in r['pages']))
        self.assertIn("couldn't be read", r['note'])
        self.assertTrue(os.path.exists(self.s.LIST + '.damaged'))
        self.s.NOTE = ''
        self.assertEqual(len(self.s.pages()), 4)        # the new list is whole again

    def test_116_remove_takes_the_page_shown(self):
        # A page whose picture can't be read keeps its place in the helper's list (Settings keeps it too, bt_print.rs).
        self.put('page-1.jpg', b'not a picture')
        self.put('page-2.jpg')
        self.put('page-3.jpg')
        self.s.save_list([{'file': 'page-%d.jpg' % i, 'dpi': 150} for i in (1, 2, 3)])
        self.assertEqual(len(self.s.pages()), 3)
        r = self.s.change('remove', '2')
        self.assertEqual([p['file'] for p in r['pages']], ['page-1.jpg', 'page-2.jpg'])

    def test_118_a_jam_keeps_the_pages_and_says_so(self):
        def jam(cmd, timeout=300):
            pat = [a for a in cmd if a.startswith('--batch=')][0][8:]
            with open(pat % 1, 'wb') as f:
                f.write(self.jpg)
            with open(pat % 2, 'wb') as f:
                f.write(self.jpg[:40])                  # cut short by the jam
            return 7, '', 'scanimage: sane_read: Document feeder jammed\n'
        with mock.patch.object(self.s, 'need'), mock.patch.object(self.s, 'run', side_effect=jam):
            r = self.s.feeder('dev', '150', '', 'ADF')
        self.assertEqual(len(r['pages']), 1)
        self.assertIn('Document feeder jammed', r['incomplete'])
        self.assertIn('The pages that scanned are kept', r['incomplete'])
        self.assertEqual(len([n for n in os.listdir(self.s.RUN) if n.startswith('feed-')]), 1)   # the cut one is gone
        self.assertEqual(self.s.feeder_fault(0, ''), '')
        self.assertEqual(self.s.feeder_fault(7, 'scanimage: sane_start: Document feeder out of documents'), '')

    def test_118_the_pages_say_it(self):
        src = code('SetScanPdf.qml')
        self.assertIn('if (r.incomplete) say(r.incomplete, true);', src)
        self.assertIn('else if (r.note) say(r.note, false);', src)

    def test_119_120_only_the_scanner_picked_and_found(self):
        src = code('SetScanPdf.qml')
        self.assertIn('if (page.device !== d) return;', src)
        self.assertIn('readonly property bool canScan: !!opts && device !== "" && !!scanners && scanners.some(s => s.device === device)', src)
        self.assertIn('visible: page.canScan', src)


if __name__ == '__main__':
    unittest.main()

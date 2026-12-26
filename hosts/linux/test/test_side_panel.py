"""The side panel (hosts/linux/desktop/shell/SidePanel.qml, Side*.qml, side.js; hosts/hearth-layout/src/side): what a sentence
becomes, what's said after, what a phone can do; and with the built hearth-layout (HEARTH_LAYOUT_BIN, in hearth-layout.yml) its work
against stand-ins for Ithil, the AI engine, the voices, Hearth Link, Hearth Connect and scrcpy (.github/scripts/side-standins.py)."""
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import time
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SH = ROOT / 'hosts/linux/desktop/shell'
BIN = os.environ.get('HEARTH_LAYOUT_BIN')


def js(code):
    rt = (SH / 'rise-routines.js').read_text().replace('.pragma library', '')
    sd = (SH / 'side.js').read_text().replace('.pragma library', '')
    src = 'const RT=new Function(%s)(),S=new Function(%s)();' % (json.dumps(rt + ';return {stepOf}'), json.dumps(
        sd + ';return {plan,from,said,aboutDrive,driveSay,isJob,can,newest,serialFor,keep,chat,pair,size,LANGS,READS,TABS,glow,theOne,where,moved}'))
    env = 'const env={apps:[{id:"hearth-files",name:"Hearth Files"},{id:"steam",name:"Steam"}],rooms:[{id:"n",name:"Night"}]};'
    r = subprocess.run(['node', '-e', src + env + 'console.log(JSON.stringify(' + code + '))'], capture_output=True, text=True, timeout=60)
    if r.returncode:
        raise AssertionError(r.stderr[-800:])
    return json.loads(r.stdout)


class Rules(unittest.TestCase):
    def test_what_the_pc_does_itself(self):
        for text, want in [
            ('Turn the screen down and play something quiet', [{'k': 'bright', 'by': -1}, {'k': 'music', 'v': 'quiet'}]),
            ('can you mute it?', [{'k': 'volume', 'v': 0}]),
            ('Could you turn the volume up please?', [{'k': 'volume', 'by': 1}]),
            ('Hey Ithil, brightness 60, then open files', [{'k': 'bright', 'v': 60}, {'k': 'open', 'v': 'hearth-files'}]),
            ('turn the sound off', [{'k': 'volume', 'v': 0}]), ('turn the sound back on', [{'k': 'volume', 'v': 'on'}]),
            ('Do not disturb on', [{'k': 'quiet', 'v': True}]), ('pause the music', [{'k': 'music', 'v': 'pause'}]), ('go to Night', [{'k': 'room', 'v': 'n'}])]:
            self.assertEqual(js('S.plan(%s,env,RT.stepOf)' % json.dumps(text)), want, text)

    def test_the_rest_is_for_ithil_and_changes_nothing_here(self):
        for text in ['Why is my screen so dark?', 'tell me a story about light', 'play Bohemian Rhapsody', 'make coffee', 'start a new project and call it Light', 'Is it dark outside?',
                     'make a plan for the weekend in the dark', 'What does battery saver do?', 'turn the screen down and make coffee', 'set a timer for 5 minutes', '', 'x' * 400]:
            self.assertIsNone(js('S.plan(%s,env,RT.stepOf)' % json.dumps(text)), text)

    def test_down_is_never_up(self):
        r = js('Array.from({length:101},(_,n)=>[n,S.from(n,-1),S.from(n,1)])')
        for n, d, u in r:
            self.assertTrue(d <= n <= u and u <= 100, (n, d, u))
            self.assertTrue(n <= 5 or d < n, (n, d))
            self.assertGreaterEqual(d, min(n, 5))

    def test_it_says_what_is_so_now(self):
        self.assertEqual(js('S.said([{k:"bright",now:40},{k:"music",v:"quiet",now:"Constellation"}])'), 'Brightness is at 40%, and Constellation is playing.')
        self.assertEqual(js('S.said([{k:"bright",why:"this screen\'s brightness is set on the screen itself"},{k:"volume",now:{v:20,m:false}}])'),
                         "The volume is at 20%. But this screen's brightness is set on the screen itself.")
        self.assertEqual(js('S.said([{k:"music",v:"play",why:"nothing that plays music is open"}])'), 'Nothing that plays music is open.')

    def test_the_drive(self):
        for t, y in [("What's filling my drive?", True), ('why is my disk so full', True), ('what is taking up all my space', True), ('where did my space go', True), ('drive me home', False), ('tell me about space', False)]:
            self.assertEqual(js('S.aboutDrive(%s)' % json.dumps(t)), y, t)
        r = js('S.driveSay({total:2e12,free:7e11,used:1.3e12,kinds:[{name:"Games",size:412e9}],things:[{title:"Build, 1 to 28",sub:"Iron Horizon",size:61e9,changed:new Date(2026,10,9)/1000}]},new Date(2026,11,26))')
        self.assertEqual(r, 'Games take 412 GB. 1.3 TB of 2 TB is used, 700 GB is free. The biggest single thing is Build, 1 to 28 in Iron Horizon, 61 GB, not changed since November.')

    def test_what_a_phone_can_do(self):
        a = js('S.can({name:"Pixel",sends:["kdeconnect.notification","kdeconnect.sms.messages"],takes:["kdeconnect.photo.request","kdeconnect.share.request"]})')
        self.assertEqual((a['live'], a['notes'], a['photo'], a['files'], a['why']), (True, True, True, True, ''))
        for d in ['{name:"Chris\'s iPhone"}', '{name:"Chris",sends:["kdeconnect.battery"],takes:["kdeconnect.share.request"]}']:
            i = js('S.can(%s)' % d)
            self.assertEqual((i['live'], i['notes'], i['photo'], i['files']), (False, False, False, True), d)
            self.assertIn('Apple', i['why'])
        self.assertTrue(js('S.can({name:"Pixel"})')['live'], 'a Hearth Connect from before it said so')
        self.assertEqual(js('[S.serialFor({ip:"10.77.0.9"},[{serial:"USB1",state:"device"},{serial:"10.77.0.9:5555",state:"device"}]),S.serialFor({ip:"1.2.3.4"},[{serial:"USB1",state:"device"}]),'
                            'S.serialFor({},[{serial:"A",state:"device"},{serial:"B",state:"device"}]),S.serialFor({},[{serial:"A",state:"unauthorized"}])]'), ['10.77.0.9:5555', 'USB1', '', ''])
        self.assertEqual(js('S.newest({notifications:[{title:"Weather",time:9},{title:"Dad",time:5,replyId:"r"}]}).title'), 'Dad')

    def test_how_it_is_connected(self):
        near = '{reachable:true,ip:"10.77.0.9"}'
        self.assertEqual(js('[S.where({installed:false,running:true},%s),S.where({running:true},{reachable:true,ip:"192.168.1.9"}),S.where({running:true},{reachable:false}),S.where({running:true},null),'
                            'S.where({running:false},null),S.where({installed:false},null),S.where(null,null)]' % near),
                         ['Over Hearth Link', 'Over Wi-Fi', 'Not connected', 'No phone is linked yet', 'Phone link is off', "Phone link isn't on this PC", 'Looking for it'])

    def test_what_was_moved_cannot_be_moved_again(self):
        r = js('S.moved([{who:"me",text:"q"},{who:"her",text:"a",cards:[{title:"A",thing:{files:["/a"]},buttons:[1]},{title:"B",thing:{files:["/b"]},buttons:[1]},{title:"C",thing:{files:[]},buttons:[1]}]}],{files:["/a"]},"chris-hearth")')
        self.assertEqual([(c['title'], len(c['buttons']), c.get('note', '')) for c in r[1]['cards']], [('A', 0, 'On chris-hearth now.'), ('B', 1, ''), ('C', 1, '')])
        self.assertEqual(r[0], {'who': 'me', 'text': 'q'})

    def test_what_is_kept(self):
        k = js('S.keep(Array.from({length:90},(_,n)=>({who:"me",text:"a"+n,cards:[1]})).concat([{who:"x",text:"no"},{who:"her",text:""}]))')
        self.assertEqual((len(k), k[-1]), (40, {'who': 'me', 'text': 'a89'}))
        self.assertEqual(js('[S.chat(null),S.chat({chat:7}),S.chat({chat:[null,{who:"her",text:"hi"}]})]'), [[], [], [{'who': 'her', 'text': 'hi'}]])
        self.assertEqual(js('[S.pair(null),S.pair({from:"es",to:"es"}),S.pair({from:"zz",to:"fr"})]'), [{'from': 'en', 'to': 'es'}, {'from': 'es', 'to': 'en'}, {'from': 'en', 'to': 'fr'}])

    def test_the_checks_calls_arrive(self):
        """quickshell's command line takes these for its own commands (ipc listen, ipc wait, ...), wherever they stand in a call."""
        t = (ROOT / '.github/scripts/layouts-run.sh').read_text()
        calls = re.findall(r'(?:^|[;&|{(]\s*|\bdo )sp ([^;|&)\n]*)', t, re.M)
        self.assertGreater(len(calls), 20)
        for c in calls:
            words = re.sub(r'"[^"]*"', '', c).split()
            self.assertFalse({'listen', 'wait', 'show', 'call', 'prop'} & set(words), c)

    def test_it_fits_together(self):
        rs = dict(re.findall(r'\("([a-z]{2})", "([A-Z][a-z]+)"\)', (ROOT / 'hosts/hearth-layout/src/side/talk.rs').read_text().split('];')[0]))
        self.assertEqual(rs, dict(js('S.LANGS')))
        self.assertEqual(set(rs), set(js('S.READS')))
        sh = (SH / 'shell.qml').read_text()
        self.assertIn('Loader { source: "SidePanel.qml"', sh, 'by file name: a problem in it only loses it')
        keys = (SH / 'hearth-system').read_text()
        self.assertEqual(keys.count("('W-c', _ipc('side toggle'))"), 2)
        self.assertNotIn('key="W-c"', (ROOT / 'hosts/linux/desktop/labwc/rc.xml').read_text(), "Super+C was nobody's")
        self.assertIn('SettingsNav.sideShown', (SH / 'Pad.qml').read_text(), 'a controller reaches it')
        self.assertIn('SettingsNav.side.open("phone")', (SH / 'RiseDash.qml').read_text(), "the dashboard's phone card leads here")
        icons = json.loads(re.search(r'var icons = (\{.*\});', (SH / 'icon-data.js').read_text(), re.S).group(1))
        for f in SH.glob('Side*.qml'):
            for n in re.findall(r'(?:name|icon|pic): "([a-z-]+)"', f.read_text()):
                self.assertIn(n, icons, f.name)
        for t in js('S.TABS'):
            self.assertIn(t['icon'], icons)

    def test_a_made_block_is_still_boxed_in(self):
        rs = (ROOT / 'hosts/hearth-layout/src/made.rs').read_text()
        self.assertIn('pub fn run(id: &str, once: bool) -> Value {\n    box_in();\n    look(id, once)\n}', rs)
        self.assertIn('hearth_layout::made::run(', (ROOT / 'hosts/hearth-layout/src/main.rs').read_text())

    def test_her_key_stays_with_her(self):
        rs = (ROOT / 'hosts/hearth-layout/src/side/ithil.rs').read_text()
        self.assertEqual(rs.count('"token"'), 1, 'read in one place')
        for f in SH.glob('Side*.qml'):
            self.assertNotIn('connect.json', f.read_text().replace('hearth-connect', ''), f.name)


@unittest.skipUnless(BIN, 'needs the built hearth-layout (hearth-layout.yml)')
class Work(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.t = pathlib.Path(t.name).resolve()
        self.d, self.home, run = self.t / 'd', self.t / 'home', self.t / 'run'
        for p in (self.d, self.home, run):
            p.mkdir()
        run.chmod(0o700)
        self.env = dict(os.environ, HOME=str(self.home), XDG_RUNTIME_DIR=str(run), HEARTH_SHELL_DIR=str(SH), PATH='%s/bin:%s' % (self.d, os.environ['PATH']))
        for k in ('XDG_DATA_HOME', 'XDG_CONFIG_HOME', 'XDG_STATE_HOME'):
            self.env.pop(k, None)
        self.p = subprocess.Popen([sys.executable, str(ROOT / '.github/scripts/side-standins.py'), str(self.d)], env=self.env)
        self.addCleanup(lambda: (self.p.kill(), self.p.wait()))
        for _ in range(100):
            if (self.d / 'ports.json').exists():
                break
            time.sleep(0.1)
        self.ports = json.loads((self.d / 'ports.json').read_text())
        self.env.update(HEARTH_SIDE_KOKORO_PORT=str(self.ports['voices']), HEARTH_VOICE_STUDIO_PORT='1', HEARTH_ITHIL_PORT=str(self.ports['peer']))

    def side(self, *a, give=None, **env):
        r = subprocess.run([BIN, 'side', *a], input=json.dumps(give) if give is not None else '', capture_output=True, text=True, timeout=60, env=dict(self.env, **env))
        self.assertNotIn('stand-in-key', r.stdout + r.stderr)
        self.assertTrue(r.stdout.strip(), r.stderr[-500:])
        return json.loads(r.stdout.strip().splitlines()[-1])

    def log(self, start=''):
        f = self.d / 'log'
        return [x for x in (f.read_text().splitlines() if f.exists() else []) if x.startswith(start)]

    def test_ithil_here_with_her_key(self):
        self.assertEqual(self.side('ithil-state')['running'], True)
        r = self.side('ithil-talk', give={'text': 'How is it going?'})
        self.assertEqual((r['ok'], r['on']), (True, ''))
        self.assertIn('Quiet night', r['reply'])
        self.assertIn('ithil here /v1/talk Hearth Side Panel {"text": "How is it going?"}', self.log())
        t = self.side('ithil-task', give={'goal': 'Write the notes'})
        self.assertEqual(self.side('ithil-task-state', give={'id': t['task']})['status'], 'running')
        (self.d / 'busy').touch()
        self.assertIn('busy', self.side('ithil-task', give={'goal': 'More'})['error'])
        self.assertFalse(self.side('ithil-task-state', give={'id': '../x'})['ok'])

    def test_a_new_key_and_a_wrong_one(self):
        (self.d / 'key').write_text('another')
        r = self.side('ithil-talk', give={'text': 'Hi'})
        self.assertIn("doesn't let this PC in", r['error'])

    def test_ithil_on_another_device_needs_no_key(self):
        (self.d / 'ithil.off').touch()
        net = self.t / 'net'
        net.mkdir()
        (net / 'net.json').write_text(json.dumps({'running': True, 'peers': [{'name': 'chris-hearth', 'address': '127.0.0.1', 'connected': True}]}))
        r = self.side('ithil-talk', give={'text': 'Hi'}, HEARTH_NET_FIXTURE=str(net))
        self.assertEqual((r['ok'], r['on']), (True, 'chris-hearth'))
        (self.d / 'peer.off').touch()
        r = self.side('ithil-talk', give={'text': 'Hi'}, HEARTH_NET_FIXTURE=str(net))
        self.assertEqual((r['ok'], r['off'], r['installed']), (False, True, False))

    def big(self, name, mb):
        p = self.home / name
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(os.urandom(1 << 20) * mb)
        return p

    def test_the_real_drive_and_a_move(self):
        for n in range(1, 6):
            self.big('Iron Horizon/build-%d.tar' % n, 10)
            os.utime(self.home / ('Iron Horizon/build-%d.tar' % n), (1700000000 + n, 1700000000 + n))
        r = self.side('drive')
        self.assertTrue(r['ok'])
        self.assertAlmostEqual(r['used'] + 0, r['total'] - r['free'], delta=1)
        t = r['things'][0]
        self.assertEqual((t['title'], t['sub'], len(t['files']), t['stays']), ('Build, 1 to 4', 'Iron Horizon', 4, ''))
        self.assertEqual(self.side('devices')['devices'], ['chris-hearth'])
        m = self.side('move', give={'paths': t['files'], 'to': 'chris-hearth'})
        self.assertEqual((m['ok'], m['moved'], m['bytes']), (True, 4, 40 << 20))
        self.assertEqual(sorted(p.name for p in (self.home / 'Iron Horizon').iterdir()), ['build-5.tar'])
        self.assertEqual(len(list((self.d / 'there').iterdir())), 4)

    def test_nothing_goes_unless_it_is_over_there(self):
        a, b = self.big('Videos/a.mp4', 1), self.big('Videos/b.mp4', 1)
        for how, why in (('refuse', "hasn't room"), ('short', "didn't say it has all"), ('changes', 'changed while')):
            (self.d / 'send').write_text(how)
            r = self.side('move', give={'paths': [str(a), str(b)], 'to': 'chris-hearth'})
            self.assertEqual((r['ok'], r['moved'], a.exists(), b.exists()), (False, 0, True, True), how)
            self.assertIn(why, r['error'])
        (self.d / 'send').unlink()
        (self.home / '.app').mkdir()
        hid = self.home / '.app/x'
        hid.write_text('x')
        link = self.home / 'link'
        link.symlink_to(a)
        for bad in (str(hid), str(link), '/etc/hostname', str(self.home / 'Videos/../.app/x'), str(self.home / 'Videos')):
            self.assertFalse(self.side('move', give={'paths': [bad], 'to': 'chris-hearth'})['ok'], bad)
        self.assertTrue(hid.exists() and link.is_symlink())

    def engine(self):
        """hearth_ai_engines.py's own answer, its address the stand-in's."""
        sh = self.t / 'sh'
        sh.mkdir(exist_ok=True)
        (sh / 'hearth_ai_engines.py').write_text('import json,subprocess,sys\nv=json.loads(subprocess.run([sys.executable,%r,"default"],capture_output=True,text=True).stdout)\n'
                                                 'v["openai"]="http://127.0.0.1:%d/v1"\nprint(json.dumps(v))\n' % (str(SH / 'hearth_ai_engines.py'), self.ports['engine']))
        return str(sh)

    def test_translate(self):
        q = {'text': 'Can you bring the truck around to silo four?', 'from': 'en', 'to': 'es'}
        r = self.side('translate', give=q, HEARTH_SHELL_DIR=self.engine())
        self.assertEqual(r.get('text'), '¿Puedes traer el camión al silo cuatro?', r)
        self.assertTrue(self.log('engine qwen3:8b'), 'a model that can write, not one for search')
        (self.d / 'engine.off').touch()
        r = self.side('translate', give=q, HEARTH_SHELL_DIR=self.engine())
        self.assertEqual((r['ok'], r['off']), (False, True))
        self.assertIn("it isn't on", r['error'])

    def test_words_never_leave_his_devices(self):
        sh = self.t / 'far'
        sh.mkdir()
        (sh / 'hearth_ai_engines.py').write_text('print(\'{"label": "Far", "openai": "http://93.184.216.34/v1", "model": "x"}\')')
        r = self.side('translate', give={'text': 'secret', 'from': 'en', 'to': 'es'}, HEARTH_SHELL_DIR=str(sh))
        self.assertEqual(r['error'], "Far isn't on this PC.")

    def test_reading_out_loud(self):
        self.assertTrue(self.side('say', give={'text': 'Hola', 'lang': 'es'})['ok'])
        self.assertEqual(self.log('voices'), ['voices ef_dora Hola'])
        self.assertIn("None of the voices", self.side('say', give={'text': 'Hallo', 'lang': 'de'})['error'])
        (self.d / 'voices.off').touch()
        self.assertTrue(self.side('say', give={'text': 'Hola', 'lang': 'es'})['off'])

    def test_hearing(self):
        self.assertEqual(self.side('hear', 'en')['missing'], 'listen', 'no model yet')
        m = self.home / '.local/share/hearth/listen/models'
        m.mkdir(parents=True)
        (m / 'ggml-small.bin').write_text('x')
        for said, want in (('stop\n', {'ok': True, 'text': 'Can you bring the truck around to silo four?'}), ('', {'ok': True, 'text': '', 'dropped': True})):
            p = subprocess.Popen([BIN, 'side', 'hear', 'en'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env=self.env)
            self.assertIn('listening', p.stdout.readline())
            time.sleep(0.6)
            out, _ = p.communicate(said, timeout=30)
            self.assertEqual(json.loads(out.strip().splitlines()[-1]), want)
        self.assertEqual(list((self.t / 'run/hearth-side').iterdir()), [], 'no recording is left')

    def test_the_phone_live(self):
        v = self.side('phone-tools')
        self.assertEqual((v['here'], v['phones'][0]['serial'], v['phones'][0]['name']), (True, '10.77.0.9:5555', 'Pixel 8'))
        p = subprocess.Popen([BIN, 'side', 'phone-screen', '10.77.0.9:5555'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env=self.env)
        f = json.loads(p.stdout.readline())
        self.assertEqual((f['w'], f['h']), (472, 1024))
        self.assertTrue(pathlib.Path(f['frame']).read_bytes().startswith(b'\xff\xd8'))
        for m in ({'t': 'down', 'x': 0.5, 'y': 0.5}, {'t': 'up', 'x': 0.5, 'y': 0.5}, {'text': 'hi'}, {'key': 'back'}, {'key': 'power'}):
            p.stdin.write(json.dumps(m) + '\n')
        p.stdin.flush()
        time.sleep(0.8)
        out, _ = p.communicate(timeout=20)
        self.assertEqual(json.loads(out.strip().splitlines()[-1]), {'ok': True, 'ended': True})
        got = ''.join(x.split()[1] for x in self.log('phone ') if x != 'phone closed')
        self.assertTrue(got.startswith('0200' + 'fffffffffffffffe' + '000000ec' + '00000200' + '01d80400' + 'ffff'), got[:80])
        self.assertIn('01000000026869', got)
        self.assertTrue(got.endswith('00000000040000000000000000' + '0001000000040000000000000000'), got[-60:])
        self.assertEqual(list((self.t / 'run/hearth-side').iterdir()), [], 'no picture of the phone is left')
        self.assertEqual(self.log('adb rm'), ['adb rm /data/local/tmp/hearth-scrcpy-server.jar'], 'nor anything on the phone')

    def test_its_sound_and_its_mic(self):
        for what in ('phone-sound', 'phone-mic'):
            p = subprocess.Popen([BIN, 'side', what, '10.77.0.9:5555'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env=self.env)
            self.assertEqual(json.loads(p.stdout.readline()), {'on': True}, what)
            out, _ = p.communicate(timeout=20)
            self.assertEqual(json.loads(out.strip().splitlines()[-1]), {'ok': True, 'ended': True}, what)
        got = [x.split()[1] for x in self.log('pactl')]
        self.assertEqual(got, ['load-module', 'load-module', 'unload-module', 'unload-module'], 'the microphone made for it is taken away again; its sound needs none')

    def test_pairing_a_phone(self):
        (self.d / 'unpaired').touch()
        self.assertEqual(self.side('phone-tools')['phones'], [])
        self.assertIn("didn't take it", self.side('phone-pair', give={'address': '192.168.1.20:37123', 'code': '111111'})['error'])
        self.assertIn('six numbers', self.side('phone-pair', give={'address': '192.168.1.20:37123', 'code': '12'})['error'])
        self.assertFalse(self.side('phone-pair', give={'address': '8.8.8.8:37123', 'code': '482913'})['ok'])
        self.assertEqual(self.side('phone-pair', give={'address': '192.168.1.20:37123', 'code': '482 913'}), {'ok': True, 'paired': True, 'connected': True})
        self.assertEqual(len(self.side('phone-tools')['phones']), 1)

    def test_only_the_checked_scrcpy_is_installed(self):
        f = self.t / 'other.tar.gz'
        f.write_bytes(b'not it')
        r = self.side('phone-get', HEARTH_SCRCPY_URL='file://' + str(f))
        self.assertIn("isn't the file Hearth checked", r['error'])
        self.assertEqual(list((self.home / '.local/share/hearth').glob('phone-screen*')), [])


if __name__ == '__main__':
    unittest.main()

"""Hearth's 3D printers (hosts/linux/desktop/shell/hearth_printers.py, docs/PRINTERS.md) against a pretend Flashforge
Adventurer 5M (fake_flashforge_5m.py): finding it, pairing (right and wrong check code), live state over HTTP and over
the older TCP channel, pause / resume / cancel / light, slicing with a stand-in OrcaSlicer over flattened profiles,
upload and start (HTTP and TCP), the printer off, and the list kept safely (red flag 9). The check code only ever goes
through a pretend system password store (secret-tool on PATH), never a file of ours."""
import json
import os
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, '..', '..', '..'))
SHELL = os.path.join(ROOT, 'hosts', 'linux', 'desktop', 'shell')
HELPER = os.path.join(SHELL, 'hearth_printers.py')
sys.path.insert(0, HERE)
import fake_flashforge_5m as ff  # noqa: E402

SECRET_TOOL = r'''#!/usr/bin/env python3
import os, sys, hashlib
d = os.environ['FAKE_SECRETS']
args = [a for a in sys.argv[2:] if not a.startswith('--label')]
f = os.path.join(d, hashlib.sha1(' '.join(args).encode()).hexdigest())
cmd = sys.argv[1]
if cmd == 'store':
    open(f, 'w').write(sys.stdin.read())
elif cmd == 'lookup':
    if not os.path.exists(f): sys.exit(1)
    sys.stdout.write(open(f).read())
elif cmd == 'clear':
    os.path.exists(f) and os.remove(f)
'''

# A stand-in for OrcaSlicer's command line: it checks what Hearth gives it the way OrcaSlicer needs it (the machine
# and process files with nothing left to inherit, a filament, an output folder, the model) and writes plate_1.gcode
# with OrcaSlicer's own notes at the top.
ORCA = r'''#!/usr/bin/env python3
import json, os, sys
a = sys.argv[1:]
def opt(k): return a[a.index(k) + 1]
settings = opt('--load-settings').split(';')
for f in settings + [opt('--load-filaments')]:
    d = json.load(open(f))
    assert d.get('inherits') == '', ('still inherits', f)
m = json.load(open(settings[0]))
assert m['printable_area'] and m['printable_height'] == '220', m
p = json.load(open(settings[1]))
assert p['layer_height'] == '0.2', p
fl = json.load(open(opt('--load-filaments')))
assert fl['nozzle_temperature'] == ['220'], fl
assert a[-1].endswith(('.stl', '.3mf')) and os.path.exists(a[-1])
out = opt('--outputdir')
open(os.path.join(out, 'plate_1.gcode'), 'w').write(
    '; HEADER_BLOCK_START\n; total layers count = 150\n; HEADER_BLOCK_END\n; estimated printing time (normal mode) = 1h 12m 30s\n'
    '; filament used [mm] = 4572.00\n; filament used [g] = 13.62\nG28\nG1 X10 Y10\n')
'''


def put(path, text):
    with open(path, 'w') as f:
        f.write(text if isinstance(text, str) else json.dumps(text))


def stl(path, size):
    """A binary STL box of SIZE mm (two triangles per side is plenty for its size)."""
    x, y, z = size
    v = [(0, 0, 0), (x, 0, 0), (x, y, 0), (0, y, 0), (0, 0, z), (x, 0, z), (x, y, z), (0, y, z)]
    tris = [(0, 1, 2), (0, 2, 3), (4, 5, 6), (4, 6, 7), (0, 1, 5), (0, 5, 4), (2, 3, 7), (2, 7, 6), (1, 2, 6), (1, 6, 5), (0, 3, 7), (0, 7, 4)]
    with open(path, 'wb') as f:
        f.write(b'\0' * 80 + struct.pack('<I', len(tris)))
        for t in tris:
            f.write(struct.pack('<3f', 0, 0, 0))
            for i in t:
                f.write(struct.pack('<3f', *v[i]))
            f.write(b'\0\0')


def profiles(root):
    """OrcaSlicer's profile folder shape with the 5M's names and their inherit chains (values made up)."""
    fl = os.path.join(root, 'Flashforge')
    files = {
        'machine/fdm_flashforge_common.json': {'name': 'fdm_flashforge_common', 'gcode_flavor': 'klipper', 'printable_height': '250'},
        'machine/fdm_adventurer5m_common.json': {'name': 'fdm_adventurer5m_common', 'inherits': 'fdm_flashforge_common',
                                                 'printable_area': ['-110x-110', '110x-110', '110x110', '-110x110'], 'printable_height': '220'},
        'machine/Flashforge Adventurer 5M 0.4 Nozzle.json': {'name': 'Flashforge Adventurer 5M 0.4 Nozzle', 'inherits': 'fdm_adventurer5m_common', 'from': 'system'},
        'process/fdm_process_flashforge_0.20.json': {'name': 'fdm_process_flashforge_0.20', 'layer_height': '0.2'},
        'process/0.20mm Standard @Flashforge AD5M 0.4 Nozzle.json': {'name': '0.20mm Standard @Flashforge AD5M 0.4 Nozzle', 'inherits': 'fdm_process_flashforge_0.20'},
        'filament/fdm_filament_pla.json': {'name': 'fdm_filament_pla', 'nozzle_temperature': ['220']},
        'filament/Generic PLA @Flashforge.json': {'name': 'Generic PLA @Flashforge', 'inherits': 'fdm_filament_pla'},
        'filament/Flashforge PLA Basic.json': {'name': 'Flashforge PLA Basic', 'inherits': 'Generic PLA @Flashforge'},
    }
    for rel, d in files.items():
        p = os.path.join(fl, rel)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        put(p, d)
    put(os.path.join(root, 'Flashforge.json'), {'name': 'Flashforge'})


class Printers(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.bin = os.path.join(self.tmp, 'bin')
        os.makedirs(self.bin)
        os.makedirs(os.path.join(self.tmp, 'secrets'))
        for name, text in (('secret-tool', SECRET_TOOL), ('orca-fake', ORCA)):
            p = os.path.join(self.bin, name)
            put(p, text)
            os.chmod(p, 0o755)
        self.fake = ff.Fake()
        self.env = dict(os.environ, HOME=self.tmp, XDG_CONFIG_HOME=os.path.join(self.tmp, 'config'), XDG_CACHE_HOME=os.path.join(self.tmp, 'cache'),
                        XDG_STATE_HOME=os.path.join(self.tmp, 'state'), PATH=self.bin + os.pathsep + os.environ['PATH'],
                        FAKE_SECRETS=os.path.join(self.tmp, 'secrets'), HEARTH_PRINTERS_PORTS='%d:%d' % (self.fake.http_port, self.fake.tcp_port),
                        HEARTH_PRINTERS_PROBE='127.0.0.1:%d' % self.fake.udp_port, HEARTH_PRINTERS_SETTLE='0')
        for k in ('HEARTH_FORGE_DIR', 'XDG_DATA_HOME'):   # this PC is the made-up one, whatever the tests before set
            self.env.pop(k, None)

    def tearDown(self):
        self.fake.close()
        shutil.rmtree(self.tmp, ignore_errors=True)

    def run_h(self, *args, stdin='', env=None):
        r = subprocess.run([sys.executable, HELPER] + list(args), input=stdin.encode(), capture_output=True, env=env or self.env, timeout=60)
        self.assertTrue(r.stdout.strip(), r.stderr.decode())
        return json.loads(r.stdout.decode().strip().splitlines()[-1])

    def conf(self):
        with open(os.path.join(self.tmp, 'config', 'nimbus', 'printers.json')) as f:
            return json.load(f)

    def pair(self, code=ff.CODE):
        return self.run_h('pair', '--ip', '127.0.0.1', '--serial', ff.SERIAL, stdin=code)

    # ---- the list

    def test_a_new_pc_has_no_printers_and_reading_writes_nothing(self):
        r = self.run_h('list')
        self.assertEqual((r['ok'], r['printers'], r['default']), (True, [], ''), "nobody else's printer is there")
        self.assertFalse(os.path.exists(os.path.join(self.tmp, 'config', 'nimbus', 'printers.json')), 'reading must never write')
        self.assertEqual(self.run_h('states')['printers'], [])

    def test_another_make_by_its_name(self):
        self.assertFalse(self.run_h('add-other', ' ')['ok'])
        self.assertTrue(self.run_h('add-other', 'Ender', '3')['ok'])
        self.assertTrue(self.run_h('add-other', 'Ender', '3')['ok'], 'again: the same one')
        self.run_h('add-other', 'Ender-3')
        r = self.run_h('list')
        self.assertEqual([(p['id'], p['name']) for p in r['printers']], [('stl-ender-3', 'Ender 3'), ('stl-ender-3-2', 'Ender-3')])
        self.assertEqual(r['default'], 'stl-ender-3')
        s = self.run_h('state', 'stl-ender-3')
        self.assertTrue(s['ok'])
        self.assertIsNone(s['online'], "it's never guessed online or offline")
        self.assertIn("can't see", s['stateText'])

    def test_it_finds_the_printer_by_its_own_answer(self):
        r = self.run_h('find', '--wait', '1')
        self.assertTrue(r['ok'], r)
        self.assertEqual(len(r['found']), 1)
        f = r['found'][0]
        self.assertEqual((f['serial'], f['name'], f['model'], f['httpPort'], f['tcpPort'], f['canPair']), (ff.SERIAL, 'Adventurer 5M', 'Adventurer 5M', 8898, 8899, True))
        self.assertFalse(f['added'])

    def test_a_pc_that_had_the_old_list_keeps_its_printer(self):
        d = os.path.join(self.tmp, 'config', 'nimbus')
        os.makedirs(d)
        for before in ({'quality': '0.12mm Fine'}, {'default': 'chiron'}, {'printers': [{'id': 'chiron', 'kind': 'chiron', 'name': 'My Chiron'}]}):
            put(os.path.join(d, 'printers.json'), before)
            self.assertEqual([p['id'] for p in self.run_h('list')['printers']], ['chiron'], before)
        self.pair()
        self.assertEqual([p['name'] for p in self.conf()['printers']], ['My Chiron', 'Adventurer 5M'])
        self.assertEqual(self.conf()['default'], 'ff5m-snmomc9900123')

    def test_the_chiron_stays_on_a_pc_that_printed_with_it(self):
        old = 1798600000   # Dec 30, 2026: the update comes to a PC some days after it's made
        def sign(rel, text='', when=None, root=self.tmp):
            p = os.path.join(root, rel)
            os.makedirs(os.path.dirname(p), exist_ok=True)
            put(p, text)
            if when:
                os.utime(p, (when, when))
            return p
        orca = '.var/app/com.orcaslicer.OrcaSlicer/config/OrcaSlicer/'
        for rel, text, when in (('Hearth/Forge/lantern/exports/lantern.stl', 'solid', old), (orca + 'user/default/machine/My Chiron.json', '{}', None),
                                (orca + 'OrcaSlicer.conf', '{"presets": {"machine": "Anycubic Chiron 0.4 nozzle"}}', None),
                                ('config/PrusaSlicer/printer/Chiron.ini', '', None), ('config/hearth-cad/settings.json', '{"printer": "Anycubic Chiron"}', old)):
            p = sign(rel, text, when)
            r = self.run_h('list')
            self.assertEqual([x['id'] for x in r['printers']], ['chiron'], rel)
            self.assertEqual(r['default'], 'chiron', rel)
            os.remove(p)
            self.assertEqual([x['id'] for x in self.run_h('list')['printers']], ['chiron'], 'it stays when the file goes: ' + rel)
            shutil.rmtree(os.path.join(self.tmp, 'config'))
        self.assertEqual(self.run_h('list')['printers'], [])

    def test_no_sign_no_chiron(self):
        for rel, text in (('Hearth/Forge/lantern/exports/lantern.stl', 'solid'), ('Hearth/Forge/lantern/exports/lantern.glb', ''),
                          ('config/hearth-cad/settings.json', '{"printer": "Anycubic Chiron"}'),
                          ('config/OrcaSlicer/system/Anycubic/machine/Anycubic Chiron 0.4 nozzle.json', '{}'),
                          ('config/OrcaSlicer/OrcaSlicer.conf', '{"presets": {"machine": "Flashforge Adventurer 5M"}}')):
            p = os.path.join(self.tmp, rel)
            os.makedirs(os.path.dirname(p), exist_ok=True)
            put(p, text)
            os.utime(p, (1801000000, 1801000000))   # Jan 26, 2027: after the list changed
        self.assertEqual(self.run_h('list')['printers'], [])
        self.assertFalse(os.path.exists(os.path.join(self.tmp, 'config', 'nimbus', 'printers.json')), 'and nothing is written')
        self.assertTrue(self.run_h('add-other', 'Anycubic', 'Chiron')['ok'])
        self.assertEqual([p['name'] for p in self.run_h('list')['printers']], ['Anycubic Chiron'])

    # ---- pairing

    def test_pairing_keeps_the_code_in_the_password_store_only(self):
        r = self.pair()
        self.assertTrue(r['ok'], r)
        c = self.conf()
        ids = [p['id'] for p in c['printers']]
        self.assertEqual(ids, ['ff5m-snmomc9900123'])
        self.assertEqual(c['default'], 'ff5m-snmomc9900123')
        for root, _, files in os.walk(os.path.join(self.tmp, 'config')):
            for f in files:
                with open(os.path.join(root, f), errors='replace') as fh:
                    self.assertNotIn(ff.CODE, fh.read(), 'the check code is never in a settings file')
        self.assertEqual(self.run_h('find', '--wait', '1')['found'][0]['added'], True)

    def test_a_wrong_check_code_says_so_and_adds_nothing(self):
        r = self.pair('0000')
        self.assertFalse(r['ok'])
        self.assertEqual(r['why'], 'wrong-code')
        self.assertIn('check code is wrong', r['error'])
        self.assertFalse(os.path.exists(os.path.join(self.tmp, 'config', 'nimbus', 'printers.json')))
        self.assertEqual(os.listdir(os.path.join(self.tmp, 'secrets')), [])

    def test_a_printer_that_is_off_says_so(self):
        self.fake.close()
        r = self.pair()
        self.assertFalse(r['ok'])
        self.assertEqual(r['why'], 'off')
        self.assertIn("doesn't answer", r['error'])
        self.fake = ff.Fake()  # for tearDown

    def test_no_password_store_no_pairing(self):
        os.remove(os.path.join(self.bin, 'secret-tool'))
        env = dict(self.env, PATH=self.bin + os.pathsep + '/usr/bin:/bin')
        if shutil.which('secret-tool', path='/usr/bin:/bin'):
            self.skipTest('a real secret-tool is on this runner')
        r = self.run_h('pair', '--ip', '127.0.0.1', '--serial', ff.SERIAL, stdin=ff.CODE, env=env)
        self.assertEqual(r['why'], 'no-keyring')

    # ---- live state

    def test_live_state_over_http(self):
        self.fake.pr.__init__(printing=True)
        self.pair()
        s = self.run_h('state', 'ff5m-snmomc9900123')
        self.assertTrue(s['ok'], s)
        self.assertEqual((s['state'], s['progress'], s['layer'], s['layers'], s['left'], s['file'], s['via']), ('printing', 62.0, 124, 200, 6480, 'quad-mech-base-plate.gcode', 'http'))
        self.assertEqual((s['nozzle'], s['nozzleTarget'], s['bed'], s['bedTarget']), (219.6, 220.0, 59.8, 60.0))
        self.assertTrue(s['online'])
        self.assertTrue(s['light'])
        self.assertEqual(s['stateText'], 'Printing')

    def test_one_picture_from_its_camera_when_one_is_fitted(self):
        try:
            import PIL  # noqa: F401
        except ImportError:
            self.skipTest('Pillow draws the pretend camera')
        self.pair()
        s = self.run_h('state', 'ff5m-snmomc9900123', '--camera')
        self.assertNotIn('cameraFile', s, 'no camera fitted (the 5M comes without one): no picture')
        self.fake.pr.camera = 'http://127.0.0.1:%d/camera' % self.fake.http_port
        s = self.run_h('state', 'ff5m-snmomc9900123', '--camera')
        with open(s['cameraFile'], 'rb') as f:
            jpg = f.read()
        self.assertTrue(jpg.startswith(b'\xff\xd8') and jpg.endswith(b'\xff\xd9'), 'one whole JPEG from the stream')

    def test_live_state_over_tcp_when_the_http_port_is_closed(self):
        self.pair()
        self.fake.close()
        self.fake = ff.Fake(printing=True, http=False)
        env = dict(self.env, HEARTH_PRINTERS_PORTS='9:%d' % self.fake.tcp_port)
        s = self.run_h('state', 'ff5m-snmomc9900123', env=env)
        self.assertTrue(s['ok'], s)
        self.assertEqual((s['state'], s['progress'], s['layer'], s['layers'], s['nozzle'], s['bed'], s['via']), ('printing', 62.0, 124, 200, 219.6, 59.8, 'tcp'))

    def test_the_printer_turned_off_after_pairing(self):
        self.pair()
        self.fake.close()
        s = self.run_h('state', 'ff5m-snmomc9900123')
        self.assertFalse(s['ok'])
        self.assertIs(s['online'], False)
        self.assertEqual(s['why'], 'off')
        self.fake = ff.Fake()

    def test_the_code_changed_on_the_printer(self):
        self.pair()
        old = ff.CODE
        try:
            ff.CODE = 'changed'
            s = self.run_h('state', 'ff5m-snmomc9900123')
        finally:
            ff.CODE = old
        self.assertEqual(s['why'], 'wrong-code')
        self.assertIs(s['online'], True, 'it answered: it is on')

    # ---- control

    def test_pause_resume_cancel_and_the_light(self):
        self.fake.pr.__init__(printing=True)
        self.pair()
        pid = 'ff5m-snmomc9900123'
        r = self.run_h('control', pid, 'pause')
        self.assertTrue(r['ok'] and r['took'], r)
        self.assertEqual(r['state']['state'], 'paused')
        r = self.run_h('control', pid, 'resume')
        self.assertEqual(r['state']['state'], 'printing')
        r = self.run_h('control', pid, 'light-off')
        self.assertTrue(r['took'])
        self.assertFalse(r['state']['light'])
        r = self.run_h('control', pid, 'cancel')
        self.assertEqual(r['state']['state'], 'cancelled')
        self.assertIn(('job', 'pause'), self.fake.pr.log)
        self.assertIn(('job', 'continue'), self.fake.pr.log)
        self.assertIn(('job', 'cancel'), self.fake.pr.log)

    def test_control_over_tcp_when_http_is_closed(self):
        self.pair()
        self.fake.close()
        self.fake = ff.Fake(printing=True, http=False)
        env = dict(self.env, HEARTH_PRINTERS_PORTS='9:%d' % self.fake.tcp_port)
        r = self.run_h('control', 'ff5m-snmomc9900123', 'pause', env=env)
        self.assertTrue(r['ok'], r)
        self.assertEqual(r['state']['state'], 'paused')
        self.assertIn(('tcp', 'M25'), self.fake.pr.log)

    # ---- slicing and printing

    def slice_env(self):
        prof = os.path.join(self.tmp, 'profiles')
        profiles(prof)
        return dict(self.env, HEARTH_ORCA='%s %s|%s' % (sys.executable, os.path.join(self.bin, 'orca-fake'), prof))

    def test_without_orcaslicer_it_says_get_it(self):
        self.pair()
        model = os.path.join(self.tmp, 'cube.stl')
        stl(model, (50.8, 25.4, 12.7))
        env = dict(self.env, PATH=self.bin + os.pathsep + '/nonexistent')
        r = self.run_h('slice', model, '--printer', 'ff5m-snmomc9900123', env=env)
        self.assertEqual(r['why'], 'no-slicer')
        self.assertEqual(r['get'], 'flatpak:com.orcaslicer.OrcaSlicer')

    def test_slice_then_print_over_http(self):
        self.pair()
        env = self.slice_env()
        model = os.path.join(self.tmp, 'Lantern Base.stl')
        stl(model, (50.8, 25.4, 12.7))
        s = self.run_h('slice', model, '--printer', 'ff5m-snmomc9900123', env=env)
        self.assertTrue(s['ok'], s)
        self.assertEqual(s['time'], 4350)
        self.assertEqual((s['grams'], s['ounces'], s['feet'], s['layers']), (13.62, 0.48, 15.0, 150))
        self.assertEqual(s['sizeIn'], [2.0, 1.0, 0.5])
        self.assertEqual(s['bedIn'], [8.66, 8.66, 8.66])
        self.assertTrue(s['fits'])
        self.assertEqual(s['printerName'], 'Adventurer 5M')
        self.assertTrue(s['gcode'].endswith('lantern-base.gcode'))
        r = self.run_h('print', 'ff5m-snmomc9900123', s['job'], env=env)
        self.assertTrue(r['ok'], r)
        self.assertEqual(r['state']['state'], 'printing')
        self.assertEqual(r['state']['file'], 'lantern-base.gcode')
        self.assertIn(('upload', 'lantern-base.gcode', 'true', 'false'), self.fake.pr.log)
        self.assertTrue(self.fake.pr.files['lantern-base.gcode'].startswith(b'; HEADER_BLOCK_START'))

    def test_never_over_a_running_print_and_never_too_big(self):
        self.pair()
        env = self.slice_env()
        model = os.path.join(self.tmp, 'tall.stl')
        stl(model, (50, 50, 300))
        s = self.run_h('slice', model, '--printer', 'ff5m-snmomc9900123', env=env)
        self.assertFalse(s['fits'])
        self.assertEqual(self.run_h('print', 'ff5m-snmomc9900123', s['job'], env=env)['why'], 'too-big')
        small = os.path.join(self.tmp, 'small.stl')
        stl(small, (10, 10, 10))
        s = self.run_h('slice', small, '--printer', 'ff5m-snmomc9900123', env=env)
        self.fake.pr.__init__(printing=True)
        self.assertEqual(self.run_h('print', 'ff5m-snmomc9900123', s['job'], env=env)['why'], 'busy')
        self.assertNotIn('small.gcode', self.fake.pr.files)

    def test_upload_over_tcp_when_http_is_closed(self):
        self.pair()
        env = self.slice_env()
        model = os.path.join(self.tmp, 'cube.stl')
        stl(model, (20, 20, 20))
        s = self.run_h('slice', model, '--printer', 'ff5m-snmomc9900123', env=env)
        self.fake.close()
        self.fake = ff.Fake(http=False)
        env = dict(env, HEARTH_PRINTERS_PORTS='9:%d' % self.fake.tcp_port)
        r = self.run_h('print', 'ff5m-snmomc9900123', s['job'], env=env)
        self.assertTrue(r['ok'], r)
        self.assertIn('cube.gcode', self.fake.pr.files)
        self.assertEqual(self.fake.pr.status, 'printing')
        self.assertIn(('tcp', 'M28'), self.fake.pr.log)
        self.assertIn(('tcp', 'M23'), self.fake.pr.log)

    # ---- rename, default, remove (red flag 9)

    def test_rename_default_remove_keep_everything_else(self):
        self.run_h('add-other', 'Ender 3')
        self.pair()
        pid = 'ff5m-snmomc9900123'
        self.assertTrue(self.run_h('rename', pid, 'Garage', '5M')['ok'])
        self.assertTrue(self.run_h('default', 'stl-ender-3')['ok'])
        self.assertTrue(self.run_h('set', 'filament', 'Flashforge PETG Basic')['ok'])
        self.assertFalse(self.run_h('set', 'filament', 'cheese')['ok'])
        c = self.conf()
        self.assertEqual([p['name'] for p in c['printers']], ['Ender 3', 'Garage 5M'])
        self.assertEqual((c['default'], c['filament']), ('stl-ender-3', 'Flashforge PETG Basic'))
        self.assertTrue(os.path.exists(os.path.join(self.tmp, 'config', 'nimbus', 'printers.json.bak')))
        self.assertTrue(self.run_h('remove', pid)['ok'])
        c = self.conf()
        self.assertEqual([p['id'] for p in c['printers']], ['stl-ender-3'])
        self.assertEqual(c['filament'], 'Flashforge PETG Basic', 'removing a printer keeps the other settings')
        self.assertEqual(os.listdir(os.path.join(self.tmp, 'secrets')), [], 'its check code is cleared too')

    def test_a_damaged_list_is_never_overwritten_with_defaults(self):
        d = os.path.join(self.tmp, 'config', 'nimbus')
        os.makedirs(d)
        put(os.path.join(d, 'printers.json'), '{"printers": [{"id": "chi')
        r = self.run_h('list')
        self.assertEqual(r['printers'], [])
        self.assertTrue(any(f.startswith('printers.json.broken-') for f in os.listdir(d)), 'the damaged file is kept')


class Parts(unittest.TestCase):
    """The pieces where parts meet: units and names (CLAUDE.md quality rules)."""

    def setUp(self):
        sys.path.insert(0, SHELL)
        import hearth_printers
        self.h = hearth_printers

    def test_progress_is_a_ratio_and_time_left_is_seconds(self):
        s = self.h.from_detail({'status': 'printing', 'printProgress': 0.5, 'estimatedTime': 90, 'rightTemp': 0, 'leftTemp': 210.0})
        self.assertEqual((s['progress'], s['left'], s['nozzle']), (50.0, 90, 210.0))
        self.assertEqual(self.h.from_detail({'status': 'pause'})['state'], 'paused')
        self.assertEqual(self.h.from_detail({'status': 'ready', 'printProgress': 1.0})['progress'], None)

    def test_gcode_notes(self):
        f = self.h.gcode_facts('; estimated printing time (normal mode) = 1d 2h 3m 4s\n; total filament used [g] = 1.5\n')
        self.assertEqual((f['time'], f['grams']), (93784, 1.5))

    def test_an_old_printers_short_answer_cannot_be_paired(self):
        a = self.h.parse_answer(b'Adventurer 3'.ljust(140, b'\0'), '10.0.0.5')
        self.assertFalse(a['canPair'])
        self.assertIsNone(self.h.parse_answer(b'short', '10.0.0.5'))

    def test_addresses(self):
        self.assertTrue(self.h.valid_ip('192.168.1.50'))
        self.assertTrue(self.h.valid_ip('printer.local'))
        self.assertFalse(self.h.valid_ip('192.168.1.500'))
        self.assertFalse(self.h.valid_ip('rm -rf'))


if __name__ == '__main__':
    unittest.main()

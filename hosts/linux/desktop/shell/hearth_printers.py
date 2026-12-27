#!/usr/bin/python3
"""hearth_printers: Hearth's 3D printers, one part every app shares (docs/PRINTERS.md).

Settings › Hearth › 3D printers (both Settings apps), Hearth Forge's "Send it to" and Hearth Layout's Live block all ask
this one file, so a printer works the same everywhere. It knows two kinds today, and the list holds any number:

  * "flashforge-5m": a Flashforge Adventurer 5M / 5M Pro on your home network, in LAN-only mode. Found by its own
    discovery answer (UDP), paired with its serial number and check code, read live through its HTTP API (port 8898,
    every request carries the serial number and check code), and, where that port is closed, its older text channel
    (TCP 8899: ~M119, ~M27, ~M105, ~M28/~M29 upload). Our own code, written from the public descriptions in
    docs/PRINTERS.md; nothing copied from other projects.
  * "chiron" (named after the first one): any other printer, by the name you give it: Hearth Forge saves an STL for it
    (Hearth CAD or your own slicer prints it). Hearth can't see its state over the network, and says so.

A new PC's list is empty: nobody else's printer is on it (test_nothing_personal.py).

The check code is a password: it comes in on stdin only, is kept in the system's password store (secret-tool, the
same as Hearth Forge's Tripo3D key: hearth-app printers, key <printer id>) and is never printed, logged or written to a
file. Your printers list is ~/.config/nimbus/printers.json, written only through hearth_settings_io (atomic, a .bak,
merged under its lock: red flag 9). Reading never writes.

Every command prints one JSON object (ok true/false; an error is in plain words, with "why" a short code for the app):

  list                                    your printers and the default
  find [--wait S]                         printers answering on this network
  pair --ip IP --serial SN [--name N]     check the code (stdin) with the printer, keep it, add the printer
  state ID [--camera]                     live: idle/printing/paused…, progress, layer, time left, temps, file, light
                                          (--camera: also one picture from its camera, if it has one)
  control ID pause|resume|cancel|light-on|light-off
  slice MODEL --printer ID                OrcaSlicer's own command line with the printer's profiles: G-code + summary
  print ID JOB                            upload JOB's G-code (from slice) and start it
  add-other NAME                          a printer Hearth can't talk to: Hearth Forge saves an STL for it
  rename ID NAME · remove ID · default ID · set KEY VALUE (filament, quality, levelFirst)
  orca                                    is OrcaSlicer here, and how it's run
"""
import base64
import calendar
import glob
import json
import os
import re
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
import zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import hearth_settings_io as sio  # noqa: E402

HTTP_PORT = 8898
TCP_PORT = 8899
# The list used to start with this one on every PC. A PC that saved something about its printers while it did keeps it
# (its settings never change by themselves); a new PC starts empty.
CHIRON = {'id': 'chiron', 'kind': 'chiron', 'name': 'Anycubic Chiron', 'model': 'Anycubic Chiron'}
KINDS = {'flashforge-5m': 'Flashforge Adventurer 5M', 'chiron': 'Another printer'}
# What OrcaSlicer calls the Adventurer 5M's own profiles (resources/profiles/Flashforge, OrcaSlicer 2.x)
ORCA_MACHINE = {'Adventurer 5M': 'Flashforge Adventurer 5M 0.4 Nozzle', 'Adventurer 5M Pro': 'Flashforge Adventurer 5M Pro 0.4 Nozzle'}
ORCA_PROCESS = {'Adventurer 5M': '@Flashforge AD5M 0.4 Nozzle', 'Adventurer 5M Pro': '@Flashforge AD5M Pro 0.4 Nozzle'}
QUALITIES = ['0.12mm Fine', '0.20mm Standard', '0.24mm Draft']
FILAMENTS = ['Flashforge PLA Basic', 'Flashforge PLA Matte', 'Flashforge PETG Basic', 'Flashforge HS PLA', 'Flashforge ABS Basic', 'Flashforge TPU 95A']
ORCA_FLATPAK = 'com.orcaslicer.OrcaSlicer'
# Plain words for what the printer said (its own answers: code 1 "Access code is different", 1 "SN is different",
# -2 "Lan mode error", 2 "Printer is Busy.", 3 "File does not exist.")
SAY = {
    'off': "The printer doesn't answer at {ip}. Is it on and on the same Wi-Fi as this PC?",
    'no-network': "This PC isn't on a network right now, so it can't reach the printer.",
    'wrong-code': "The printer says that check code is wrong. Look at Settings › Network on its screen and type it again.",
    'wrong-serial': "The printer at {ip} has a different serial number. Check it on the printer's screen.",
    'lan-mode': "The printer is in cloud mode. Turn on LAN-only mode on its screen (Settings › Network), then Try again.",
    'busy': 'The printer is busy with another job. Wait for it to finish, or cancel it first.',
    'no-code': "This PC doesn't have the printer's check code any more. Pair it again in Settings › Hearth › 3D printers.",
    'no-keyring': "This PC has no password store to keep the check code in, so the printer couldn't be paired.",
    'not-yours': "That printer isn't in your list.",
}


# ------------------------------------------------------------------ where things are

def home():
    return os.environ.get('HOME') or os.path.expanduser('~')


def conf_path():
    base = os.environ.get('XDG_CONFIG_HOME') or os.path.join(home(), '.config')
    return os.path.join(base, 'nimbus', 'printers.json')


def cache_dir():
    base = os.environ.get('XDG_CACHE_HOME') or os.path.join(home(), '.cache')
    d = os.path.join(base, 'hearth', 'printers')
    os.makedirs(d, exist_ok=True)
    return d


def out(obj, code=None):
    print(json.dumps(obj))
    sys.stdout.flush()
    return code if code is not None else (0 if obj.get('ok') else 1)


def fail(why, **kw):
    ip = kw.get('ip', '')
    r = {'ok': False, 'why': why, 'error': kw.pop('error', None) or SAY.get(why, why).format(ip=ip or 'its address')}
    r.update(kw)
    return r


def slug(s):
    return re.sub(r'[^a-z0-9]+', '-', (s or '').lower()).strip('-')[:40]


# ------------------------------------------------------------------ your printers (red flag 9: only through sio)

def read_conf():
    return sio.load_json(conf_path(), {})


def printers(c=None):
    c = read_conf() if c is None else c
    ps = c.get('printers')
    if not isinstance(ps, list):
        return before_lists(c)
    return [p for p in ps if isinstance(p, dict) and p.get('id')]


def before_lists(c):
    """No list was ever saved: the printer that was there from the start stays where it was used."""
    old = c.get('default') == 'chiron' or any(k in c for k in ('filament', 'quality', 'levelFirst'))
    return [dict(CHIRON)] if old or was_used() else []


# Every PC's list started with it until this change reached it: two weeks and more for the update to get there.
LIST_WAS_CHIRON = calendar.timegm((2027, 1, 15, 0, 0, 0))


def was_used():
    """Signs that this PC printed with the Chiron without ever saving a printer setting: a model Hearth Forge got ready for it (an STL from
    before the list changed), its profile in a slicer, or Hearth CAD's own settings naming it (from before too: it was CAD's to start with)."""
    conf = os.environ.get('XDG_CONFIG_HOME') or os.path.join(home(), '.config')
    data = os.environ.get('XDG_DATA_HOME') or os.path.join(home(), '.local', 'share')
    orca = os.path.join(home(), '.var', 'app', ORCA_FLATPAK, 'config', 'OrcaSlicer')

    def found(pattern, by_name=False, before=False):
        for f in glob.iglob(pattern, recursive=True):
            try:
                st = os.stat(f)
                if not os.path.isfile(f) or before and st.st_mtime >= LIST_WAS_CHIRON:
                    continue
                if by_name:
                    if 'chiron' in os.path.basename(f).lower():
                        return True
                elif st.st_size < 2_000_000:
                    with open(f, encoding='utf-8', errors='replace') as fh:
                        if 'chiron' in fh.read().lower():
                            return True
            except OSError:
                continue
        return False
    forge = os.environ.get('HEARTH_FORGE_DIR') or os.path.join(home(), 'Hearth', 'Forge')
    for f in glob.iglob(os.path.join(glob.escape(forge), '*', 'exports', '*.stl')):
        try:
            if os.path.getmtime(f) < LIST_WAS_CHIRON:
                return True
        except OSError:
            continue
    # (only what's yours in a slicer: its own list of every printer there is has the Chiron on every PC)
    for d in (orca, os.path.join(conf, 'OrcaSlicer')):
        if found(os.path.join(glob.escape(d), 'user', '**', '*'), by_name=True) or found(os.path.join(glob.escape(d), 'OrcaSlicer.conf')):
            return True
    if found(os.path.join(glob.escape(conf), 'PrusaSlicer', 'printer', '*'), by_name=True) or found(os.path.join(glob.escape(data), 'cura', '*', 'machine_instances', '*'), by_name=True):
        return True
    return any(found(os.path.join(glob.escape(b), '[Hh]earth*[Cc][Aa][Dd]*', '*.' + e), before=True) for b in (conf, data) for e in ('json', 'conf', 'toml', 'ini'))


def keep_the_old_one():
    """Once: a PC where the signs were found gets the printer in its own list, so it stays when those files go."""
    c = read_conf()
    if not isinstance(c.get('printers'), list) and before_lists(c):
        change_list(lambda ps, d: ps)


def default_id(c=None):
    c = read_conf() if c is None else c
    ps = printers(c)
    d = c.get('default')
    if any(p['id'] == d for p in ps):
        return d
    return ps[0]['id'] if ps else ''


def find_printer(pid):
    return next((p for p in printers() if p.get('id') == pid), None)


def change_list(fn):
    """Change the list under the settings lock: it's written only once you change it."""
    def apply(d):
        ps = d.get('printers')
        if not isinstance(ps, list):
            ps = before_lists(d)
        d['printers'] = fn(ps, d) or ps
    return sio.update_json(conf_path(), apply)


# ------------------------------------------------------------------ the check code: the system's password store only

def secret_attrs(pid):
    return ['hearth-app', 'printers', 'key', pid]


def secret_get(pid):
    if not shutil.which('secret-tool'):
        return ''
    try:
        r = subprocess.run(['secret-tool', 'lookup'] + secret_attrs(pid), capture_output=True, timeout=20)
    except (OSError, subprocess.SubprocessError):
        return ''
    return r.stdout.decode('utf-8', 'replace').strip() if r.returncode == 0 else ''


def secret_put(pid, label, code):
    if not shutil.which('secret-tool'):
        return False
    try:
        r = subprocess.run(['secret-tool', 'store', '--label=' + label] + secret_attrs(pid), input=code.encode(), capture_output=True, timeout=30)
    except (OSError, subprocess.SubprocessError):
        return False
    return r.returncode == 0


def secret_clear(pid):
    if shutil.which('secret-tool'):
        try:
            subprocess.run(['secret-tool', 'clear'] + secret_attrs(pid), capture_output=True, timeout=20)
        except (OSError, subprocess.SubprocessError):
            pass


# ------------------------------------------------------------------ the network: HTTP 8898

class Unreachable(Exception):
    """Nothing answered (refused, timed out, no route): why is 'off' or 'no-network'."""
    def __init__(self, why, detail=''):
        super().__init__(detail)
        self.why = why


def _net_why(e):
    s = str(getattr(e, 'reason', e)).lower()
    if 'network is unreachable' in s or 'no route' in s:
        return 'no-network'
    return 'off'


def http_post(ip, path, body, timeout=4.0, port=None):
    url = 'http://%s:%d%s' % (ip, port or HTTP_PORT, path)
    req = urllib.request.Request(url, data=json.dumps(body).encode(), headers={'Content-Type': 'application/json'}, method='POST')
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            raw = r.read(2_000_000)
    except urllib.error.HTTPError as e:
        if e.code == 404:
            return {'code': 404, 'message': 'not here'}
        raise Unreachable('off', 'it said %d' % e.code)
    except (urllib.error.URLError, OSError, socket.timeout) as e:
        raise Unreachable(_net_why(e), str(e))
    try:
        return json.loads(raw.decode('utf-8', 'replace'))
    except ValueError:
        raise Unreachable('off', 'not JSON')


def answer_why(r):
    """The printer's own answer to a code we can act on (None: it worked)."""
    code = r.get('code')
    msg = str(r.get('message', '')).lower()
    if code == 0:
        return None
    if code == -2 or 'lan mode' in msg:
        return 'lan-mode'
    if code == 1 and ('sn' in msg.split() or 'sn is' in msg):
        return 'wrong-serial'
    if code == 1:
        return 'wrong-code'
    if code == 2:
        return 'busy'
    return 'printer-said'


def auth(p, code):
    return {'serialNumber': p.get('serial', ''), 'checkCode': code}


def http_upload(ip, p, code, path, name, print_now=True, level=False, timeout=600, port=None):
    with open(path, 'rb') as f:
        data = f.read()
    boundary = '----hearth%x' % int(time.time() * 1000)
    body = b''.join([
        ('--%s\r\n' % boundary).encode(),
        ('Content-Disposition: form-data; name="gcodeFile"; filename="%s"\r\n' % name.replace('"', '')).encode(),
        b'Content-Type: application/octet-stream\r\n\r\n', data, b'\r\n',
        ('--%s--\r\n' % boundary).encode()])
    headers = {'Content-Type': 'multipart/form-data; boundary=' + boundary, 'serialNumber': p.get('serial', ''), 'checkCode': code,
               'fileSize': str(len(data)), 'printNow': 'true' if print_now else 'false', 'levelingBeforePrint': 'true' if level else 'false'}
    req = urllib.request.Request('http://%s:%d/uploadGcode' % (ip, port or HTTP_PORT), data=body, headers=headers, method='POST')
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            return json.loads(r.read(100_000).decode('utf-8', 'replace') or '{}')
    except urllib.error.HTTPError as e:
        if e.code == 404:
            return {'code': 404, 'message': 'not here'}
        raise Unreachable('off', 'it said %d' % e.code)
    except (urllib.error.URLError, OSError, socket.timeout) as e:
        raise Unreachable(_net_why(e), str(e))
    except ValueError:
        return {'code': -1, 'message': 'not JSON'}


# ------------------------------------------------------------------ the older channel: TCP 8899 (no code needed)

class Tcp:
    """One session on the printer's text channel: ~M601 S1 first, ~M602 at the end."""

    def __init__(self, ip, port=None, timeout=4.0):
        try:
            self.s = socket.create_connection((ip, port or TCP_PORT), timeout=timeout)
        except OSError as e:
            raise Unreachable(_net_why(e), str(e))
        self.s.settimeout(timeout)
        self.buf = b''
        r = self.cmd('M601 S1')
        if 'fail' in r.lower():
            self.close()
            raise Unreachable('busy', 'another program has the printer')

    def cmd(self, c, data=None):
        self.s.sendall(('~%s\r\n' % c).encode())
        if data is not None:
            self._until_ok()
            self.s.sendall(data)
            return ''
        return self._until_ok()

    def _until_ok(self):
        end = time.time() + 15
        while time.time() < end:
            m = re.search(rb'(^|\r?\n)ok\r?\n', self.buf)
            if m:
                text, self.buf = self.buf[:m.start()], self.buf[m.end():]
                return text.decode('utf-8', 'replace')
            try:
                chunk = self.s.recv(4096)
            except OSError as e:
                raise Unreachable('off', str(e))
            if not chunk:
                raise Unreachable('off', 'it closed the connection')
            self.buf += chunk
        raise Unreachable('off', 'no answer')

    def close(self):
        try:
            self.s.sendall(b'~M602\r\n')
        except OSError:
            pass
        try:
            self.s.close()
        except OSError:
            pass


def tcp_state(ip, port=None):
    t = Tcp(ip, port)
    try:
        info, status, prog, temps = t.cmd('M115'), t.cmd('M119'), t.cmd('M27'), t.cmd('M105')
    finally:
        t.close()

    def field(text, key):
        m = re.search(r'%s:\s*([^\r\n]*)' % re.escape(key), text)
        return m.group(1).strip() if m else ''
    ms = field(status, 'MachineStatus').upper()
    state = {'READY': 'idle', 'BUILDING_FROM_SD': 'printing', 'BUILDING_COMPLETED': 'done', 'PAUSED': 'paused'}.get(ms, 'busy' if ms else 'idle')
    if field(status, 'MoveMode').upper() == 'PAUSED':
        state = 'paused'
    byte = re.search(r'byte\s+(\d+)\s*/\s*(\d+)', prog)
    layer = re.search(r'Layer:\s*(\d+)\s*/\s*(\d+)', prog)
    nozzle = re.search(r'T0:\s*([\d.]+)\s*/\s*([\d.]+)', temps)
    bed = re.search(r'B:\s*([\d.]+)\s*/\s*([\d.]+)', temps)
    pct = None
    if byte and int(byte.group(2)) > 0:
        pct = round(100.0 * int(byte.group(1)) / int(byte.group(2)), 1)
    return {
        'state': state, 'progress': pct if state in ('printing', 'paused', 'done') else None,
        'layer': int(layer.group(1)) if layer else None, 'layers': int(layer.group(2)) if layer else None, 'left': None,
        'nozzle': float(nozzle.group(1)) if nozzle else None, 'nozzleTarget': float(nozzle.group(2)) if nozzle else None,
        'bed': float(bed.group(1)) if bed else None, 'bedTarget': float(bed.group(2)) if bed else None,
        'file': field(status, 'CurrentFile'), 'light': field(status, 'LED') == '1', 'camera': '',
        'firmware': field(info, 'Firmware'), 'machine': field(info, 'Machine Type'), 'via': 'tcp'}


def tcp_control(ip, what, port=None):
    t = Tcp(ip, port)
    try:
        t.cmd({'pause': 'M25', 'resume': 'M24', 'cancel': 'M26', 'light-on': 'M146 r255 g255 b255 F0', 'light-off': 'M146 r0 g0 b0 F0'}[what])
    finally:
        t.close()


def tcp_upload(ip, path, name, port=None):
    with open(path, 'rb') as f:
        data = f.read()
    t = Tcp(ip, port, timeout=30)
    try:
        t.cmd('M28 %d 0:/user/%s' % (len(data), name), data=data)
        r = t.cmd('M29')
        if 'not aviable' in r.lower() or 'error' in r.lower():
            raise Unreachable('off', 'the upload was cut short')
        t.cmd('M23 0:/user/%s' % name)
    finally:
        t.close()


# ------------------------------------------------------------------ live state

STATES = {'ready': 'idle', 'printing': 'printing', 'pause': 'paused', 'pausing': 'paused', 'paused': 'paused', 'heating': 'heating',
          'completed': 'done', 'cancel': 'cancelled', 'canceling': 'cancelled', 'busy': 'busy', 'error': 'error', 'calibrate_doing': 'busy',
          'cloud_slicing': 'busy', 'sending': 'busy', 'unzipping': 'busy'}
WORDS = {'idle': 'Ready', 'printing': 'Printing', 'paused': 'Paused', 'heating': 'Heating up', 'done': 'Finished',
         'cancelled': 'Cancelled', 'busy': 'Busy', 'error': 'Needs you: look at its screen'}


def from_detail(d):
    st = STATES.get(str(d.get('status', '')).lower(), 'busy' if d.get('status') else 'idle')
    prog = d.get('printProgress')
    try:
        prog = round(float(prog) * 100.0, 1) if prog is not None else None
    except (TypeError, ValueError):
        prog = None

    def num(k):
        try:
            return float(d[k]) if d.get(k) is not None else None
        except (TypeError, ValueError):
            return None
    return {
        'state': st, 'progress': prog if st in ('printing', 'paused', 'heating', 'done') else None,
        'layer': d.get('printLayer'), 'layers': d.get('targetPrintLayer'),
        'left': int(d['estimatedTime']) if isinstance(d.get('estimatedTime'), (int, float)) and st in ('printing', 'paused', 'heating') else None,
        'nozzle': num('rightTemp') if num('rightTemp') else num('leftTemp'), 'nozzleTarget': num('rightTargetTemp') if num('rightTargetTemp') else num('leftTargetTemp'),
        'bed': num('platTemp'), 'bedTarget': num('platTargetTemp'),
        'file': d.get('printFileName') or '', 'light': d.get('lightStatus') == 'open', 'camera': d.get('cameraStreamUrl') or '',
        'firmware': d.get('firmwareVersion') or '', 'machine': d.get('name') or '', 'via': 'http'}


def model_of(pid_hex, fallback='Adventurer 5M'):
    return {'35': 'Adventurer 5M', '0x23': 'Adventurer 5M', '36': 'Adventurer 5M Pro', '0x24': 'Adventurer 5M Pro'}.get(str(pid_hex).lower(), fallback)


def read_state(p, code, http_port=None, tcp_port=None):
    """Live, never saved: the HTTP API first; its older text channel only when port 8898 doesn't answer at all."""
    ip = p.get('ip', '')
    try:
        r = http_post(ip, '/detail', auth(p, code), port=http_port)
    except Unreachable as e:
        try:
            s = tcp_state(ip, tcp_port)
        except Unreachable:
            raise e
        return s
    why = answer_why(r)
    if why:
        raise Unreachable(why, str(r.get('message', '')))
    return from_detail(r.get('detail') or {})


def camera_picture(url, pid, timeout=4.0):
    """One picture from the printer's camera (MJPEG): the first whole JPEG, kept as a file to show. '' if none."""
    if not url or not re.match(r'^https?://', url):
        return ''
    try:
        with urllib.request.urlopen(url, timeout=timeout) as r:
            buf = b''
            while len(buf) < 4_000_000:
                chunk = r.read(16384)
                if not chunk:
                    break
                buf += chunk
                a = buf.find(b'\xff\xd8')
                if a >= 0:
                    b = buf.find(b'\xff\xd9', a + 2)
                    if b >= 0:
                        jpg = buf[a:b + 2]
                        path = os.path.join(cache_dir(), '%s-camera.jpg' % slug(pid))
                        tmp = path + '.tmp'
                        with open(tmp, 'wb') as f:
                            f.write(jpg)
                        os.replace(tmp, path)
                        return path
    except (urllib.error.URLError, OSError, socket.timeout, ValueError):
        return ''
    return ''


def ports():
    """Tests run a pretend printer on other ports (HEARTH_PRINTERS_PORTS=HTTP:TCP); a real one uses 8898 and 8899."""
    v = os.environ.get('HEARTH_PRINTERS_PORTS', '')
    if ':' in v:
        a, b = v.split(':', 1)
        return int(a), int(b)
    return None, None


def live(p, camera=False):
    now = int(time.time() * 1000)
    base = {'id': p['id'], 'name': p.get('name', ''), 'kind': p.get('kind', ''), 'checkedAt': now}
    if p.get('kind') == 'chiron':
        base.update(ok=True, online=None, state='unknown', stateText="Hearth can't see this printer's state: Hearth Forge saves an STL for it, printed from Hearth CAD")
        return base
    code = secret_get(p['id'])
    if not code:
        base.update(fail('no-code'), online=None)
        return base
    hp, tp = ports()
    try:
        s = read_state(p, code, hp, tp)
    except Unreachable as e:
        base.update(fail(e.why, ip=p.get('ip', '')), online=False if e.why in ('off', 'no-network') else True)
        return base
    base.update(s)
    base.update(ok=True, online=True, stateText=WORDS.get(s['state'], s['state']))
    if camera and s.get('camera'):
        base['cameraFile'] = camera_picture(s['camera'], p['id'])
    return base


# ------------------------------------------------------------------ finding printers (their own discovery answer)

def parse_answer(data, ip):
    """A printer's discovery answer: name (0x00, 128 bytes), command port 0x84, PID 0x88, status 0x8A, HTTP port 0x8E,
    serial (0x92, 128 bytes) on the newer firmware (196 bytes or more); 140-byte answers are older printers."""
    if len(data) < 140:
        return None
    name = data[0:128].split(b'\0', 1)[0].decode('utf-8', 'replace').strip()
    cmd_port, _vid, pid, status = struct.unpack('>HHHH', data[0x84:0x8C])
    r = {'ip': ip, 'name': name or 'A Flashforge printer', 'tcpPort': cmd_port, 'pid': pid, 'status': ['ready', 'busy', 'error'][status] if status < 3 else 'unknown'}
    if len(data) >= 196:
        r['httpPort'] = struct.unpack('>H', data[0x8E:0x90])[0]
        r['serial'] = data[0x92:0x92 + 128].split(b'\0', 1)[0].decode('utf-8', 'replace').strip()
        r['model'] = model_of(hex(pid))
        r['kind'] = 'flashforge-5m' if pid in (0x23, 0x24) else 'flashforge'
        r['canPair'] = pid in (0x23, 0x24)
    else:
        r.update(model='An older Flashforge', kind='flashforge-old', canPair=False)
    return r


def find(wait=3.0):
    targets = [('225.0.0.9', 19000), ('255.255.255.255', 48899), ('225.0.0.9', 8899)]
    probe = os.environ.get('HEARTH_PRINTERS_PROBE', '')
    if probe:
        h, port = probe.rsplit(':', 1)
        targets = [(h, int(port))]
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    found = {}
    try:
        s.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
        s.setsockopt(socket.IPPROTO_IP, socket.IP_MULTICAST_TTL, 2)
        s.bind(('', 0))
        sent = 0
        for t in targets:
            try:
                s.sendto(b'hearth', t)
                sent += 1
            except OSError:
                pass
        if not sent:
            return fail('no-network', found=[])
        end = time.time() + wait
        while time.time() < end:
            s.settimeout(max(0.05, end - time.time()))
            try:
                data, addr = s.recvfrom(2048)
            except socket.timeout:
                break
            except OSError:
                break
            a = parse_answer(data, addr[0])
            if a:
                found[a.get('serial') or a['ip']] = a
    finally:
        s.close()
    mine = {p.get('serial') for p in printers() if p.get('serial')}
    lst = sorted(found.values(), key=lambda x: x['name'])
    for a in lst:
        a['added'] = a.get('serial') in mine
    return {'ok': True, 'found': lst}


# ------------------------------------------------------------------ pairing, and the list

def valid_ip(ip):
    parts = ip.split('.')
    return len(parts) == 4 and all(x.isdigit() and 0 <= int(x) <= 255 for x in parts) or bool(re.match(r'^[a-zA-Z0-9][a-zA-Z0-9.-]{0,79}$', ip) and not ip.replace('.', '').isdigit())


def pair(ip, serial, name, code):
    ip, serial, code = ip.strip(), serial.strip(), code.strip()
    if not valid_ip(ip):
        return fail('bad-ip', error="That isn't an address: it's four numbers like 192.168.1.50, on the printer's screen under Settings › Network.")
    if not serial:
        return fail('bad-serial', error="Type the printer's serial number: it's on its screen under Settings › Network.")
    if not code:
        return fail('bad-code', error="Type the printer's check code: it's on its screen under Settings › Network.")
    p = {'serial': serial, 'ip': ip}
    hp, tp = ports()
    try:
        r = http_post(ip, '/detail', auth(p, code), port=hp)
    except Unreachable as e:
        return fail(e.why, ip=ip)
    why = answer_why(r)
    if why == 'printer-said' and r.get('code') == 404:
        return fail('old-firmware', error="The printer at %s doesn't have the local API. Update its firmware from its screen (Settings › About › Update), then Try again." % ip)
    if why:
        return fail(why, ip=ip)
    d = r.get('detail') or {}
    model = model_of(d.get('pid', ''), 'Adventurer 5M')
    pid = 'ff5m-' + slug(serial)
    label = (name or '').strip()[:60] or d.get('name') or ('Flashforge ' + model)
    if not secret_put(pid, 'Hearth: check code for %s' % label, code):
        return fail('no-keyring')
    entry = {'id': pid, 'kind': 'flashforge-5m', 'name': label, 'model': model, 'ip': ip, 'serial': serial}

    def add(ps, c):
        ps = [x for x in ps if x.get('id') != pid]
        ps.append(entry)
        if not any(x.get('id') == c.get('default') and x.get('kind') != 'chiron' for x in ps):
            c['default'] = pid
        return ps
    change_list(add)
    s = from_detail(d)
    return {'ok': True, 'printer': entry, 'state': s, 'stateText': WORDS.get(s['state'], s['state'])}


def add_other(name):
    """A printer Hearth can't talk to (any make): Hearth Forge offers it, and saves an STL for it."""
    name = (name or '').strip()[:60]
    if not name:
        return fail('bad-name', error='Type a name for it first, like the one on the printer.')
    entry = {'id': '', 'kind': 'chiron', 'name': name, 'model': name}

    def add(ps, c):
        same = next((x for x in ps if x.get('kind') == 'chiron' and x.get('name') == name), None)
        if same:
            entry.update(same)
            return ps
        base = pid = 'stl-' + (slug(name) or 'printer')
        n = 1
        while any(x.get('id') == pid for x in ps):
            n += 1
            pid = '%s-%d' % (base, n)
        entry['id'] = pid
        if not any(x.get('id') == c.get('default') for x in ps):
            c['default'] = ps[0]['id'] if ps else pid
        return ps + [entry]
    change_list(add)
    return {'ok': True, 'printer': entry}


def rename(pid, name):
    name = (name or '').strip()[:60]
    if not name:
        return fail('bad-name', error='A printer needs a name.')
    if not find_printer(pid):
        return fail('not-yours')

    def ch(ps, c):
        for x in ps:
            if x.get('id') == pid:
                x['name'] = name
        return ps
    change_list(ch)
    return {'ok': True}


def remove(pid):
    if not find_printer(pid):
        return fail('not-yours')

    def apply(d):
        ps = d.get('printers')
        if not isinstance(ps, list):
            ps = before_lists(d)
        ps = [x for x in ps if x.get('id') != pid]
        d['printers'] = ps
        if d.get('default') == pid or not any(x.get('id') == d.get('default') for x in ps):
            d['default'] = ps[0]['id'] if ps else ''
    sio.update_json(conf_path(), apply)
    secret_clear(pid)
    return {'ok': True}


def set_default(pid):
    if not find_printer(pid):
        return fail('not-yours')
    sio.merge_json(conf_path(), {'default': pid}, who='you')
    return {'ok': True}


def set_pref(k, v):
    if k == 'filament' and v in FILAMENTS or k == 'quality' and v in QUALITIES:
        sio.merge_json(conf_path(), {k: v}, who='you')
    elif k == 'levelFirst' and v in ('true', 'false'):
        sio.merge_json(conf_path(), {k: v == 'true'}, who='you')
    else:
        return fail('bad-setting', error="That isn't one of the choices.")
    return {'ok': True}


def listing():
    try:
        keep_the_old_one()
    except Exception:   # (a settings folder that can't be written: it's still shown)
        pass
    c = read_conf()
    return {'ok': True, 'printers': printers(c), 'default': default_id(c), 'filament': c.get('filament', FILAMENTS[0]),
            'quality': c.get('quality', '0.20mm Standard'), 'levelFirst': bool(c.get('levelFirst', False)), 'filaments': FILAMENTS, 'qualities': QUALITIES,
            'secretStore': bool(shutil.which('secret-tool'))}


# ------------------------------------------------------------------ control

def control(pid, what):
    p = find_printer(pid)
    if not p:
        return fail('not-yours')
    if p.get('kind') != 'flashforge-5m':
        return fail('no-control', error="Hearth can't control this printer over the network.")
    code = secret_get(pid)
    if not code:
        return fail('no-code')
    hp, tp = ports()
    ip = p.get('ip', '')
    if what in ('pause', 'resume', 'cancel'):
        body = dict(auth(p, code), payload={'cmd': 'jobCtl_cmd', 'args': {'jobID': '', 'action': {'pause': 'pause', 'resume': 'continue', 'cancel': 'cancel'}[what]}})
    elif what in ('light-on', 'light-off'):
        body = dict(auth(p, code), payload={'cmd': 'lightControl_cmd', 'args': {'status': 'open' if what == 'light-on' else 'close'}})
    else:
        return fail('bad-control', error='Pause, Resume, Cancel or the light.')
    try:
        r = http_post(ip, '/control', body, port=hp)
        why = answer_why(r)
        if why == 'printer-said' and r.get('code') == 404:
            tcp_control(ip, what, tp)
        elif why:
            return fail(why, ip=ip)
    except Unreachable as e:
        try:
            tcp_control(ip, what, tp)
        except Unreachable:
            return fail(e.why, ip=ip)
    # The printer says Success to anything it understood the shape of, so what it does now is read back (red flag 18)
    time.sleep(float(os.environ.get('HEARTH_PRINTERS_SETTLE', '1.0')))
    s = live(p)
    want = {'pause': ('paused',), 'resume': ('printing', 'heating'), 'cancel': ('cancelled', 'idle', 'done')}.get(what)
    took = True
    if want and s.get('ok'):
        took = s.get('state') in want
    elif what.startswith('light') and s.get('ok'):
        took = bool(s.get('light')) == (what == 'light-on')
    return {'ok': True, 'took': took, 'state': s}


# ------------------------------------------------------------------ OrcaSlicer: found, its profiles, its command line

def orca():
    """How OrcaSlicer is run here and where its profiles are, or None. HEARTH_ORCA (tests): 'CMD|PROFILES'."""
    env = os.environ.get('HEARTH_ORCA', '')
    if '|' in env:
        cmd, prof = env.split('|', 1)
        return {'run': cmd.split(), 'profiles': prof, 'how': 'test'}
    local = os.path.join(home(), '.local', 'bin')
    for name in ('orca-slicer', 'OrcaSlicer', 'orcaslicer'):
        exe = shutil.which(name) or shutil.which(name, path=local)
        if exe:
            real = os.path.realpath(exe)
            for prof in (os.path.join(os.path.dirname(real), '..', 'share', 'OrcaSlicer', 'resources', 'profiles'),
                         os.path.join(os.path.dirname(real), 'resources', 'profiles'), '/usr/share/OrcaSlicer/resources/profiles'):
                if os.path.isfile(os.path.join(prof, 'Flashforge.json')):
                    return {'run': [exe], 'profiles': os.path.normpath(prof), 'how': 'installed'}
    if shutil.which('flatpak'):
        for scope in ('--user', '--system'):
            try:
                r = subprocess.run(['flatpak', 'info', scope, '--show-location', ORCA_FLATPAK], capture_output=True, timeout=20)
            except (OSError, subprocess.SubprocessError):
                continue
            loc = r.stdout.decode().strip()
            if r.returncode == 0 and loc:
                hits = glob.glob(os.path.join(loc, 'files', 'share', '*', 'resources', 'profiles', 'Flashforge.json')) + \
                    glob.glob(os.path.join(loc, 'files', '*', 'resources', 'profiles', 'Flashforge.json')) + \
                    glob.glob(os.path.join(loc, 'files', 'share', '*', 'profiles', 'Flashforge.json'))
                if hits:
                    return {'run': ['flatpak', 'run', scope, ORCA_FLATPAK], 'profiles': os.path.dirname(hits[0]), 'how': 'flatpak', 'flatpak': True}
    return None


def profile_index(root):
    """name -> path for every profile JSON, the Flashforge folder's own first (a name may be in more than one)."""
    idx = {}
    vendors = sorted(d for d in os.listdir(root) if os.path.isdir(os.path.join(root, d)))
    vendors.sort(key=lambda v: (v != 'Flashforge', v != 'OrcaFilamentLibrary', v))
    for v in vendors:
        for kind in ('machine', 'process', 'filament'):
            for f in glob.glob(os.path.join(root, v, kind, '**', '*.json'), recursive=True):
                try:
                    with open(f, encoding='utf-8') as fh:
                        n = json.load(fh).get('name')
                except (OSError, ValueError):
                    continue
                if n:
                    idx.setdefault((kind, n), f)
    return idx


def resolve(idx, kind, name, depth=0):
    """A profile with everything it inherits filled in (OrcaSlicer's own system profiles are a chain)."""
    if depth > 12:
        raise ValueError('the profiles go round in a circle at %s' % name)
    f = idx.get((kind, name))
    if not f:
        raise KeyError(name)
    with open(f, encoding='utf-8') as fh:
        d = json.load(fh)
    parent = d.get('inherits') or ''
    base = resolve(idx, kind, parent, depth + 1) if parent else {}
    base.update(d)
    base['inherits'] = ''
    return base


def flat_profiles(o, model, quality, filament):
    idx = profile_index(o['profiles'])
    m_name = ORCA_MACHINE.get(model, ORCA_MACHINE['Adventurer 5M'])
    p_name = '%s %s' % (quality, ORCA_PROCESS.get(model, ORCA_PROCESS['Adventurer 5M']))
    machine = resolve(idx, 'machine', m_name)
    process = resolve(idx, 'process', p_name)
    fil = resolve(idx, 'filament', filament)
    for d, n in ((machine, m_name), (process, p_name), (fil, filament)):
        d['name'] = n
        d['from'] = 'User'
    return machine, process, fil


def bbox(path):
    """The model's size (mm, x y z) from the STL or 3MF itself."""
    lo, hi = [1e30] * 3, [-1e30] * 3

    def add(x, y, z):
        for i, v in enumerate((x, y, z)):
            lo[i] = min(lo[i], v)
            hi[i] = max(hi[i], v)
    low = path.lower()
    if low.endswith('.3mf'):
        with zipfile.ZipFile(path) as z:
            for n in z.namelist():
                if n.lower().endswith('.model'):
                    for m in re.finditer(rb'<vertex\s+x="([-\d.eE+]+)"\s+y="([-\d.eE+]+)"\s+z="([-\d.eE+]+)"', z.read(n)):
                        add(float(m.group(1)), float(m.group(2)), float(m.group(3)))
    else:
        with open(path, 'rb') as f:
            data = f.read()
        n = struct.unpack('<I', data[80:84])[0] if len(data) >= 84 else 0
        if len(data) == 84 + n * 50 and n > 0:
            for i in range(n):
                o = 84 + i * 50 + 12
                for k in range(3):
                    add(*struct.unpack('<fff', data[o + k * 12:o + k * 12 + 12]))
        else:
            for m in re.finditer(rb'vertex\s+([-\d.eE+]+)\s+([-\d.eE+]+)\s+([-\d.eE+]+)', data):
                add(float(m.group(1)), float(m.group(2)), float(m.group(3)))
    if hi[0] < lo[0]:
        return None
    return [round(hi[i] - lo[i], 2) for i in range(3)]


def bed_of(machine):
    try:
        pts = [tuple(float(v) for v in s.split('x')) for s in machine.get('printable_area', [])]
        xs, ys = [p[0] for p in pts], [p[1] for p in pts]
        return [max(xs) - min(xs), max(ys) - min(ys), float(machine.get('printable_height', 0))]
    except (ValueError, TypeError, AttributeError):
        return None


def gcode_facts(text):
    """Print time (s) and filament (g, mm) from OrcaSlicer's own notes in the G-code."""
    def secs(s):
        t = 0
        for n, u in re.findall(r'(\d+)\s*([dhms])', s):
            t += int(n) * {'d': 86400, 'h': 3600, 'm': 60, 's': 1}[u]
        return t
    r = {'time': None, 'grams': None, 'mm': None, 'layers': None}
    m = re.search(r';\s*(?:estimated printing time|total estimated time)[^=:\n]*[=:]\s*([^\n;]+)', text)
    if m:
        r['time'] = secs(m.group(1))
    m = re.search(r';\s*(?:total filament (?:used|weight) \[g\]|filament used \[g\])\s*[=:]\s*([\d.]+)', text)
    if m:
        r['grams'] = float(m.group(1))
    m = re.search(r';\s*filament used \[mm\]\s*[=:]\s*([\d.]+)', text)
    if m:
        r['mm'] = float(m.group(1))
    m = re.search(r';\s*total layers? count\s*[=:]\s*(\d+)', text)
    if m:
        r['layers'] = int(m.group(1))
    return r


def slice_model(model_path, pid):
    p = find_printer(pid)
    if not p:
        return fail('not-yours')
    if p.get('kind') != 'flashforge-5m':
        return fail('no-slice', error='Only network printers are sliced here: the others get an STL for Hearth CAD.')
    if not os.path.isfile(model_path) or not model_path.lower().endswith(('.stl', '.3mf')):
        return fail('bad-model', error='Hearth slices an .stl or .3mf model.')
    o = orca()
    if not o:
        return fail('no-slicer', error="OrcaSlicer isn't on this PC. Get it from the Hearth Store (it's free), then Try again.", get='flatpak:' + ORCA_FLATPAK)
    c = read_conf()
    quality, filament = c.get('quality', '0.20mm Standard'), c.get('filament', FILAMENTS[0])
    try:
        machine, process, fil = flat_profiles(o, p.get('model', 'Adventurer 5M'), quality, filament)
    except (KeyError, ValueError, OSError) as e:
        return fail('no-profile', error="OrcaSlicer here hasn't got the Adventurer 5M's %s profile (%s). Update OrcaSlicer from the Hearth Store." % ('printer' if 'Nozzle' in str(e) else 'filament or quality', e))
    size = bbox(model_path)
    bed = bed_of(machine)
    job = tempfile.mkdtemp(prefix='job-', dir=cache_dir())
    files = {}
    for k, d in (('machine', machine), ('process', process), ('filament', fil)):
        files[k] = os.path.join(job, k + '.json')
        with open(files[k], 'w', encoding='utf-8') as f:
            json.dump(d, f)
    src = os.path.join(job, 'model' + os.path.splitext(model_path)[1].lower())
    shutil.copyfile(model_path, src)
    outdir = os.path.join(job, 'out')
    os.makedirs(outdir)
    cmd = list(o['run'])
    if o.get('flatpak'):
        cmd.insert(cmd.index(ORCA_FLATPAK), '--filesystem=' + job)
    cmd += ['--slice', '0', '--load-settings', '%s;%s' % (files['machine'], files['process']), '--load-filaments', files['filament'],
            '--allow-newer-file', '--outputdir', outdir, '--export-3mf', 'result.gcode.3mf', src]
    try:
        r = subprocess.run(cmd, capture_output=True, timeout=1800, cwd=job)
    except subprocess.TimeoutExpired:
        return fail('slice-failed', error='OrcaSlicer took more than 30 minutes, so it was stopped.')
    except OSError as e:
        return fail('slice-failed', error="OrcaSlicer couldn't start (%s)." % e)
    gc = sorted(glob.glob(os.path.join(outdir, '*.gcode')))
    if not gc:
        for f in glob.glob(os.path.join(outdir, '*.3mf')) + glob.glob(os.path.join(job, '*.3mf')):
            with zipfile.ZipFile(f) as z:
                names = [n for n in z.namelist() if n.endswith('.gcode')]
                if names:
                    path = os.path.join(outdir, 'plate_1.gcode')
                    with open(path, 'wb') as w:
                        w.write(z.read(sorted(names)[0]))
                    gc = [path]
                    break
    if r.returncode != 0 or not gc:
        err = (r.stderr or r.stdout).decode('utf-8', 'replace').strip().splitlines()
        return fail('slice-failed', error='OrcaSlicer couldn\'t slice it: %s' % (err[-1][:240] if err else 'it gave no reason (exit %d)' % r.returncode))
    with open(gc[0], 'rb') as f:
        text = f.read().decode('utf-8', 'replace')
    facts = gcode_facts(text[:200_000] + '\n' + text[-200_000:])
    name = slug(os.path.splitext(os.path.basename(model_path))[0]) or 'model'
    final = os.path.join(job, name + '.gcode')
    shutil.move(gc[0], final)
    fits = None if not size or not bed else all(size[i] <= bed[i] + 0.01 for i in range(3))
    summary = {'ok': True, 'job': job, 'gcode': final, 'printer': p['id'], 'printerName': p.get('name', ''), 'model': os.path.basename(model_path),
               'time': facts['time'], 'grams': facts['grams'], 'mm': facts['mm'], 'layers': facts['layers'],
               'sizeMm': size, 'sizeIn': [round(v / 25.4, 2) for v in size] if size else None, 'bedIn': [round(v / 25.4, 2) for v in bed] if bed else None,
               'fits': fits, 'filament': filament, 'quality': quality, 'feet': round(facts['mm'] / 304.8, 1) if facts['mm'] else None,
               'ounces': round(facts['grams'] / 28.3495, 2) if facts['grams'] else None, 'orca': o['how']}
    sio.write_json(os.path.join(job, 'summary.json'), summary)
    return summary


def print_job(pid, job):
    p = find_printer(pid)
    if not p:
        return fail('not-yours')
    try:
        with open(os.path.join(job, 'summary.json'), encoding='utf-8') as f:
            s = json.load(f)
    except (OSError, ValueError):
        return fail('no-job', error='That sliced model is gone. Slice it again.')
    if os.path.realpath(job).rsplit(os.sep, 1)[0] != os.path.realpath(cache_dir()) or s.get('printer') != pid:
        return fail('no-job', error='That sliced model was for another printer. Slice it again.')
    if s.get('fits') is False:
        return fail('too-big', error="It's bigger than the printer's bed, so it wasn't sent.")
    code = secret_get(pid)
    if not code:
        return fail('no-code')
    gcode = s['gcode']
    name = os.path.basename(gcode)
    hp, tp = ports()
    ip = p.get('ip', '')
    level = bool(read_conf().get('levelFirst', False))
    # Never over a print that's running
    try:
        cur = read_state(p, code, hp, tp)
    except Unreachable as e:
        return fail(e.why, ip=ip)
    if cur.get('state') in ('printing', 'paused', 'heating', 'busy'):
        return fail('busy')
    try:
        r = http_upload(ip, p, code, gcode, name, True, level, port=hp)
        why = answer_why(r)
        if why == 'printer-said' and r.get('code') == 404:
            tcp_upload(ip, gcode, name, tp)
        elif why:
            return fail(why, ip=ip)
    except Unreachable as e:
        try:
            tcp_upload(ip, gcode, name, tp)
        except Unreachable:
            return fail(e.why, ip=ip)
    time.sleep(float(os.environ.get('HEARTH_PRINTERS_SETTLE', '1.0')))
    return {'ok': True, 'sent': name, 'state': live(p)}


# ------------------------------------------------------------------ the command line

def main(argv):
    if not argv:
        print(__doc__)
        return 2
    cmd, rest = argv[0], argv[1:]

    def opt(k, d=''):
        return rest[rest.index(k) + 1] if k in rest and rest.index(k) + 1 < len(rest) else d
    if cmd == 'list':
        return out(listing())
    if cmd == 'find':
        return out(find(float(opt('--wait', '3'))))
    if cmd == 'pair':
        code = sys.stdin.read(200).strip()
        return out(pair(opt('--ip'), opt('--serial'), opt('--name'), code))
    if cmd == 'state' and rest:
        p = find_printer(rest[0])
        return out(live(p, '--camera' in rest) if p else fail('not-yours'))
    if cmd == 'states':
        return out({'ok': True, 'printers': [live(p) for p in printers()]})
    if cmd == 'control' and len(rest) >= 2:
        return out(control(rest[0], rest[1]))
    if cmd == 'slice' and rest:
        return out(slice_model(rest[0], opt('--printer', default_id())))
    if cmd == 'print' and len(rest) >= 2:
        return out(print_job(rest[0], rest[1]))
    if cmd == 'add-other':
        return out(add_other(' '.join(rest)))
    if cmd == 'rename' and len(rest) >= 2:
        return out(rename(rest[0], ' '.join(rest[1:])))
    if cmd == 'remove' and rest:
        return out(remove(rest[0]))
    if cmd == 'default' and rest:
        return out(set_default(rest[0]))
    if cmd == 'set' and len(rest) >= 2:
        return out(set_pref(rest[0], ' '.join(rest[1:])))
    if cmd == 'orca':
        o = orca()
        return out({'ok': bool(o), 'how': o['how'] if o else '', 'get': 'flatpak:' + ORCA_FLATPAK})
    print(__doc__)
    return 2


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))

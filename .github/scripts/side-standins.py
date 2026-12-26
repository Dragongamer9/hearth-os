#!/usr/bin/env python3
"""Stand-ins for what the side panel talks to (hosts/linux/desktop/shell/SidePanel.qml, hosts/hearth-layout/src/side), for its tests
(hosts/linux/test/test_side_panel.py) and its pictures (layouts-run.sh): none of these is on a check's PC.

  side-standins.py DIR [--fixed]     writes DIR/bin (adb, scrcpy, ffmpeg, pactl, hearth-connect, hearth-link, whisper-cli, pw-record, pw-play, brightnessctl,
                                     hearth-player), then serves until ended, on free ports (--fixed: the real ones):
     Ithil's API        with her key from $HOME/HearthAI/connect.json, which it writes; a wrong or missing key is a 401
     an AI engine       OpenAI's API, translating the one sentence it knows
     the PC's voices    Kokoro's API
     a phone            scrcpy's phone side: a byte, then pictures, taking what's pressed and typed on it
     Hearth Connect     its socket ($XDG_RUNTIME_DIR/hearth/connect.sock), with one phone
  DIR/ports.json says where; DIR/log has one line for each thing asked. A file DIR/NAME.off turns that one off.
"""
import http.server
import json
import os
import pathlib
import socket
import struct
import sys
import threading
import time

D = pathlib.Path(sys.argv[1]).resolve()
FIXED = '--fixed' in sys.argv
KEY = 'stand-in-key-only-for-checks'
SENT = 'Can you bring the truck around to silo four?'
SAID = '¿Puedes traer el camión al silo cuatro?'
LOCK = threading.Lock()


def log(*a):
    with LOCK, open(D / 'log', 'a') as f:
        f.write(' '.join(str(x) for x in a) + '\n')


def off(name):
    return (D / (name + '.off')).exists()


class H(http.server.BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'

    def log_message(self, *a):
        pass

    def body(self):
        return json.loads(self.rfile.read(int(self.headers.get('Content-Length') or 0)) or b'{}')

    def out(self, v, code=200, kind='application/json'):
        b = v if isinstance(v, bytes) else json.dumps(v).encode()
        self.send_response(code)
        self.send_header('Content-Type', kind)
        self.send_header('Content-Length', str(len(b)))
        self.end_headers()
        self.wfile.write(b)


class Ithil(H):
    keyless = False

    def allowed(self):
        if not self.headers.get('X-Client'):
            self.out({'error': 'who is asking?'}, 400)
            return False
        key = (D / 'key').read_text() if (D / 'key').exists() else KEY
        if not self.keyless and self.headers.get('Authorization') != 'Bearer ' + key:
            log('ithil', '401')
            self.out({'error': 'key'}, 401)
            return False
        return True

    def do_GET(self):
        if off('ithil' if not self.keyless else 'peer'):
            self.close_connection = True
            return
        if self.path == '/v1/hello':
            return self.out({'app': 'hearth-ai', 'name': 'Ithil', 'version': '1.18.1', 'keyless': self.keyless, 'hearth': True})
        if self.allowed() and self.path == '/v1/tasks/t1':
            self.out({'status': 'running', 'summary': 'I have read the notes and started on the first part.'})

    def do_POST(self):
        if not self.allowed():
            return
        b = self.body()
        log('ithil', 'peer' if self.keyless else 'here', self.path, self.headers.get('X-App'), json.dumps(b))
        if self.path == '/v1/talk':
            self.out({'reply': 'Quiet night. The trains are parked and nobody needs you.', 'mood': 'calm', 'error': None})
        elif self.path == '/v1/tasks':
            self.out({'error': 'busy'}, 409) if (D / 'busy').exists() else self.out({'taskId': 't1', 'branch': 'x', 'folder': '/x'}, 202)


class Peer(Ithil):
    keyless = True


class Engine(H):
    def do_GET(self):
        if off('engine'):
            self.close_connection = True
            return
        self.out({'data': [{'id': 'nomic-embed-text'}, {'id': 'qwen3:8b'}]})

    def do_POST(self):
        b = self.body()
        log('engine', b['model'], json.dumps(b['messages'][-1]['content']))
        t = b['messages'][-1]['content']
        ans = {SENT: SAID, SAID: SENT}.get(t, 'Hola') if 'translate from' in b['messages'][0]['content'] else ''
        self.out({'choices': [{'message': {'content': '<think>\nok\n</think>\n"' + ans + '"'}}]})


class Voices(H):
    def do_GET(self):
        if off('voices'):
            self.close_connection = True
            return
        self.out({'voices': ['af_heart', 'ef_dora']})

    def do_POST(self):
        b = self.body()
        log('voices', b['voice'], b['input'])
        pcm = b'\0\0' * 2400
        self.out(b'RIFF' + struct.pack('<I', 36 + len(pcm)) + b'WAVEfmt ' + struct.pack('<IHHIIHH', 16, 1, 1, 24000, 48000, 2, 16) + b'data' + struct.pack('<I', len(pcm)) + pcm, kind='audio/wav')


def jpeg(n):
    """The phone's screen: a clock over an evening sky (with Pillow), else just enough of a JPEG to be one."""
    try:
        import io
        from PIL import Image, ImageDraw
    except ImportError:
        return b'\xff\xd8\xff\xe0\x00\x04ab\xff\xc0\x00\x0b\x08\x04\x00\x01\xd8\x01\x01\x11\x00' + bytes([n % 200]) + b'\xff\xd9'
    im = Image.new('RGB', (472, 1024))
    d = ImageDraw.Draw(im)
    for y in range(1024):
        t = y / 1024
        d.line([(0, y), (472, y)], fill=(int(70 + 180 * t), int(38 + 120 * t), int(110 - 10 * t)))
    for r in range(3):
        for c in range(3):
            d.rounded_rectangle([44 + c * 140, 640 + r * 124, 44 + c * 140 + 100, 740 + r * 124], 26, fill=(60, 30, 26))
            d.ellipse([72 + c * 140, 668 + r * 124, 116 + c * 140, 712 + r * 124], fill=(255, 170 - r * 30, 90))
    d.rectangle([40, 60, 40 + 8 * (n % 40), 66], fill=(255, 255, 255))
    b = io.BytesIO()
    im.save(b, 'JPEG', quality=85)
    return b.getvalue()


def phone(srv):
    while True:
        v, _ = srv.accept()
        if (D / 'phone.off').exists():
            v.close()
            continue
        try:
            v.sendall(b'\0')
            srv.settimeout(5)
            c, _ = srv.accept()
        except OSError:
            continue
        finally:
            srv.settimeout(None)

        def pressed():
            while True:
                b = c.recv(4096)
                if not b:
                    return
                log('phone', b.hex())
        threading.Thread(target=pressed, daemon=True).start()
        try:
            for n in range(100000):
                v.sendall(jpeg(n))
                time.sleep(0.2)
        except OSError:
            log('phone', 'closed')


class Connect:
    """One Android phone, or (DIR/iphone there) an iPhone; Dad wrote."""

    def __init__(self):
        now = time.localtime()
        at = int(time.mktime(now[:3] + (18, 52, 0, 0, 0, -1)) * 1000)
        self.notes = [{'id': 'n1', 'appName': 'Messages', 'title': 'Dad', 'text': 'Trains are running great', 'time': at, 'replyId': 'r1', 'actions': [], 'dismissable': True},
                      {'id': 'n2', 'appName': 'Weather', 'title': 'Clear tonight', 'text': '38 degrees at 11', 'time': at - 3600000, 'replyId': None, 'actions': [], 'dismissable': True}]

    def state(self):
        apple = (D / 'iphone').exists()
        base = ['kdeconnect.battery', 'kdeconnect.share.request', 'kdeconnect.clipboard']
        return {'name': 'chris-hearth', 'folder': str(D / 'from-phone'), 'files': [], 'log': [{'event': 'file-saved', 'at': 1, 'data': {'name': 'IMG_2041.jpg', 'path': str(D / 'from-phone/IMG_2041.jpg')}}],
                'devices': [{'id': 'p1', 'name': "Chris's iPhone" if apple else "Chris's phone", 'kind': 'phone', 'paired': True, 'reachable': True, 'ip': '10.77.0.9',
                             'battery': {'charge': 71, 'charging': False}, 'notifications': [] if apple else self.notes,
                             'sends': base + ([] if apple else ['kdeconnect.notification', 'kdeconnect.sms.messages', 'kdeconnect.telephony']),
                             'takes': base + ([] if apple else ['kdeconnect.photo.request', 'kdeconnect.notification.reply', 'kdeconnect.mousepad.request'])}]}

    def talk(self, s):
        f = s.makefile('rw')
        for l in f:
            q = json.loads(l)
            if q['cmd'] != 'state':
                log('connect', q['cmd'], json.dumps(q['args']))
            if q['cmd'] == 'dismiss':
                self.notes = [n for n in self.notes if n['id'] != q['args']['notification']]
            try:
                f.write(json.dumps({'id': q['id'], 'ok': True, 'data': self.state() if q['cmd'] == 'state' else {}}) + '\n')
                if q['cmd'] != 'state':
                    f.write(json.dumps({'event': 'state', 'data': {}}) + '\n')
                f.flush()
            except OSError:
                return

    def serve(self, path):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.unlink(missing_ok=True)
        srv = socket.socket(socket.AF_UNIX)
        srv.bind(str(path))
        srv.listen(8)
        while True:
            s, _ = srv.accept()
            threading.Thread(target=self.talk, args=(s,), daemon=True).start()


BIN = {
    'adb': '''case " $* " in
  *" devices "*) echo "List of devices attached"; [ -e "$D/unpaired" ] || echo "10.77.0.9:5555 device product:husky model:Pixel_8 device:husky transport_id:1" ;;
  *" forward tcp:0 "*) cat "$D/phone.port" ;;
  *" shell rm -f "*) echo "adb rm $6" >> "$D/log" ;;
  *" shell "*) exec sleep 600 ;;
  *" pair "*) read -r c; [ "$c" = 482913 ] && { rm -f "$D/unpaired"; echo "Successfully paired to $2"; } || echo "Failed: Wrong password" ;;
  *" mdns services "*) echo "List of discovered mdns services"; echo "adb-1A2B-x	_adb-tls-connect._tcp	192.168.1.20:41555" ;;
  *" connect "*) echo "connected to $2" ;;
esac''',
    'scrcpy': '[ "$*" = --version ] && { echo "scrcpy 3.3.4 <https://github.com/Genymobile/scrcpy>"; exit 0; }\nexec sleep 600',
    'ffmpeg': 'exec cat',
    'pactl': 'echo "pactl $*" >> "$D/log"; [ "$1" = load-module ] && echo 7; exit 0',
    'hearth-connect': 'echo \'{"enabled": true}\'',
    'pw-record': 'for f; do :; done\nhead -c 64000 /dev/zero > "$f"\ntrap "exit 0" INT\nwhile :; do sleep 0.1; done',
    'pw-play': 'test -s "$1"',
    'whisper-cli': 'while [ $# -gt 0 ]; do [ "$1" = -of ] && o=$2; shift; done\necho \'{"transcription":[{"text":" Can you bring the truck"},{"text":" around to silo four?"}]}\' > "$o.json"',
    'brightnessctl': '''v=$(cat "$D/bright" 2>/dev/null || echo 80)
case "$*" in *" set "*) for a; do :; done; echo "${a%\\%}" > "$D/bright" ;; *) echo "panel,backlight,$v,$v%,100" ;; esac''',
}
LINK = '''#!/usr/bin/env python3
import json, os, shutil, sys
D = %r
cmd = sys.argv[2]; a = json.loads(sys.argv[3]) if len(sys.argv) > 3 else {}
open(D + '/log', 'a').write('link ' + cmd + ' ' + json.dumps(a) + chr(10))
if cmd == 'net.status':
    print(json.dumps({'running': True, 'host': 'here.hearth', 'address': '10.77.0.1', 'peers': [] if os.path.exists(D + '/alone') else [{'name': 'chris-hearth', 'host': 'chris-hearth.hearth', 'address': '10.77.0.2', 'connected': True}]}))
elif cmd == 'files.send':
    how = open(D + '/send').read() if os.path.exists(D + '/send') else ''
    n = os.path.getsize(a['path'])
    if how == 'refuse':
        print(json.dumps({'error': "chris-hearth hasn't room for it (1.0 GB free, 61.0 GB needed)"})); sys.exit(1)
    if how == 'changes':
        open(a['path'], 'ab').write(b'more')
    os.makedirs(D + '/there', exist_ok=True); shutil.copy(a['path'], D + '/there/')
    print(json.dumps({'state': 'sent', 'saved': os.path.basename(a['path']), 'bytes': n - 1 if how == 'short' else n}))
'''
PLAYER = '''#!/usr/bin/env python3
"""A music player's MPRIS side, playing the file it was given."""
import os, sys
import dbus, dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib
DBusGMainLoop(set_as_default=True)
P = 'org.mpris.MediaPlayer2'
T = os.path.splitext(os.path.basename(sys.argv[1]))[0]
class S(dbus.service.Object):
    def all(self, i):
        if i == P: return {'Identity': 'Hearth Music', 'CanQuit': False, 'CanRaise': False, 'HasTrackList': False, 'SupportedUriSchemes': dbus.Array([], 's'), 'SupportedMimeTypes': dbus.Array([], 's')}
        return {'PlaybackStatus': 'Playing', 'Rate': 1.0, 'MinimumRate': 1.0, 'MaximumRate': 1.0, 'Volume': 1.0, 'Position': dbus.Int64(0), 'CanGoNext': False, 'CanGoPrevious': False, 'CanPlay': True, 'CanPause': True, 'CanSeek': False, 'CanControl': True,
                'Metadata': dbus.Dictionary({'mpris:trackid': dbus.ObjectPath('/t/1'), 'xesam:title': T, 'xesam:artist': dbus.Array(['Hearth'], 's'), 'mpris:length': dbus.Int64(180000000)}, 'sv')}
    @dbus.service.method('org.freedesktop.DBus.Properties', 'ss', 'v')
    def Get(self, i, k): return self.all(i)[k]
    @dbus.service.method('org.freedesktop.DBus.Properties', 's', 'a{sv}')
    def GetAll(self, i): return self.all(i)
    @dbus.service.method(P + '.Player')
    def Play(self): pass
    @dbus.service.method(P + '.Player')
    def Pause(self): pass
b = dbus.SessionBus(); n = dbus.service.BusName(P + '.hearthplayer', b); S(b, '/org/mpris/MediaPlayer2')
GLib.MainLoop().run()
'''


def write(name, text):
    p = D / 'bin' / name
    p.write_text(text)
    p.chmod(0o755)


def main():
    (D / 'bin').mkdir(parents=True, exist_ok=True)
    (D / 'share/scrcpy').mkdir(parents=True, exist_ok=True)
    (D / 'share/scrcpy/scrcpy-server').write_bytes(b'stand-in')
    for n, t in BIN.items():
        write(n, '#!/bin/bash\nD=%s\n%s\n' % (D, t))
    write('hearth-link', LINK % str(D))
    write('hearth-player', PLAYER)
    ports = {}
    for name, cls, port in (('ithil', Ithil, 47861), ('peer', Peer, 0), ('engine', Engine, 11434), ('voices', Voices, 8880)):
        s = http.server.ThreadingHTTPServer(('127.0.0.1', port if FIXED else 0), cls)
        s.daemon_threads = True
        ports[name] = s.server_address[1]
        threading.Thread(target=s.serve_forever, daemon=True).start()
    p = socket.create_server(('127.0.0.1', 0))
    ports['phone'] = p.getsockname()[1]
    (D / 'phone.port').write_text(str(ports['phone']))
    threading.Thread(target=phone, args=(p,), daemon=True).start()
    run = pathlib.Path(os.environ.get('XDG_RUNTIME_DIR') or D)
    threading.Thread(target=Connect().serve, args=(run / 'hearth/connect.sock',), daemon=True).start()
    home = pathlib.Path(os.environ['HOME']) / 'HearthAI'
    home.mkdir(parents=True, exist_ok=True)
    (home / 'connect.json').write_text(json.dumps({'port': ports['ithil'], 'token': KEY}))
    (D / 'ports.json.new').write_text(json.dumps(ports))
    os.replace(D / 'ports.json.new', D / 'ports.json')
    while True:
        time.sleep(3600)


main()

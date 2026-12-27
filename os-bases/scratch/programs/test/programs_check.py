#!/usr/bin/env python3
"""checks.d/58-programs.sh: the programs controls in Mantel, Settings and Files start, asked the way Hearth's helpers ask them, inside the
started system as root (and as a person where a person's helper does it). Each group goes on when one before it was wrong."""
import ctypes
import glob
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import threading
import time

SHELL = '/usr/share/nimbus/desktop/shell/'
ADMIN = '/usr/libexec/nimbus/'
T = '/tmp/58-programs'
bad = []


def check(what, good, more=''):
    print(('ok: ' if good else 'WRONG: ') + what + ('' if good or more == '' else ' · ' + re.sub(r'\s+', ' ', str(more))[-1100:]), flush=True)
    if not good:
        bad.append(what)
    return bool(good)


def run(cmd, input=None, timeout=60, env=None, cwd=None):
    try:
        p = subprocess.run(cmd, input=input, capture_output=True, text=True, timeout=timeout, env=dict(os.environ, **(env or {})), cwd=cwd, errors='replace')
        return p.returncode, p.stdout + p.stderr
    except (OSError, subprocess.TimeoutExpired) as e:
        return 127, str(e)


def last(out):
    try:
        return json.loads(out.strip().splitlines()[-1])
    except (ValueError, IndexError):
        return {}


def helper(name, *args, **k):
    code, out = run(['python3', SHELL + name, *args], **k)
    return last(out) or {'_said': out, '_code': code}


def put(name, text):
    with open(os.path.join(T, name), 'w') as f:
        f.write(text)
    return os.path.join(T, name)


def pid_of(name):
    for p in glob.glob('/proc/[0-9]*/comm'):
        try:
            if open(p).read().strip() == name:
                return int(p.split('/')[2])
        except OSError:
            pass
    return 0


def until(what, seconds):
    end = time.time() + seconds
    while time.time() < end:
        r = what()
        if r:
            return r
        time.sleep(0.5)
    return what()


def listed():
    """Everything the list says is in the system is, and starts (a library that isn't there says so)."""
    parts = {'have', 'services', 'session', 'games', 'apps', 'devices', 'programs', 'install'}
    gone, broken = [], []
    for line in open('/usr/share/hearth/qt/programs.list'):
        w = line.split()
        if not w or line.startswith('#') or w[1] not in parts:
            continue
        p = shutil.which(w[0])
        if not p:
            gone.append('%s (%s)' % (w[0], w[1]))
        elif open(p, 'rb').read(4) == b'\x7fELF':
            code, out = run(['ldd', p], timeout=20)
            if 'not found' in out:
                broken.append(w[0] + ': ' + out[-200:])
    check('every program the list says is here is', not gone, ', '.join(gone))
    stuck = [f for f in glob.glob(ADMIN + '*') + glob.glob('/usr/libexec/hearth/*') if os.path.isfile(f) and open(f, 'rb').read(2) == b'#!' and not os.access(f, os.X_OK)]
    stuck += [f for f in glob.glob(ADMIN + '*') if os.path.isfile(f) and open(f, 'rb').read(2) == b'#!' and os.stat(f).st_mode & 0o111 != 0o111]
    check("every helper of root's can be started (pkexec refuses one that can't)", not stuck, sorted(set(stuck)))
    check('and none misses a library', not broken, '; '.join(broken))


def words():
    r = helper('hearth-search-sources', 'spell', 'recieve')
    check('spelling: "recieve" is wrong, "receive" is offered', r.get('correct') is False and 'receive' in r.get('suggestions', []), r)
    r = helper('hearth-search-sources', 'spell', 'hearth')
    check('spelling: "hearth" is right', r.get('correct') is True, r)
    svg = put('page.svg', '<svg xmlns="http://www.w3.org/2000/svg" width="900" height="200"><rect width="900" height="200" fill="#fff"/><text x="30" y="110" font-family="Inter" font-size="54">Warm fires and quiet nights</text></svg>')
    run(['rsvg-convert', svg, '-o', T + '/page.png'])
    r = helper('hearth-capture-helper', 'ocr', T + '/page.png', timeout=90)
    check('the words in a screenshot are read', 'warm fires and quiet nights' in r.get('text', '').lower(), r)
    run(['qrencode', '-s', '5', '-o', T + '/qr.png', 'https://hearthos.fun/?a=1&b=2'])
    r = helper('hearth-capture-helper', 'qr', T + '/qr.png')
    check('a QR code in a screenshot is read', r.get('codes') == ['https://hearthos.fun/?a=1&b=2'], r)
    r = helper('hearth-capture-helper', 'qr', T + '/page.png')
    check('and none is said when there is none', r.get('ok') is True and r.get('codes') == [], r)
    # A small PDF with words in it.
    text = 'BT /F1 24 Tf 72 700 Td (The hearthside almanac) Tj ET'
    objs = ['<< /Type /Catalog /Pages 2 0 R >>', '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
            '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>',
            '<< /Length %d >>\nstream\n%s\nendstream' % (len(text), text), '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>']
    body, at = '%PDF-1.4\n', []
    for i, o in enumerate(objs):
        at.append(len(body))
        body += '%d 0 obj\n%s\nendobj\n' % (i + 1, o)
    start = len(body)
    body += 'xref\n0 6\n0000000000 65535 f \n' + ''.join('%010d 00000 n \n' % a for a in at) + 'trailer << /Size 6 /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n' % start
    pdf = put('almanac.pdf', body)
    code, out = run(['pdftotext', '-l', '20', '-enc', 'UTF-8', pdf, '-'])
    check('a PDF is found by its words', 'hearthside almanac' in out, out)
    r = helper('hearth-files', 'thumbs', pdf, env={'XDG_CACHE_HOME': T + '/cache'})
    check("a PDF's first page is its picture in Files", r.get('made') == [pdf], r)
    run(['ffmpeg', '-v', 'error', '-y', '-f', 'lavfi', '-i', 'testsrc=duration=5:size=320x180:rate=10', '-c:v', 'mpeg4', T + '/clip.mp4'])
    r = helper('hearth-files', 'thumbs', T + '/clip.mp4', env={'XDG_CACHE_HOME': T + '/cache'})
    check("a video's picture in Files", r.get('made') == [T + '/clip.mp4'], r)


def files():
    os.makedirs(T + '/pack', exist_ok=True)
    put('pack/a.txt', 'one\n' * 500)
    code, out = run(['python3', SHELL + 'hearth-files', 'compress', '7z', T + '/pack.7z', T + '/pack'])
    head = open(T + '/pack.7z', 'rb').read(6) if os.path.exists(T + '/pack.7z') else b''
    check('a .7z is made', head == b"7z\xbc\xaf'\x1c", out)
    os.makedirs(T + '/out', exist_ok=True)
    code, out = run(['bsdtar', '-xf', T + '/pack.7z', '-C', T + '/out'])
    check('and opened', os.path.exists(T + '/out/pack/a.txt') and open(T + '/out/pack/a.txt').read() == 'one\n' * 500, out)
    g = T + '/repo'
    env = {'HOME': T, 'GIT_AUTHOR_NAME': 'Test', 'GIT_AUTHOR_EMAIL': 't@example.com', 'GIT_COMMITTER_NAME': 'Test', 'GIT_COMMITTER_EMAIL': 't@example.com'}
    run(['git', 'init', '-q', g], env=env)
    for n in ('same', 'changed'):
        put('repo/' + n, n)
    run(['git', '-C', g, 'add', '.'], env=env)
    code, out = run(['git', '-C', g, 'commit', '-qm', 'first'], env=env)
    put('repo/changed', 'other')
    put('repo/new', 'x')
    r = helper('hearth-files', 'git-status', g, env=env)
    check("Files' Git marks", r.get('status') == {'same': 'clean', 'changed': 'modified', 'new': 'untracked'}, str(r) + out)


def person(script, timeout=90, session=False):
    """A script as the person "hearth", with a runtime folder of their own."""
    path = put('as-person.sh', 'export HOME=%s/home XDG_RUNTIME_DIR=%s/run USER=hearth LOGNAME=hearth GIO_USE_VOLUME_MONITOR=unix\ncd "$HOME"\n%s\n' % (T, T, script))
    os.chmod(path, 0o755)
    for d in ('home', 'run'):
        os.makedirs(T + '/' + d, exist_ok=True)
        os.chown(T + '/' + d, 1000, 1000)
        os.chmod(T + '/' + d, 0o700)
    mine = ['env', 'HOME=%s/home' % T, 'XDG_RUNTIME_DIR=%s/run' % T, 'USER=hearth', 'LOGNAME=hearth']   # (for the message bus and what it starts, too)
    go = ['runuser', '-u', 'hearth', '--'] + mine + ['timeout', '-k', '3', str(timeout)] + (['dbus-run-session', '--'] if session else []) + ['bash', path]
    return run(go, timeout=timeout + 20)


def vaults():
    code, out = person('''h=%shearth-vaults
echo '{"name":"Papers","password":"a long one","backend":"gocryptfs"}' | python3 $h create
echo secret > "$HOME/Vaults/Papers/note.txt"; id=$(ls "$HOME/.local/share/hearth-vaults")
python3 $h lock $id; ls "$HOME/Vaults/Papers" 2>/dev/null; echo "--locked"
grep -rl secret "$HOME/.local/share/hearth-vaults" && echo "--readable"
echo '{"password":"wrong"}' | python3 $h unlock $id; echo "--wrong"
echo '{"password":"a long one"}' | python3 $h unlock $id >/dev/null; echo "--open"; cat "$HOME/Vaults/Papers/note.txt"; python3 $h lock $id >/dev/null; python3 $h list''' % SHELL)
    a, _, rest = out.partition('--locked')
    check('a vault is made and locks: nothing of it can be read', 'note.txt' not in a.split('}')[-1] and rest and '--readable' not in out, out)
    check('the wrong password is refused', 'error' in out.partition('--locked')[2].partition('--wrong')[0].lower(), out)
    check('the right one opens it, with its files', 'secret' in out.partition('--open')[2], out)
    check('it says it is locked again', '"open": false' in out.rpartition('{"vaults"')[2], out[-300:])


def ns(*cmd):
    return ['ip', 'netns', 'exec', 'far'] + list(cmd)


def sharing():
    """Both ways: another PC (a network of its own, "far", 10.79.0.2) reads and writes this one's shared folder; this one opens it too."""
    run(['modprobe', 'veth'])
    run(['ip', 'netns', 'add', 'far'])
    code, out = run(['ip', 'link', 'add', 'far0', 'type', 'veth', 'peer', 'name', 'far1', 'netns', 'far'])
    run(['nmcli', 'device', 'set', 'far0', 'managed', 'no'])
    time.sleep(1)
    for c in (['ip', 'addr', 'add', '10.79.0.1/24', 'dev', 'far0'], ['ip', 'link', 'set', 'far0', 'up'], ns('ip', 'link', 'set', 'lo', 'up'),
              ns('ip', 'addr', 'add', '10.79.0.2/24', 'dev', 'far1'), ns('ip', 'link', 'set', 'far1', 'up'), ns('ip', 'route', 'add', 'default', 'via', '10.79.0.1')):
        run(c)
    check('Samba is off until a folder is shared', not pid_of('smbd'))
    home = '/home/hearth'
    os.makedirs(home + '/Shared', exist_ok=True)
    with open(home + '/Shared/hello.txt', 'w') as f:
        f.write('from the living room')
    for d in (home, home + '/Shared', home + '/Shared/hello.txt'):
        os.chown(d, 1000, 1000)
    me = {'PKEXEC_UID': '1000'}
    share = {'shares': [{'id': 'a1b2c3d4e5f6', 'name': 'Shared', 'path': home + '/Shared', 'write': True, 'on': True}]}
    code, out = run(['python3', ADMIN + 'hearth-home-server-helper', 'apply'], input=json.dumps(share), env=me, timeout=120)
    r = last(out)
    check('a folder is shared', r.get('ok') is True and r.get('samba') == 'on', out)
    code, out = run(['python3', ADMIN + 'hearth-home-server-helper', 'smb-password'], input='sharing words\n', env=me)
    check('with a password for it', last(out).get('ok') is True, out)
    code, out = run(['testparm', '-s', '/etc/samba/smb.conf'])
    check('Samba takes its settings, older letters too', code == 0 and 'unavailable' not in out, out)
    check('Samba runs', until(lambda: pid_of('smbd'), 20), run(['systemctl', 'status', 'smbd'])[1] + run(['tail', '-5', '/run/log/smbd.log'])[1])
    put('up.txt', 'from the other PC')
    far = lambda words, pw='sharing words': run(ns('smbclient', '//10.79.0.1/Shared', '-U', 'hearth%' + pw, '-m', 'SMB3', '-c', words), timeout=40)
    ok = until(lambda: far('ls')[0] == 0, 20)
    code, out = far('get hello.txt %s/got.txt; put %s/up.txt up.txt; ls' % (T, T))
    check('another PC opens it, through the firewall, reads and writes', ok and code == 0 and open(T + '/got.txt').read() == 'from the living room' and os.path.exists(home + '/Shared/up.txt'),
          out + run(['ufw', 'status'])[1] + r.get('lanFirewall', ''))
    check('what it wrote is yours', os.path.exists(home + '/Shared/up.txt') and os.stat(home + '/Shared/up.txt').st_uid == 1000)
    code, out = far('ls', 'wrong')
    check('the wrong password is refused', code != 0 and 'LOGON_FAILURE' in out, out)
    code, out = run(ns('smbclient', '-L', '//10.79.0.1', '-N', '-m', 'SMB3'), timeout=40)
    check('nobody without a password sees anything', 'Shared' not in out, out)
    code, out = run(ns('smbclient', '-L', '//10.79.0.1', '-U', 'hearth%sharing words', '-m', 'SMB3'), timeout=40)
    check('you see the list of what is shared', 'Shared' in out, out)
    host = open('/proc/sys/kernel/hostname').read().strip()
    code, out = run(ns('avahi-browse', '-rtp', '_smb._tcp'), timeout=20)
    check('other PCs find this one by its name', host + '.local' in out and '10.79.0.1' in out, out + run(['cat', '/run/log/hearth-share-name.log'])[1])
    code, out = run(['smbstatus', '-b'], timeout=20)
    check('who is connected can be asked', code == 0, out)
    # This PC opens a shared folder in Files (GVfs), as a person.
    code, out = person('''printf 'hearth\\nWORKGROUP\\nsharing words\\n' | gio mount smb://10.79.0.1/Shared; for i in 1 2 3 4 5 6 7 8; do ls "$XDG_RUNTIME_DIR"/gvfs/*/hello.txt 2>/dev/null && break; sleep 1; done
cat "$XDG_RUNTIME_DIR"/gvfs/*/hello.txt; echo; gio list smb://10.79.0.1/ ; d=$(echo "$XDG_RUNTIME_DIR"/gvfs/*); echo hi > "$d/mine.txt"; gio mount -u smb://10.79.0.1/Shared; pkill -u hearth gvfsd; true''', session=True)
    check("another PC's shared folder opens in Files", 'from the living room' in out and os.path.exists(home + '/Shared/mine.txt'), out)
    # A Windows PC says it's there in its own way (WS-Discovery), and answers for shared folders.
    pc = subprocess.Popen(ns('python3', '/usr/libexec/hearth/wsdd.py', '--hostname', 'WINPC', '-i', 'far1', '-4', '-s'), stdout=subprocess.DEVNULL, stderr=open(T + '/winpc.log', 'w'))
    door = subprocess.Popen(ns('python3', '-c', 'import socket;s=socket.create_server(("0.0.0.0",445));\nwhile True: s.accept()[0].close()'))
    time.sleep(3)
    code, out = person('''cd %s; for i in 1 2 3; do python3 -c 'import json,hearth_netshares as n; print(json.dumps(n.windows_servers()))' | tee /tmp/58-programs/run/w; grep -q WINPC /tmp/58-programs/run/w && break; sleep 2; done; sleep 5; pgrep -af 'wsdd.py --source-port' && echo STILL-LOOKING; python3 -c "import hearth_netshares as n; print(n.wsdd_look())"; pkill -u hearth gvfsd; true''' % SHELL, session=True)
    check('a Windows PC is found by itself', '"name": "WINPC"' in out, out[-1500:] + open(T + '/winpc.log').read()[-300:])
    if '"name": "WINPC"' not in out:
        print('[hearth-init]   58-programs: WRONG: looking by hand: ' + run(['timeout', '8', 'python3', '/usr/libexec/hearth/wsdd.py', '--source-port', '3703', '--no-host', '--discovery', '-vv'])[1][-1500:].replace('\n', ' | '))
    pc.kill()
    door.kill()
    check('and nothing looks for them afterwards', 'STILL-LOOKING' not in out and until(lambda: not run(['pgrep', '-f', 'wsdd.py'])[1].strip(), 15), run(['pgrep', '-af', 'wsdd.py'])[1])
    code, out = run(['python3', ADMIN + 'hearth-home-server-helper', 'apply'], input='{"shares": []}', env=me, timeout=120)
    check('sharing goes off again, and Samba with it', last(out).get('samba') == 'off' and until(lambda: not pid_of('smbd'), 20), out)
    check('and nothing answers to its name any more', until(lambda: not run(['pgrep', '-f', 'share-name'])[1].strip(), 45))


CAPS = '''<?xml version="1.0"?><scan:ScannerCapabilities xmlns:scan="http://schemas.hp.com/imaging/escl/2011/05/03" xmlns:pwg="http://www.pwg.org/schemas/2010/12/sm"><pwg:Version>2.63</pwg:Version><pwg:MakeAndModel>Pretend Scan 3</pwg:MakeAndModel><scan:Platen><scan:PlatenInputCaps><scan:MaxWidth>2550</scan:MaxWidth><scan:MaxHeight>3300</scan:MaxHeight><scan:ColorMode>RGB24</scan:ColorMode><scan:ColorMode>Grayscale8</scan:ColorMode><scan:XResolution>75</scan:XResolution><scan:XResolution>300</scan:XResolution></scan:PlatenInputCaps></scan:Platen></scan:ScannerCapabilities>'''
SCANNER = '''import http.server, sys
class H(http.server.BaseHTTPRequestHandler):
    left = 0
    def say(self, code, body=b"", **h):
        self.send_response(code)
        for k, v in h.items(): self.send_header(k, v)
        self.send_header("Content-Length", str(len(body))); self.end_headers(); self.wfile.write(body)
    def do_GET(self):
        if self.path.endswith("ScannerCapabilities"): return self.say(200, CAPS)
        if self.path.endswith("NextDocument") and H.left: H.left -= 1; return self.say(200, open(sys.argv[1], "rb").read())
        self.say(404)
    def do_POST(self):
        asked = self.rfile.read(int(self.headers["Content-Length"]))
        H.left = 1; print(asked.decode(), flush=True)
        self.say(201, Location="http://street-scanner.local:8080/eSCL/ScanJobs/1")
    def do_DELETE(self): self.say(200)
CAPS = open(sys.argv[2], "rb").read()
http.server.HTTPServer(("0.0.0.0", 8080), H).serve_forever()
'''


def scanners():
    run(['ffmpeg', '-v', 'error', '-y', '-i', T + '/page.png', T + '/page.jpg'])
    put('caps.xml', CAPS)
    s = subprocess.Popen(ns('python3', put('scanner.py', SCANNER), T + '/page.jpg', T + '/caps.xml'), stdout=open(T + '/scanner.log', 'w'), stderr=subprocess.STDOUT)
    a = subprocess.Popen(ns('hearth-sys', 'pretend-printer', 'Den Scanner', '8080', '_uscan._tcp'))
    time.sleep(2)
    r = helper('hearth-printq', 'scanners')
    dev = (r.get('scanners') or [{}])[0]
    check('a scanner on the network is found without a driver', dev.get('device') == 'escl:http://10.79.0.2:8080/eSCL' and 'Pretend Scan 3' in dev.get('name', ''), r)
    d = dev.get('device') or 'escl:http://10.79.0.2:8080/eSCL'
    r = helper('hearth-scan', 'options', d)
    check('what it can do', r.get('modes') == ['Color', 'Gray'] and r.get('resolutions') == [75, 300] and r.get('sources') == ['Flatbed'], r)
    env = {'XDG_RUNTIME_DIR': T + '/scanrun', 'HOME': T}
    os.makedirs(T + '/scanrun', exist_ok=True)
    r = helper('hearth-scan', 'page', d, '300', 'Gray', 'Flatbed', env=env)
    check('a page is scanned, as asked', len(r.get('pages') or []) == 1 and 'Grayscale8' in open(T + '/scanner.log').read(), str(r) + open(T + '/scanner.log').read()[-300:])
    r = helper('hearth-scan', 'save', 'Letter', env=env)
    check('and saved as a PDF', os.path.exists(r.get('file', '')) and open(r['file'], 'rb').read(5) == b'%PDF-', r)
    s.kill()
    a.kill()
    code, out = run(['scanimage', '-d', d, '-A'], timeout=40)
    # One that needs a driver: SANE's own pretend scanner, the way a real one goes (hearth-handy's scanimage hands it on).
    os.makedirs(T + '/sane', exist_ok=True)
    put('sane/dll.conf', 'test\n')
    put('sane/test.conf', 'number_of_devices 1\n')
    env = {'XDG_RUNTIME_DIR': T + '/sanerun', 'HOME': T, 'SANE_CONFIG_DIR': T + '/sane'}
    os.makedirs(T + '/sanerun', exist_ok=True)
    r = helper('hearth-printq', 'scanners', env=env, timeout=90)
    dev = next((x['device'] for x in r.get('scanners', []) if x['device'].startswith('test')), '')
    check('a scanner that needs a driver is found', dev == 'test:0', r)
    r = helper('hearth-scan', 'options', 'test:0', env=env)
    check('what that one can do', 'Gray' in r.get('modes', []) and len(r.get('resolutions', [])) > 1 and 'Flatbed' in r.get('sources', []), r)
    r = helper('hearth-scan', 'page', 'test:0', '75', 'Gray', 'Flatbed', env=env, timeout=90)
    check('and it scans', len(r.get('pages') or []) == 1 and os.path.getsize(r['pages'][0]['path']) > 1000, r)
    rules = open('/usr/lib/udev/rules.d/60-hearth-scanners.rules').read()
    check('whoever is at the PC may use one', rules.count('TAG+="uaccess"') > 20 and 'ATTR{idVendor}=="04b8"' in rules)
    c2, o2 = run(['/usr/libexec/hearth/sane/scanimage', '-L'], timeout=90)
    check('and the pretend one is never offered', c2 in (0, 1) and "`test" not in o2, o2)
    check('one that is off says so in words', code != 0 and 'curl' not in out and out.strip(), out)


class Pam(ctypes.Structure):
    _fields_ = [('conv', ctypes.c_void_p), ('data', ctypes.c_void_p)]


class Msg(ctypes.Structure):
    _fields_ = [('style', ctypes.c_int), ('msg', ctypes.c_char_p)]


class Resp(ctypes.Structure):
    _fields_ = [('resp', ctypes.c_void_p), ('code', ctypes.c_int)]


def pam(service, user, password):
    """Whether PAM lets USER in for SERVICE with a password, and the seconds it took."""
    lib, libc = ctypes.CDLL('libpam.so.0'), ctypes.CDLL('libc.so.6')
    libc.calloc.restype = libc.strdup.restype = ctypes.c_void_p
    F = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_int, ctypes.POINTER(ctypes.POINTER(Msg)), ctypes.POINTER(ctypes.c_void_p), ctypes.c_void_p)

    def answer(n, msgs, out, _):
        r = libc.calloc(n, ctypes.sizeof(Resp))
        for i in range(n):
            if msgs[i].contents.style in (1, 2):
                Resp.from_address(r + i * ctypes.sizeof(Resp)).resp = libc.strdup(password.encode())
        out[0] = r
        return 0
    f = F(answer)
    h = ctypes.c_void_p()
    begun = time.time()
    if lib.pam_start(service.encode(), user.encode(), ctypes.byref(Pam(ctypes.cast(f, ctypes.c_void_p), None)), ctypes.byref(h)):
        return None, 0
    r = lib.pam_authenticate(h, 0)
    lib.pam_end(h, r)
    return r == 0, time.time() - begun


def fingers():
    """libfprint's own pretend reader (only there when FP_VIRTUAL_DEVICE says so), through fprintd and Hearth's helper."""
    r = helper('hearth-fingerprint', 'status', env={'USER': 'hearth'})
    check('fingerprints: asked, it says there is no reader here', r.get('fprintd') is True and r.get('reader') is False and r.get('pam') == {'lock': True, 'polkit': True}, r)
    until(lambda: not pid_of('fprintd'), 45)
    sock = T + '/finger'
    env = dict(os.environ, FP_VIRTUAL_DEVICE=sock)
    log = open(T + '/fprintd.log', 'w')
    d = subprocess.Popen(['/usr/libexec/fprintd', '-t'], env=env, stdout=log, stderr=log)
    time.sleep(2)
    check('fprintd with a pretend reader', d.poll() is None, open(T + '/fprintd.log').read())

    def touch(finger, times=1, wait=0.0):
        time.sleep(wait)
        for _ in range(times):
            try:
                with socket.socket(socket.AF_UNIX) as s:
                    s.connect(sock)
                    s.sendall(('SCAN ' + finger).encode())
            except OSError:
                pass
            time.sleep(0.4)
    t = threading.Thread(target=touch, args=('right', 14, 1.5), daemon=True)
    t.start()
    code, out = run(['python3', SHELL + 'hearth-fingerprint', 'enroll', 'right-index-finger'], env={'USER': 'hearth'}, timeout=60)
    check('a finger is saved', last(out).get('fingers') == ['right-index-finger'], out + open(T + '/fprintd.log').read()[-300:])
    t.join(20)
    # A person with a password of their own, and the finger on for administrator prompts.
    run(['useradd', '-m', 'fingertest'])
    run(['chpasswd'], input='fingertest:knock knock\n')
    r = run(['python3', ADMIN + 'hearth-fingerprint-pam', 'places-set', 'fingertest'], input='{"lock": true, "polkit": true}')
    check('it is turned on for a person', last(r[1]) == {'lock': True, 'polkit': True}, r)
    r = run(['python3', ADMIN + 'hearth-fingerprint-pam', 'check'])
    check('and the password lines are still there', last(r[1]).get('ok') is True, r)
    # RED FLAG: the password always works: with the reader there and no finger of theirs, with it gone, and without fprintd at all.
    good, took = pam('polkit-1', 'fingertest', 'knock knock')
    check('the password works with fingerprints on (%d s)' % took, good and took < 15)
    good, took = pam('polkit-1', 'fingertest', 'wrong')
    check('a wrong password does not', good is False)
    t = threading.Thread(target=touch, args=('fresh', 14, 1.5), daemon=True)
    t.start()
    code, out = run(['fprintd-enroll', '-f', 'left-thumb', 'fingertest'], timeout=60)
    t.join(20)
    threading.Thread(target=touch, args=('fresh', 1, 2.0), daemon=True).start()
    good, took = pam('hearth-fingerprint', 'fingertest', '')
    check('their finger opens the lock screen', good, out[-300:] + open(T + '/fprintd.log').read()[-400:])
    threading.Thread(target=touch, args=('somebody-else', 6, 1.5), daemon=True).start()
    good, took = pam('hearth-fingerprint', 'fingertest', '')
    check("somebody else's finger does not", good is False)
    good, took = pam('hearth-fingerprint', 'hearth', '')
    check('and for who has it off nothing is asked', good is False and took < 12, took)
    r = helper('hearth-fingerprint', 'delete', 'all', env={'USER': 'hearth'})
    check('fingers can be forgotten', r.get('fingers') == [], r)
    d.terminate()
    d.wait()
    good, took = pam('polkit-1', 'fingertest', 'knock knock')
    check('the password works without the reader (%d s)' % took, good and took < 15)
    for s in ('login', 'sudo', 'greetd'):
        good, took = pam(s, 'fingertest', 'knock knock')
        check('%s asks only for the password' % s, good and took < 4, took)
    run(['userdel', '-r', 'fingertest'])


def hardware():
    r = helper('hearth-info', 'usb')
    code, out = run(['lsusb'])
    check('Device info: USB devices by name', code == 0 and isinstance(r.get('items'), list), str(r) + out)
    r = helper('hearth-usbdev', 'list')
    check('USB devices can be blocked, and it says whose doing that is', r.get('usbguard') == {'present': True, 'running': True, 'own': True}, r)
    r = helper('hearth-thunderbolt', 'status')
    check('Thunderbolt: none in this PC, said', r.get('available') is False and 'no Thunderbolt' in r.get('why', ''), r)
    r = helper('hearth-screens', 'ddc')
    check("no screen on a cable here, said", r.get('screens') == [] and (r.get('why') or r.get('_said')), r)
    code, out = run(['cec-ctl', '--playback', '--to', '0', '--standby'])
    check('no HDMI-CEC here, said', code == 1 and 'HDMI-CEC' in out, out)
    code, out = run(['vainfo', '--display', 'drm'], timeout=20)
    check('vainfo starts', 'error while loading' not in out and ('vainfo' in out or 'libva' in out), out)
    code, out = run(['python3', ADMIN + 'hearth-hwset', 'memory-info'])
    check('the memory slots are read', isinstance(last(out).get('slots'), int) and last(out)['slots'] >= 1 and last(out)['used'] >= 1, out + run(['dmidecode', '-t', 'memory'])[1][:300])
    card = next((n for n in sorted(os.listdir('/sys/class/net')) if os.path.exists('/sys/class/net/%s/device' % n)), '')
    code, out = run(['ethtool', card])
    check('a network card says how it can be woken', 'Supports Wake-on:' in out or 'not supported' in out.lower(), card + ' ' + out)
    p = subprocess.Popen(['sleep', '60'])
    code, out = run(['gcore', '-o', T + '/sleep.dmp', str(p.pid)])
    f = T + '/sleep.dmp.%d' % p.pid
    check("the Task Manager's dump file is made, and the program goes on", os.path.exists(f) and open(f, 'rb').read(4) == b'\x7fELF' and p.poll() is None, out)
    p.kill()
    r = helper('hearth-kbd-lights', 'status')
    check('keyboard lights: what can color them here', r.get('way') in ('none', 'kernel') and 'leds' in r, r)
    run(['modprobe', 'thunderbolt'])
    rules = open('/usr/lib/udev/rules.d/60-hearth-programs.rules').read()
    check('the rules that let a person set their screen are in', 'i2c-dev' in rules and 'uaccess' in rules)


def voice():
    code, out = run(['sh', '-c', 'echo Hello from the hearth | espeak-ng -v en-us --stdin --stdout > %s/say.wav' % T])
    n = os.path.getsize(T + '/say.wav') if os.path.exists(T + '/say.wav') else 0
    d = open(T + '/say.wav', 'rb').read()[44:] if n else b''
    loud = max((abs(int.from_bytes(d[i:i + 2], 'little', signed=True)) for i in range(0, len(d) - 1, 50)), default=0)
    check("the screen reader's voice says something (%d KB, loudest %d)" % (n // 1024, loud), n > 20000 and loud > 3000, out)
    for v in ('es', 'fr', 'de', 'ja', 'ru', 'cmn'):
        code, out = run(['sh', '-c', 'echo test | espeak-ng -v %s --stdin --stdout | wc -c' % v])
        check('and speaks ' + v, (out.split() or ['0'])[0].isdigit() and int(out.split()[0]) > 3000, out)


def sleeping():
    """Hibernating is never offered, not even with a swap file big enough: it would lose what's open."""
    swap = '/data/swap-test'
    code, out = run(['sh', '-c', 'mkdir -p /data; dd if=/dev/zero of=%s bs=1M count=64 2>/dev/null; chmod 600 %s; mkswap %s >/dev/null; swapon %s 2>&1' % ((swap,) * 4)])
    for m in ('CanHibernate', 'CanHybridSleep', 'CanSuspendThenHibernate'):
        code, out = run(['busctl', 'call', 'org.freedesktop.login1', '/org/freedesktop/login1', 'org.freedesktop.login1.Manager', m])
        check('logind says no: ' + m, code == 0 and '"yes"' not in out and '"challenge"' not in out, out)
    r = helper('hearth-powerset', 'status').get('hibernate') or {}
    check('Settings says why, in words', r.get('can') is False and "can't hibernate yet" in r.get('why', ''), r)
    r = helper('hearth-session-actions', 'can')
    check("and it isn't in the power menu", r.get('hibernate') is False, r)
    run(['swapoff', swap])
    if os.path.exists(swap):
        os.remove(swap)


def more():
    """What 59-more-programs has: OpenVPN to a server in the other PC's network, a Windows stick's big file, ssh and rsync, video encoders."""
    d = T + '/vpn'
    os.makedirs(d)
    ca = ['openssl', 'req', '-x509', '-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:prime256v1', '-nodes', '-days', '2', '-subj', '/CN=Test CA', '-keyout', d + '/ca.key', '-out', d + '/ca.crt', '-addext', 'basicConstraints=critical,CA:TRUE']
    said = run(ca)[1]
    for who, use in (('server', 'serverAuth'), ('chris', 'clientAuth')):
        put('vpn/%s.ext' % who, 'extendedKeyUsage=%s\nkeyUsage=digitalSignature\n' % use)
        said += run(['openssl', 'req', '-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:prime256v1', '-nodes', '-subj', '/CN=' + who, '-keyout', '%s/%s.key' % (d, who), '-out', '%s/%s.csr' % (d, who)])[1]
        said += run(['openssl', 'x509', '-req', '-days', '2', '-in', '%s/%s.csr' % (d, who), '-CA', d + '/ca.crt', '-CAkey', d + '/ca.key', '-CAcreateserial', '-extfile', '%s/%s.ext' % (d, who), '-out', '%s/%s.crt' % (d, who)])[1]
    log = open(d + '/server.log', 'w')
    run(ns('mkdir', '-p', '/dev/net'))
    server = subprocess.Popen(ns('openvpn', '--dev', 'tun9', '--dev-type', 'tun', '--server', '10.99.0.0', '255.255.255.0', '--topology', 'subnet', '--port', '1194', '--dh', 'none', '--ca', d + '/ca.crt',
                                 '--cert', d + '/server.crt', '--key', d + '/server.key', '--keepalive', '5', '20'), stdout=log, stderr=log)
    text = open(d + '/ca.crt').read()
    inline = '\n'.join('<%s>\n%s</%s>' % (k, open(d + '/' + f).read(), k) for k, f in (('ca', 'ca.crt'), ('cert', 'chris.crt'), ('key', 'chris.key')))
    path = put('vpn/work.ovpn', 'client\ndev tun\nproto udp\nremote 10.79.0.2 1194\nnobind\nremote-cert-tls server\n' + inline + '\n')
    r = helper('hearth-network', 'vpn-import', path)
    check('Settings takes an OpenVPN file', r.get('kind') == 'openvpn' and r.get('uuid') and 'BEGIN' in text, [r, said[-300:]])
    if r.get('uuid'):
        # (a VPN goes over a network that's up: the way to the other PC, as NetworkManager's own)
        run(['nmcli', 'device', 'set', 'far0', 'managed', 'yes'])
        net = run(['nmcli', 'connection', 'add', 'type', 'ethernet', 'ifname', 'far0', 'con-name', 'to-far', 'ipv4.method', 'manual', 'ipv4.addresses', '10.79.0.1/24', 'ipv4.gateway', '10.79.0.2', 'ipv6.method', 'disabled'])[1]
        net += run(['nmcli', '--wait', '30', 'connection', 'up', 'to-far'], timeout=45)[1]
        code, out = run(['nmcli', '--wait', '40', 'connection', 'up', 'uuid', r['uuid']], timeout=60)
        out = net + out
        there = until(lambda: run(['ping', '-c', '1', '-W', '1', '10.99.0.1'])[0] == 0, 15)
        check('and connects: the other side answers through it', code == 0 and there, ' '.join(run(c)[1] for c in (['ip', 'route', 'get', '10.99.0.1'], ['ip', '-br', 'addr'], ns('ip', '-br', 'addr'), ['sh', '-c', 'nft list ruleset | grep -iE "chain|drop|reject|policy" | head -40'])) + out[-200:] + open(d + '/server.log').read()[-200:])
        check('once connected it is nobody any more', run(['ps', '-o', 'user=', '-C', 'openvpn'])[1].split().count('nm-openvpn') == 1, run(['ps', '-eo', 'user,args'])[1][-600:])
        run(['nmcli', 'connection', 'down', 'uuid', r['uuid']])
        check('and nothing of it stays when it is off', until(lambda: run(['ip', 'addr'])[1].count('10.99.0.') == 0, 10), run(['ip', 'addr'])[1])
        run(['nmcli', 'connection', 'delete', 'uuid', r['uuid']])
        run(['nmcli', 'connection', 'delete', 'to-far'])
    server.terminate()
    # Windows' install.wim is too big for a stick's FAT: split, as Disks does it, and whole again.
    big = T + '/windows'
    os.makedirs(big)
    with open(big + '/a.bin', 'wb') as f:
        f.write(os.urandom(6 << 20))
    code, out = run(['wimlib-imagex', 'capture', big, T + '/install.wim', '--compress=none'])
    code2, out2 = run(['wimlib-imagex', 'split', T + '/install.wim', T + '/install.swm', '2'])
    parts = [f for f in os.listdir(T) if f.endswith('.swm')]
    code3, out3 = run(['wimlib-imagex', 'apply', T + '/install.swm', '1', T + '/back', '--ref=' + T + '/install*.swm'])
    check("Windows' big file is split for a stick and whole again", code == code2 == code3 == 0 and len(parts) >= 1 and open(big + '/a.bin', 'rb').read() == open(T + '/back/a.bin', 'rb').read(), out[-200:] + out2[-300:] + out3[-300:])
    code, out = run(['ssh-keygen', '-q', '-t', 'ed25519', '-N', '', '-f', T + '/key'])
    code2, out2 = run(['ssh', '-V'])
    check('ssh makes a key', code == 0 and code2 == 0 and open(T + '/key.pub').read().startswith('ssh-ed25519 ') and not shutil.which('sshd'), out + out2)
    code, out = run(['rsync', '-a', big + '/', T + '/copy/'])
    check('rsync copies', code == 0 and os.path.getsize(T + '/copy/a.bin') == 6 << 20, out)
    check('a phone\'s files can be a folder (sshfs)', run(['sshfs', '-V'])[0] == 0)
    code, out = person('gsettings set org.gnome.desktop.interface cursor-size 48 && gsettings get org.gnome.desktop.interface cursor-size; flatpak list >/dev/null && echo listed; nano --version | head -1', session=True)
    check('settings are kept, Flatpak answers, and nano is there', '48' in out.split() and 'listed' in out and 'GNU nano' in out, out)
    code, out = person('mkdir -p ~/.local/bin; printf "#!/bin/sh\\necho mine" > ~/.local/bin/of-my-own; chmod +x ~/.local/bin/of-my-own; bash -lc of-my-own; [ -e ~/.bashrc ] || echo ". /etc/bash.bashrc" > ~/.bashrc; bash -ic of-my-own')
    check('what you put in ~/.local/bin is found by its name', out.split().count('mine') == 2, out)
    code, out = run(['ffmpeg', '-hide_banner', '-encoders'])
    check("FFmpeg knows an Nvidia card's encoder", all(e in out for e in ('h264_nvenc', 'hevc_nvenc', 'av1_nvenc')), out[-300:])
    code, out = run(['gst-inspect-1.0', 'nvcodec'], timeout=90)
    check("and so does GStreamer", code == 0 and 'libgstnvcodec' in out, out[-300:])
    lic = '/usr/share/licenses/'
    said = open(lic + 'LIST.txt').read() if os.path.exists(lic + 'LIST.txt') else ''
    check('every part has its license to read, in a list', all(re.search(r'^%s +\S+ +%s' % (re.escape(n), l), said, re.M) and os.listdir(lic + n) for n, l in (('ffmpeg', 'GPL-3.0'), ('x264', 'GPL-2.0'), ('linux', 'GPL-2.0'), ('qtbase', 'LGPL-3.0'), ('nvidia', 'LicenseRef'))) and len(os.listdir(lic + 'rust')) > 900, said[:300])
    code, out = person('gpu-screen-recorder --version')   # (never as root: it says so)
    code2, out2 = run(['sh', '-c', 'ldd /bin/gpu-screen-recorder /bin/gsr-kms-server | grep "not found"'])
    check("Recorder's own recorder starts (instant replay)", code == 0 and re.search(r'\d+\.\d+', out) and code2 != 0, out + out2)
    # (what PC Remote Play and Recorder put together; a card's own encoders show up only where such a card is)
    gone = [e for e in ('pipewiresrc', 'videoconvert', 'videoconvertscale', 'x264enc', 'h264parse', 'h265parse', 'opusenc', 'mp4mux', 'appsink') if run(['gst-inspect-1.0', '--exists', e], timeout=60)[0] != 0]
    check('the pieces PC Remote Play and Recorder put together are here', not gone, gone)
    code, out = run(['gst-launch-1.0', '-q', 'videotestsrc', 'num-buffers=30', '!', 'video/x-raw,width=640,height=360', '!', 'x264enc', 'tune=zerolatency', '!', 'h264parse', '!', 'mp4mux', '!', 'filesink', 'location=' + T + '/x.mp4'], timeout=90)
    check('and without one, the processor does it (x264)', code == 0 and os.path.getsize(T + '/x.mp4') > 5000 and 'codec_name=h264' in run(['ffprobe', '-v', 'error', '-show_streams', T + '/x.mp4'])[1], out)


def work_vpns():
    """L2TP/IPsec and IPsec, typed in on Settings' page, to a work's server in the other PC's network. What's seen through them is seen no other way:
    the server there answers only what came through IPsec, and L2TP only inside it."""
    d = T + '/ipsec'
    os.makedirs(d + '/ipsec.d/certs')
    for f in ('private', 'cacerts', 'aacerts', 'acerts', 'crls', 'ocspcerts', 'reqs'):
        os.makedirs(d + '/ipsec.d/' + f)
    os.makedirs(d + '/ppp')
    key, secret = 'a key that is shared by everybody', 'correct horse'
    said = run(['openssl', 'req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-days', '2', '-subj', '/CN=The work CA', '-keyout', d + '/ca.key', '-out', d + '/ca.crt', '-addext', 'basicConstraints=critical,CA:TRUE'])[1]
    put('ipsec/ext', 'subjectAltName=DNS:vpn.work.test,IP:10.79.0.2\nextendedKeyUsage=serverAuth\n')
    said += run(['openssl', 'req', '-newkey', 'rsa:2048', '-nodes', '-subj', '/CN=vpn.work.test', '-keyout', d + '/ipsec.d/private/work.key', '-out', d + '/work.csr'])[1]
    said += run(['openssl', 'x509', '-req', '-days', '2', '-in', d + '/work.csr', '-CA', d + '/ca.crt', '-CAkey', d + '/ca.key', '-CAcreateserial', '-extfile', d + '/ext', '-out', d + '/ipsec.d/certs/work.crt'])[1]
    put('ipsec/ipsec.conf', """config setup
conn %default
  left=10.79.0.2
  leftid=10.79.0.2
  right=%any
  auto=add
conn name
  keyexchange=ikev2
  leftauth=pubkey
  leftcert=work.crt
  leftsendcert=always
  leftsubnet=10.98.0.1/32
  rightauth=eap-mschapv2
  rightsourceip=10.98.1.0/24
  eap_identity=%any
conn key
  keyexchange=ikev2
  leftauth=psk
  leftsubnet=10.98.0.1/32
  rightauth=psk
  rightsourceip=10.98.2.0/24
conn l2tp
  keyexchange=ikev1
  authby=secret
  type=transport
  leftprotoport=17/1701
  rightprotoport=17/%any
""")
    put('ipsec/ipsec.secrets', ': RSA work.key\n: PSK "%s"\nchris : EAP "%s"\n' % (key, secret))
    put('ipsec/xl2tpd.conf', '[global]\nport = 1701\n[lns default]\nip range = 10.98.3.10-10.98.3.20\nlocal ip = 10.98.3.1\nrequire chap = yes\nrefuse pap = yes\nrequire authentication = yes\nname = work\npppoptfile = %s/ppp-options\n' % d)
    put('ipsec/ppp-options', 'require-mschap-v2\nmtu 1400\nmru 1400\nnoccp\nauth\nnodefaultroute\nnodetach\ndebug\nlogfile %s/ppp.log\n' % d)
    put('ipsec/ppp/chap-secrets', 'chris * correcthorse *\n')
    os.chmod(d + '/ppp/chap-secrets', 0o600)
    put('ipsec/rules', """table inet work {
  chain in {
    type filter hook input priority 0;
    iifname "lo" accept
    udp dport 1701 meta ipsec missing drop
    ip daddr 10.98.0.1 meta ipsec missing iifname != "ppp*" drop
  }
}
""")
    said += run(ns('ip', 'addr', 'add', '10.98.0.1/32', 'dev', 'lo'))[1] + run(ns('nft', '-f', d + '/rules'))[1]
    log = open(d + '/server.log', 'w')
    # (a namespace of its own has its own folders too: the server's keys and files aren't this PC's)
    server = subprocess.Popen(ns('sh', '-c', 'mount -t tmpfs tmpfs /run && mount --bind {0}/ipsec.d /etc/ipsec.d && mount --bind {0}/ipsec.secrets /etc/ipsec.secrets && mount --bind {0}/ppp /etc/ppp && mkdir -p /run/xl2tpd && {{ '
                                     'xl2tpd -D -c {0}/xl2tpd.conf & exec /usr/libexec/ipsec/starter --nofork --conf {0}/ipsec.conf; }}'.format(d)), stdout=log, stderr=log, start_new_session=True)
    trusted = '/etc/ssl/certs/hearth-test-work.pem'
    shutil.copy(d + '/ca.crt', trusted)
    run(['nmcli', 'device', 'set', 'far0', 'managed', 'yes'])
    said += run(['nmcli', 'connection', 'add', 'type', 'ethernet', 'ifname', 'far0', 'con-name', 'to-work', 'ipv4.method', 'manual', 'ipv4.addresses', '10.79.0.1/24', 'ipv4.gateway', '10.79.0.2', 'ipv6.method', 'disabled'])[1]
    said += run(['nmcli', '--wait', '30', 'connection', 'up', 'to-work'], timeout=45)[1]
    # (this machine's own way out was made by the kernel, with a 0 in front of every other: an ordinary PC's is NetworkManager's, behind a VPN's)
    way = run(['ip', '-4', 'route', 'show', 'default'])[1].splitlines()
    ordinary = [w for w in way if ' metric ' not in w]
    for w in ordinary:
        run(['ip', 'route', 'del'] + w.split())
        said += run(['ip', 'route', 'add'] + w.split() + ['metric', '1000'])[1]
    up = until(lambda: ':500 ' in run(ns('ss', '-lnu'))[1] and ':1701 ' in run(ns('ss', '-lnu'))[1], 20)
    check('(the test: a server of a work is there)', up, said[-400:] + open(d + '/server.log').read()[-500:])
    have = {t['id'] for t in helper('hearth-network', 'status').get('vpnTypes', []) if t.get('installed')}
    check("Settings offers just the VPNs that are here: IPsec and L2TP", have == {'ipsec', 'l2tp'}, have)
    seen = lambda: run(['ping', '-c', '1', '-W', '1', '10.98.0.1'])[0] == 0

    def one(what, typed, wrong=None):
        """Typed in, connected, used, off, taken out. `wrong`: a password that isn't it doesn't connect, and it says so in words."""
        check('without it (%s) the work is out of reach' % what, not seen())
        r = helper('hearth-network', 'vpn-add', input=json.dumps(dict(typed, name='Work', gateway='10.79.0.2')))
        if not check('Settings takes a VPN typed in: ' + what, r.get('uuid'), r):
            return
        since = time.time()
        code, out = run(['python3', SHELL + 'hearth-network', 'vpn-up', r['uuid']], input='', timeout=90)
        if wrong:
            check('and with %s it does not connect, and says so' % wrong, code != 0 and not seen() and out.startswith('error: ') and 'journalctl' not in out, out)
        else:
            there = until(seen, 10)
            why = '' if code == 0 and there else out[-150:] + run(['ip', 'route'])[1] + run(['ip', 'route', 'get', '10.98.0.1'])[1] + run(ns('ip', 'route'))[1] + run(ns('nft', 'list', 'ruleset'))[1] + run(ns('ip', '-s', 'link', 'show', 'ppp0'))[1] + run(['ip', '-s', 'link', 'show', 'ppp0'])[1]
            check('and connects: the work answers through it (%d s)' % (time.time() - since), code == 0 and there, why)
            run(['python3', SHELL + 'hearth-network', 'vpn-down', r['uuid']], timeout=60)
            check('and is out of reach again when it is off', until(lambda: not seen(), 10), run(['ip', 'route', 'show', 'table', 'all'])[1][-500:])
        run(['nmcli', 'connection', 'delete', 'uuid', r['uuid']])

    one('IPsec with a name and password', {'type': 'ipsec', 'user': 'chris', 'password': secret})
    one('IPsec with a wrong password', {'type': 'ipsec', 'user': 'chris', 'password': 'wrong horse'}, 'a wrong password')
    one('IPsec with a key', {'type': 'ipsec', 'psk': key})
    one('L2TP/IPsec', {'type': 'l2tp', 'user': 'chris', 'password': 'correcthorse', 'psk': key})
    one('L2TP/IPsec with a wrong key', {'type': 'l2tp', 'user': 'chris', 'password': 'correcthorse', 'psk': key + '!'}, 'a wrong key')
    left = '/etc/ipsec.d/ipsec.nm-l2tp.secrets'
    check('its key stays in no file once it is off', os.path.exists(left) and key not in open(left).read(), os.path.exists(left))
    os.remove(trusted)
    try:
        os.killpg(server.pid, 15)
    except OSError:
        pass
    run(ns('sh', '-c', 'nft delete table inet work; ip addr del 10.98.0.1/32 dev lo; for p in $(ip netns pids far); do case "$(cat /proc/$p/comm)" in starter|charon|xl2tpd|pppd) kill $p ;; esac; done'))
    run(['nmcli', 'connection', 'delete', 'to-work'])
    for w in ordinary:
        run(['ip', 'route', 'del'] + w.split() + ['metric', '1000'])
        run(['ip', 'route', 'add'] + w.split())
    left = lambda: run(['sh', '-c', 'ps -eo pid,ppid,args | grep -E "ipsec/(charon|starter)( |$)|xl2tpd|pppd" | grep -v grep'])[1].strip()
    gone = until(lambda: not left(), 40)
    check('and none of L2TP runs or listens afterwards', gone and ':1701 ' not in run(['ss', '-lnup'])[1], left() + run(['sh', '-c', 'grep -hiE "l2tp|ipsec|charon|starter" /run/log/*.log | tail -14 | cut -c1-160'])[1])


def buttons():
    """Remap's service: a pretend controller's A types Enter, once a person has turned it on. Mouse's: the bus starts it when it's asked."""
    import evdev
    from evdev import ecodes as e
    check('Input Remapper is off until it is turned on', run(['systemctl', 'is-enabled', 'input-remapper'])[1].strip() == 'disabled' and not run(['pgrep', '-f', 'input-remapper-service'])[1].strip())
    run(['modprobe', 'uinput'])
    pad = evdev.UInput({e.EV_KEY: [e.BTN_SOUTH, e.BTN_EAST, e.BTN_NORTH, e.BTN_WEST, e.BTN_START], e.EV_ABS: [(e.ABS_X, evdev.AbsInfo(0, -32768, 32767, 0, 0, 0)), (e.ABS_Y, evdev.AbsInfo(0, -32768, 32767, 0, 0, 0))]}, name='Pretend Pad')
    time.sleep(2)
    os.chown(pad.device.path, 1000, -1)   # (as the person at the PC may read a controller: here nobody sits at it)
    code, out = run(['systemctl', 'enable', '--now', 'input-remapper'])
    up = check('turned on, it runs', code == 0 and until(lambda: run(['systemctl', 'is-active', 'input-remapper'])[1].strip() == 'active', 25), out + run(['journalctl', '-u', 'input-remapper', '-n', '25'])[1])
    conf = '/home/hearth/.config/input-remapper-2'   # (it looks where the account's folder is, not where HOME points)
    os.makedirs(conf + '/presets/Pretend Pad', exist_ok=True)
    # as Hearth Remap writes it (hosts/hearth-ui/apps/remap/src/ir.rs)
    json.dump([{'input_combination': [{'type': 1, 'code': e.BTN_SOUTH}], 'target_uinput': 'keyboard', 'output_symbol': 'Return', 'mapping_type': 'key_macro'}], open(conf + '/presets/Pretend Pad/Desktop.json', 'w'))
    json.dump({'version': '2.1.1', 'autoload': {}}, open(conf + '/config.json', 'w'))
    shutil.copy('/usr/share/hearth/checks/remap-keys.json', conf + '/xmodmap.json')
    run(['chown', '-R', '1000:1000', '/home/hearth'])
    if up:
        code, out = person('input-remapper-control --command start --device "Pretend Pad" --preset Desktop')
        state = lambda: run(['busctl', '--system', 'call', 'inputremapper.Control', '/inputremapper/Control', 'inputremapper.Control', 'get_state', 's', 'Pretend Pad'])[1]
        on = until(lambda: 'RUNNING' in state(), 15)
        heard = []
        for path in evdev.list_devices():
            d = evdev.InputDevice(path)
            if d.name == 'input-remapper keyboard':
                pad.write(e.EV_KEY, e.BTN_SOUTH, 1); pad.syn(); time.sleep(0.3); pad.write(e.EV_KEY, e.BTN_SOUTH, 0); pad.syn(); time.sleep(0.7)
                try:
                    heard = [(x.code, x.value) for x in d.read() if x.type == e.EV_KEY]
                except BlockingIOError:
                    pass
        check("a controller's button types a key", on and (e.KEY_ENTER, 1) in heard and (e.KEY_ENTER, 0) in heard, [out, state(), heard, run(['journalctl', '-u', 'input-remapper', '-n', '25'])[1][-900:]])
        person('input-remapper-control --command stop-all')
    run(['systemctl', 'disable', '--now', 'input-remapper'])
    check('and off again nothing of it stays', until(lambda: not run(['pgrep', '-f', 'input-remapper-service'])[1].strip(), 15))
    pad.close()
    code, out = person('busctl --system get-property org.freedesktop.ratbag1 /org/freedesktop/ratbag1 org.freedesktop.ratbag1.Manager APIVersion; busctl --system get-property org.freedesktop.ratbag1 /org/freedesktop/ratbag1 org.freedesktop.ratbag1.Manager Devices')
    check("the mice's helper starts when Mouse asks, and says there is none here", 'i 2' in out and 'ao 0' in out, out)
    run(['pkill', 'ratbagd'])


def tuning():
    """Task Manager's Tuning page: LACT's helper is off, starts when it's turned on, and answers on the socket the page asks."""
    r = helper('hearth-gputune', 'status')
    check('tuning a graphics card: here, and off until it is used', r.get('installed') is True and r.get('lact') is False and not pid_of('lact'), r)
    code, out = run(['systemctl', 'enable', '--now', 'lactd.service'])
    up = until(lambda: os.path.exists('/run/lactd.sock'), 20)
    said = ''
    if up:
        with socket.socket(socket.AF_UNIX) as s:
            s.settimeout(10)
            s.connect('/run/lactd.sock')
            s.sendall(b'{"command": "list_devices"}\n')
            said = s.recv(65536).decode()
    check('turned on, it answers', up and '"status":"ok"' in said.replace(' ', ''), out + said + run(['journalctl', '-u', 'lactd', '-n', '15'])[1][-800:])
    r = helper('hearth-gputune', 'status')
    check('and the page says what it found, in words', bool(r) and 'Traceback' not in str(r), r)
    run(['systemctl', 'disable', '--now', 'lactd.service'])
    check('and off again it ends', until(lambda: not pid_of('lact'), 15))


def bring():
    """Import: a Windows drive and a second one, as pretend drives; copied from the first, moved from the second."""
    def drive(name, size, make, kind):
        img = T + '/' + name + '.img'
        said = run(['truncate', '-s', size, img])[1] + run(make + [img])[1]
        dev = run(['losetup', '-f', '--show', img])[1].strip()
        at = T + '/' + name
        os.makedirs(at)
        said += run(['mount', '-t', kind, dev, at])[1]
        return dev, at, said

    def steam(at, appid, name):
        os.makedirs(at + '/steamapps/common/' + name)
        with open(at + '/steamapps/common/' + name + '/game.bin', 'wb') as f:
            f.write(os.urandom(300000))
        with open(at + '/steamapps/appmanifest_%s.acf' % appid, 'w') as f:
            f.write('"AppState"\n{\n\t"appid"\t\t"%s"\n\t"name"\t\t"%s"\n\t"StateFlags"\t\t"4"\n\t"installdir"\t\t"%s"\n\t"SizeOnDisk"\t\t"300000"\n}\n' % (appid, name, name))
    win, at, said = drive('win', '4G', ['mkfs.ntfs', '-F', '-Q', '-q', '-L', 'Windows'], 'ntfs3')
    games, at2, more_said = drive('games', '600M', ['mke2fs', '-t', 'ext4', '-F', '-q', '-L', 'GAMES'], 'ext4')
    os.makedirs(at + '/Windows/System32')
    os.makedirs(at + '/Users/sam/Documents')
    with open(at + '/Users/sam/Documents/letter.txt', 'w') as f:
        f.write('dear reader')
    steam(at + '/Program Files (x86)/Steam', '1145360', 'Hades')
    steam(at2 + '/SteamLibrary', '620', 'Portal 2')
    original = open(at2 + '/SteamLibrary/steamapps/common/Portal 2/game.bin', 'rb').read()
    run(['sync'])
    run(['umount', at])
    run(['umount', at2])
    admin = lambda what, **k: run(['hearth-admin' if shutil.which('hearth-admin') else ADMIN + 'hearth-admin', what], env={'PKEXEC_UID': '1000'}, timeout=150, **k)
    code, out = admin('import-scan')
    found = {d['dev']: d for d in last(out).get('drives', [])}
    w, g = found.get(win, {}), found.get(games, {})
    check("Import finds Windows' games and files, and another drive's games", [x['name'] for x in w.get('steam', [])] == ['Hades'] and any(x['name'] == 'Documents' for x in w.get('files', [])) and [x['name'] for x in g.get('steam', [])] == ['Portal 2'], said + more_said + out[-900:])
    if w and g:
        keys = [x['key'] for x in w['steam']] + [x['key'] for x in w['files'] if x['name'] == 'Documents']
        code, out = admin('import-run', input=json.dumps({'mode': 'copy', 'items': keys, 'root': '/home/hearth/Games'}) + '\n')
        r = last(out)
        copy = run(['find', '/home/hearth', '-name', 'letter.txt', '-path', '*Imported from*'])[1].strip()
        mine = run(['find', '/home/hearth', '/data/games', '-name', 'game.bin', '-user', '1000'])[1]
        check('copied: they are yours, and Steam gets its game', len(r.get('done', [])) == 2 and not r.get('failed') and copy and open(copy).read() == 'dear reader' and '/Hades/' in mine, out[-900:] + mine)
        code, out = admin('import-run', input=json.dumps({'mode': 'move', 'items': [x['key'] for x in g['steam']], 'root': '/home/hearth/Games'}) + '\n')
        r = last(out)
        mine = run(['find', '/home/hearth', '/data/games', '-path', '*Portal 2/game.bin'])[1].strip().splitlines()
        run(['mount', '-o', 'ro', games, at2])
        check('moved: the same file, and gone from the other drive', len(r.get('moved', [])) == 1 and mine and open(mine[0], 'rb').read() == original and not os.path.exists(at2 + '/SteamLibrary/steamapps/common/Portal 2'), out[-900:])
        run(['umount', at2])
        run(['mount', '-t', 'ntfs3', '-o', 'ro', win, at])
        check("Windows' own drive is as it was", os.path.exists(at + '/Users/sam/Documents/letter.txt') and os.path.exists(at + '/Program Files (x86)/Steam/steamapps/common/Hades/game.bin'))
        run(['umount', at])
    admin('import-unmount')
    # The same page offers to remove the old system and to give Hearth its room: made for Btrfs, so here both have to say no, before touching anything.
    before = open('/proc/partitions').read()
    no = [admin('takeover-plan')[1], admin('space-status')[1], admin('takeover-run', input='{"remove": ["%s"], "windowsBoot": true}\n' % win)[1], run([ADMIN + 'hearth-admin', 'space-grow', '--from', 'free', '--gb', '1'], env={'PKEXEC_UID': '1000'})[1]]
    check('removing another system and growing Hearth say no in words, and touch nothing', all('Nothing was changed' in x for x in no) and open('/proc/partitions').read() == before, no)
    for d in (win, games):
        run(['losetup', '-d', d])


def main():
    shutil.rmtree(T, ignore_errors=True)
    os.makedirs(T)
    os.chmod(T, 0o755)
    for part in (listed, words, files, vaults, sharing, scanners, fingers, hardware, voice, sleeping, more, work_vpns, buttons, tuning, bring):
        begun = time.time()
        try:
            part()
        except Exception as e:   # one group that breaks doesn't hide the others
            import traceback
            traceback.print_exc()
            check(part.__name__ + ' went through', False, repr(e))
        print('-- %s: %d s' % (part.__name__, time.time() - begun), flush=True)
    run(['ip', 'netns', 'del', 'far'])
    run(['ip', 'link', 'del', 'far0'])
    print('all right' if not bad else '%d wrong' % len(bad))
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main())

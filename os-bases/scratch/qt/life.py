#!/usr/bin/env python3
"""A first day, and the hours after it, on a PC that started from its own drive (qt/life.sh): what day.py and use.py leave out.

  life.py OUT DRIVE - first|apps|kinds|doubles|settings|changes|hands|full|web|store|crash|rest

first     signing up step by step, Wi-Fi and Bluetooth, sound, the clipboard, another password, a restart
apps      every app in the menu: how fast it opens, what it takes with nobody touching it, that it closes
kinds     one file of each kind, opened the way other programs do it (xdg-open)
doubles   the same files, by a double click in Files
settings  every page of Settings
changes   settings changed with the keyboard, signed out and in: still so
hands     a finger alone, then a controller alone
full      a drive with nothing left on it, and room again
web       pages, a video, a download, and the network pulled in the middle of one
store     the Hearth Store's pages, and what it says is installed held against what is
crash     an app, Mantel and the window manager, each killed
rest      left alone (REST_HOURS): memory and the processor over time"""
import json
import os
import re
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import day  # noqa: E402
from day import HOME, ME, PASSWORD, by_name, check, pc, say, session, shot, windows_closed  # noqa: E402

REPO = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../..')
IPC = 'quickshell ipc -p /usr/share/nimbus/desktop/shell call '


def note(*a):
    say('NOTE', *a)


def ipc(words, limit=20):
    return session(IPC + words, limit)[0]


def windows():
    t = ipc('winlist state')
    try:
        return json.loads(t[t.index('{'):])['windows']
    except (ValueError, KeyError):
        return []


def put(path, text):
    """A small file inside, anybody's to read."""
    pc.run("cat > %s <<'HEARTH-END'\n%s\nHEARTH-END\nchmod 755 %s" % (path, text, path))


def settings_page(page):
    ipc('settings page ' + page)


def log_out_and_in(password=PASSWORD, name='signed-in-again'):
    ipc('leave logout')
    time.sleep(2)
    pc.key('ret')
    if not check('Log out ends at the login screen', pc.until('[ ! -e /run/user/1000/hearth-shell-up ] && ls /run/user/*/hearth-greeter-ready', 60)):
        shot('no-login-screen')
        return False
    time.sleep(5)
    shot('login-screen')
    pc.type(password)
    pc.key('ret')
    ok = check('signed in again', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 120), pc.run('tail -5 /run/log/greeter.log')[0])
    time.sleep(10)
    shot(name)
    return ok


# ================================================================ first
def first():
    # ---- what was picked, and what a new account starts with
    lang = pc.run('tr "\\0" "\\n" < /proc/$(pgrep -u %s -x quickshell | head -1)/environ | grep ^LANG=' % ME)[0]
    check('the desktop has a language (dates, °F, letters)', 'UTF-8' in lang, lang)
    check('the sign-in switch says what was picked when signing up', pc.run('hearth-people signin | grep -q auto; a=$?; [ -e /etc/nimbus/no-autologin ]; b=$?; [ $a != $b ]')[1] == 0, pc.run('hearth-people signin; ls /etc/nimbus')[0])
    settings_page('signin')
    time.sleep(5)
    shot('signin-options')
    windows_closed()
    for ask in ('logs.query', 'logs.apps', 'logs.boots'):
        t = session("hearth-tools --call %s '{}'" % ask, 60)[0]
        check('Logs has something to show (%s)' % ask, '"msg"' in t or '"session"' in t or '"index"' in t or t.count('"') > 6, t[:300])
    session('gtk-launch hearth-logs')
    time.sleep(8)
    shot('logs')
    windows_closed()
    # ---- the pages for somebody with no Wi-Fi and no Bluetooth, then with both
    for page in ('wifi', 'bluetooth'):
        settings_page(page)
        time.sleep(6)
        shot('none-' + page)
    windows_closed()
    street = pc.run('T=/tmp/street; mkdir -p $T; . /usr/lib/hearth-test/street.sh; street_up', 90)
    check('(a pretend access point)', street[1] == 0, street)
    pc.run('/sbin/modprobe hci_vhci; /usr/lib/hearth-test/btvirt -l1 >/tmp/bt.log 2>&1 &')
    pc.until('bluetoothctl show | grep -q Controller', 40)
    settings_page('wifi')
    time.sleep(12)
    p = pc.find('Hearth Test', tries=6, left=pc.w * 0.25)
    shot('wifi')
    if check('Settings lists the Wi-Fi network', p is not None, pc.words[:600]):
        pc.click(*p)
        time.sleep(3)
        shot('wifi-picked')
        if pc.shows('Password', 'password'):
            pc.type('wrong word 1')
            pc.key('ret')
            time.sleep(25)
            shot('wifi-wrong')
            say('after a wrong password: ' + pc.run('nmcli -t -f NAME,UUID connection; nmcli device')[0][-900:])
            check('a wrong password is said to be, and asked for again', pc.shows('Type it again'), pc.words[:600])
            pc.type('correct horse')
            pc.key('ret')
        check('joined with the password typed in Settings', pc.until('nmcli -t -f DEVICE,STATE device | grep -q "^wlan0:connected"', 45), pc.run('nmcli device; nmcli connection')[0])
        time.sleep(8)
        shot('wifi-joined')
        for n in range(5):
            pc.key('down')
        time.sleep(0.5)
        shot('wifi-with-the-keys')
    settings_page('bluetooth')
    time.sleep(12)
    shot('bluetooth')
    pc.key('meta_l-a')
    time.sleep(3)
    shot('quick-with-radios')
    pc.key('esc')
    windows_closed()

    # ---- sound
    settings_page('sound')
    time.sleep(6)
    shot('sound')
    p = pc.find('Test', left=pc.w * 0.3, exact=True)
    if p:
        pc.click(*p)
        time.sleep(1.5)
        shot('sound-test')
    windows_closed()
    pc.key('volumeup')
    time.sleep(0.7)
    shot('volume-key')
    pc.key('audiomute')
    time.sleep(0.7)
    shot('mute-key')
    check('the mute key mutes', 'MUTED' in session('wpctl get-volume @DEFAULT_AUDIO_SINK@')[0])
    pc.key('audiomute')

    # ---- the app menu and its search, as people type
    pc.key('meta_l')
    time.sleep(2.5)
    shot('menu')
    pc.key('esc')
    for word in ('wifi', 'calculator', '12*12', 'bluetooth', 'wallpaper', 'uninstall', 'printer', 'letter', 'shut down'):
        pc.key('meta_l')
        time.sleep(1.5)
        for c in word:
            pc.key({' ': 'spc', '*': 'shift-8'}.get(c, c), wait=0.07)
        time.sleep(3)
        shot('search-' + re.sub(r'\W+', '-', word))
        pc.key('esc', 'esc')
        time.sleep(1)
        ipc('launcher close')

    # ---- a terminal of theirs: what Home server's Drives page asks, and what programs have around them
    put('/tmp/ask.sh', 'exec > /tmp/ask.txt 2>&1; id; loginctl list-sessions; cat /proc/self/cgroup; echo "LANG=$LANG"; locale 2>/dev/null | head -2; for h in hearth-home-server-helper hearth-storage-helper; do ls -la /usr/libexec/nimbus/$h; timeout 20 pkexec /usr/libexec/nimbus/$h drives; echo "$h ended $?"; done; timeout 20 pkexec /usr/libexec/nimbus/hearth-admin printer-discover; echo "hearth-admin ended $?"')
    pc.key('meta_l-ret')
    time.sleep(7)
    pc.type('sh ')
    pc.key('slash')
    pc.type('tmp')
    pc.key('slash')
    pc.type('ask.sh')
    pc.key('ret')
    time.sleep(12)
    shot('asked')
    pc.key('esc')
    say('ASKED ' + pc.run('cat /tmp/ask.txt; tail -15 /run/log/polkit.log')[0].replace('\n', ' | '))
    windows_closed()

    # ---- the clipboard
    session('printf "first thing copied" | wl-copy; sleep 1; printf "second thing copied" | wl-copy')
    by_name('text')
    time.sleep(7)
    pc.key('meta_l-v')
    time.sleep(2.5)
    shot('clipboard')
    check('Win+V shows what was copied', pc.shows('first thing') and pc.shows('second thing'), pc.words[:500])
    pc.key('down', 'ret')
    time.sleep(2)
    shot('clipboard-pasted')
    check('and pastes the one that was picked', pc.shows('first thing copied'), pc.words[:300])
    windows_closed()
    time.sleep(1)
    shot('text-closed')
    pc.key('esc')

    # ---- the desktop itself: right click, a drag, the bar's own things
    for where, name in (((0.6, 0.45), 'desktop-menu'), ((0.98, 0.985), 'bar-end-menu')):
        pc.click(pc.w * where[0], pc.h * where[1], 'right')
        time.sleep(1.5)
        shot(name)
        pc.key('esc')
        time.sleep(0.5)
    pc.key('meta_l-n')
    time.sleep(2.5)
    shot('calendar-and-notices')
    pc.key('esc')
    pc.key('meta_l-tab')
    time.sleep(2.5)
    shot('rooms-switcher')
    pc.key('esc')
    pc.key('ctrl-shift-esc')
    time.sleep(6)
    shot('task-manager-key')
    windows_closed()

    # ---- another password, in Settings, typed by hand
    settings_page('signin')
    time.sleep(6)
    shot('sign-in-options')
    p = pc.scroll_to('Change password', pc.w * 0.6, pc.h * 0.6) or pc.where('Password', left=pc.w * 0.3)
    word = PASSWORD
    if check('Settings can change the password', p is not None, pc.words[:600]):
        pc.click(*p)
        time.sleep(2)
        shot('password-asked')
        for words, text in (('Current password', PASSWORD), ('New password', 'other horse 8'), ('again', 'other horse 8')):
            b = pc.find(words, left=pc.w * 0.3)
            if b:
                pc.click(*b)
                pc.type(text)
                time.sleep(0.5)
        shot('password-typed')
        pc.key('ret')
        time.sleep(6)
        shot('password-changed')
        said = pc.run("printf '%s' | timeout 10 /sbin/unix_chkpwd %s nullok </dev/null; grep ^%s: /etc/shadow | cut -d: -f3" % ('', ME, ME))
        say('shadow says: ' + said[0])
    windows_closed()

    # ---- restarted from the power menu, and signed in with whichever password is the account's
    pc.run('sync')
    pc.key('ctrl-alt-delete')
    time.sleep(3)
    shot('power-menu')
    p = pc.where('Restart')
    if check('the power menu has Restart', p is not None, pc.words[:300]):
        pc.click(*p)
        mark = time.time()
        if check('it starts again', pc.let_it(20) or pc.listen()) and check('to the login screen', pc.until('ls /run/user/*/hearth-greeter-ready', 150)):
            say('back at the login screen %d s after the click' % (time.time() - mark))
            time.sleep(4)
            shot('after-restart')
            for w in ('other horse 8', word):
                pc.type(w)
                pc.key('ret')
                if pc.until('[ -e /run/user/1000/hearth-shell-up ]', 45):
                    say('signed in with the %s password' % ('new' if w != word else 'OLD'))
                    check('the new password is the one that signs in', w != word)
                    break
                shot('not-signed-in')
            time.sleep(12)
            shot('desktop-after-restart')
            check('Wi-Fi is remembered after a restart', pc.run('ls /var/lib/NetworkManager/system-connections/ /etc/NetworkManager/system-connections/ | grep -q "Hearth Test"')[1] == 0)
            pc.take_mouse()


# ================================================================ apps
OPEN = r'''#!/usr/bin/env python3
# opens an app by its entry, as its owner; says how long until a window is there, what it holds, and how busy it is after
import json, os, subprocess, sys, time
IPC = ['quickshell', 'ipc', '-p', '/usr/share/nimbus/desktop/shell', 'call']
def wins():
    t = subprocess.run(IPC + ['winlist', 'state'], capture_output=True, text=True).stdout
    try: return json.loads(t[t.index('{'):])['windows']
    except Exception: return []
def mine():
    r = {}
    for p in filter(str.isdigit, os.listdir('/proc')):
        try:
            if os.stat('/proc/' + p).st_uid != os.getuid(): continue
            s = open('/proc/%s/stat' % p).read(); f = s[s.rindex(')') + 2:].split()
            r[p] = ((int(f[11]) + int(f[12])) / os.sysconf('SC_CLK_TCK'), open('/proc/%s/cmdline' % p).read().replace('\0', ' ')[:90])
        except OSError: pass
    return r
what = sys.argv[1]
if what == 'open':
    had = {w['id'] for w in wins()}; before = mine(); t = time.time()
    subprocess.Popen(sys.argv[2:], stdout=open('/tmp/app.log', 'w'), stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, start_new_session=True)
    new = []
    while time.time() - t < 80 and not new:
        new = [w for w in wins() if w['id'] not in had]
        time.sleep(0.05)
    ms = int((time.time() - t) * 1000)
    json.dump(list(before), open('/tmp/app-before', 'w'))
    print(json.dumps({'ms': ms if new else None, 'windows': [{'title': w['title'], 'app': w['appId']} for w in new]}))
elif what == 'rest':
    a = mine(); time.sleep(4); b = mine(); old = set(json.load(open('/tmp/app-before')))
    rows = []; mb = 0
    for p in b:
        if p in a and b[p][0] - a[p][0] > 0.10: rows.append('%.0f%% %s' % ((b[p][0] - a[p][0]) * 25, b[p][1]))
        if p not in old:
            try: mb += next(int(l.split()[1]) for l in open('/proc/%s/smaps_rollup' % p) if l.startswith('Pss:')) / 1024
            except (OSError, StopIteration): pass
    print(json.dumps({'busy': rows, 'mb': int(mb)}))
elif what == 'left':
    old = set(json.load(open('/tmp/app-before')))
    print(json.dumps([c for p, (_, c) in mine().items() if p not in old and 'winlist' not in c and '/tmp/open.py' not in c and c.strip() and not c.startswith('sleep ')]))
'''


def tell(cmd, limit=95):
    t = session('python3 -I /tmp/open.py ' + cmd, limit)[0]
    try:
        return json.loads(t.strip().split('\n')[-1])
    except ValueError:
        return {'said': t[-300:]}


def apps():
    put('/tmp/open.py', OPEN)
    ids = [x.strip() for x in ipc('launcher listed').split('\n') if re.fullmatch(r'[\w.-]+', x.strip()) and '.' not in x.strip()[-1:]]
    say('%d apps in the menu: %s' % (len(ids), ' '.join(ids)))
    check('the menu has apps', len(ids) > 20, ids)
    slow, never, stay, busy, table = [], [], [], [], []
    half = os.environ.get('APPS_HALF')
    if half:
        ids = ids[int(half)::2]
    for i in ids:
        a = tell('open gtk-launch ' + i)
        name = re.sub(r'\W+', '-', i)
        time.sleep(3)
        r = tell('rest')
        pc.point(pc.w / 2 + len(table) % 9, pc.h * 0.5)
        shot(name)
        w = a.get('windows') or []
        table.append('%-28s %6s ms  %4s MB  %s%s' % (i, a.get('ms'), r.get('mb'), ', '.join(x['title'] for x in w)[:60], '  BUSY ' + '; '.join(r['busy'])[:160] if r.get('busy') else ''))
        if not w:
            never.append(i)
            note('%s opened no window: %s · %s' % (i, session('cat /tmp/app.log')[0][-400:].replace('\n', ' | '), pc.words[:300]))
        elif a['ms'] > 2500:
            slow.append('%s %d ms' % (i, a['ms']))
        own = [b for b in r.get('busy') or [] if 'quickshell' not in b and 'firebox' not in b]
        if own:
            busy.append('%s: %s' % (i, '; '.join(own)[:160]))
        for _ in range(3):
            pc.key('alt-f4')
            time.sleep(1.2)
            if not windows():
                break
        still = windows()
        if still:
            shot(name + '-not-closed')
            note('%s: Alt+F4 left %s' % (i, [x['title'] for x in still]))
            stay.append(i)
            session("%s winlist act '%s' close" % (IPC.replace(' call ', ' call'), still[0]['title'].replace("'", '')))
            session('pkill -KILL -f "^/usr/libexec/hearth/apps/|^/usr/bin/hearth-|^/bin/hearth-" -u 1000; true')
            time.sleep(1)
        left = tell('left')
        if isinstance(left, list) and left:
            table[-1] += '  STILL RUNNING ' + ' ; '.join(left)[:200]
    print('\n'.join('  APP ' + t for t in table), flush=True)
    check('every app in the menu opens a window', not never, never)
    check('in under two and a half seconds (in a virtual PC)', not slow, slow)
    check('and closes with Alt+F4', not stay, stay)
    check('and none is busy with nobody touching it', not busy, ' || '.join(busy))


# ================================================================ kinds
MAKE = r'''cd ~/Documents && mkdir -p kinds && cd kinds
printf 'Hello, a text file.\n' > note.txt; printf '# A heading\n\nSome *words*.\n' > read.md; printf 'name,age\nChris,40\nDana,38\n' > table.csv; printf '{"a": 1}\n' > data.json
printf '<!doctype html><title>A page</title><h1>A page on this PC</h1>' > page.html
printf '#!/bin/sh\necho hello\n' > script.sh; chmod 755 script.sh
ffmpeg -loglevel error -y -f lavfi -i testsrc=s=1280x720:d=12:r=30 -f lavfi -i sine=440:d=12 -c:v libx264 -pix_fmt yuv420p -c:a aac film.mp4 2>&1 | tail -2
ffmpeg -loglevel error -y -f lavfi -i testsrc=s=1280x720:d=12:r=30 -f lavfi -i sine=440:d=12 -c:v libvpx-vp9 -c:a libopus film.webm 2>&1 | tail -2
ffmpeg -loglevel error -y -f lavfi -i testsrc=s=1280x720:d=5:r=30 -c:v mpeg4 film.mkv 2>&1 | tail -2
ffmpeg -loglevel error -y -f lavfi -i sine=440:d=12 song.mp3 2>&1 | tail -2; ffmpeg -loglevel error -y -f lavfi -i sine=440:d=12 song.flac 2>&1 | tail -2; ffmpeg -loglevel error -y -f lavfi -i sine=440:d=5 song.wav 2>&1 | tail -2
ffmpeg -loglevel error -y -f lavfi -i testsrc=s=1600x900 -frames:v 1 photo.png; ffmpeg -loglevel error -y -f lavfi -i testsrc=s=1600x900 -frames:v 1 photo.jpg; ffmpeg -loglevel error -y -f lavfi -i testsrc=s=320x200:d=1 moving.gif
ffmpeg -loglevel error -y -f lavfi -i testsrc=s=1600x900 -frames:v 1 photo.webp 2>&1 | tail -1
printf '<svg xmlns="http://www.w3.org/2000/svg" width="300" height="200"><circle cx="150" cy="100" r="80" fill="orange"/></svg>' > drawing.svg
python3 -I - <<'P'
import zipfile
def pdf():
    o = ["<</Type/Catalog/Pages 2 0 R>>", "<</Type/Pages/Kids[3 0 R]/Count 1>>", "<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]/Contents 4 0 R/Resources<</Font<</F 5 0 R>>>>>>", "<</Length 52>>stream\nBT /F 32 Tf 72 680 Td (A page of a PDF file) Tj ET   \nendstream", "<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>"]
    b = b"%PDF-1.4\n"; at = []
    for i, x in enumerate(o): at.append(len(b)); b += ("%d 0 obj%s\nendobj\n" % (i + 1, x)).encode()
    n = len(b); b += ("xref\n0 6\n0000000000 65535 f \n" + "".join("%010d 00000 n \n" % a for a in at) + "trailer<</Size 6/Root 1 0 R>>\nstartxref\n%d\n%%%%EOF\n" % n).encode()
    open("paper.pdf", "wb").write(b)
pdf()
T = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
with zipfile.ZipFile("letter.docx", "w") as z:
    z.writestr("[Content_Types].xml", T + '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>')
    z.writestr("_rels/.rels", T + '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>')
    z.writestr("word/document.xml", T + '<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>A letter made in Word</w:t></w:r></w:p></w:body></w:document>')
with zipfile.ZipFile("packed.zip", "w") as z:
    z.writestr("inside/one.txt", "one"); z.writestr("two.txt", "two")
open("setup.exe", "wb").write(b"MZ" + b"\0" * 58 + b"\x40\0\0\0" + b"PE\0\0" + b"\0" * 200)
open("program.deb", "wb").write(b"!<arch>\ndebian-binary   0           0     0     100644  4         `\n2.0\n")
P
tar -czf packed.tar.gz note.txt read.md; ls -la'''


def kinds():
    put('/tmp/open.py', OPEN)
    put('/tmp/make.sh', MAKE)
    say('made: ' + session('sh /tmp/make.sh', 200)[0].replace('\n', ' | ')[-2500:])
    files = [x for x in session('ls ~/Documents/kinds')[0].split() if '.' in x]
    check('a file of each kind was made', len(files) > 18, files)
    none = []
    for f in files:
        a = tell('open xdg-open %s/Documents/kinds/%s' % (HOME, f))
        time.sleep(5)
        shot(f.replace('.', '-'))
        w = a.get('windows') or []
        say('KIND %-14s %6s ms  %s  (%s)' % (f, a.get('ms'), [(x['app'], x['title']) for x in w], session('xdg-mime query default $(xdg-mime query filetype %s/Documents/kinds/%s)' % (HOME, f))[0].strip()))
        if not w and not pc.shows('Run', 'Open', 'app'):
            none.append(f)
        for _ in range(3):
            if not windows():
                break
            pc.key('alt-f4')
            time.sleep(1.2)
        pc.key('esc')
        if windows():
            session('pkill -KILL -f "^/usr/libexec/hearth/apps/|^/usr/bin/hearth-|^/bin/hearth-|firefox" -u 1000; true')
    check('every kind of file opens in something, or says why not', not none, none)


def basics():
    """tests.d/35-first-day.sh: programs open, files open, a restart comes back."""
    put('/tmp/open.py', OPEN)
    put('/tmp/make.sh', MAKE)
    session('sh /tmp/make.sh', 200)
    kinds = HOME + '/Documents/kinds/'
    for what, app in (('gtk-launch hearth-calculator', 'hearth-calculator'), ('gtk-launch hearth-settings', 'hearth-settings'), ('xdg-open %snote.txt' % kinds, 'hearth-text'),
                      ('xdg-open %sphoto.png' % kinds, 'hearth-photos'), ('xdg-open %ssong.mp3' % kinds, 'hearth-player'), ('xdg-open %spaper.pdf' % kinds, 'hearth-documents'),
                      ('xdg-open %spage.html' % kinds, 'hearth-browser')):
        a = tell('open ' + what)
        w = a.get('windows') or []
        check('%s opens it' % what, w and (not app or any(x['app'].startswith(app) for x in w)), a)
        time.sleep(1)
        shot(re.sub(r'\W+', '-', what.split('/')[-1]))
        windows_closed()
    log = lambda: open('console-day-basics.log', errors='replace').read()
    n = len(log())
    session('echo "kept over a restart" > ~/Documents/kept.txt')
    pc.run('sync; (sleep 2; reboot) >/dev/null 2>&1 &')
    pc.let_it(20)
    if check('it restarts', pc.listen() and '[hearth-init]' in log()[n:], log()[n:][-1500:]) and check('to the login screen', pc.until('ls /run/user/*/hearth-greeter-ready', 150)):
        time.sleep(4)
        pc.type(PASSWORD)
        pc.key('ret')
        check('and signs in', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 120), pc.run('tail -5 /run/log/greeter.log')[0])
        check('with the files from before', 'kept over a restart' in session('cat ~/Documents/kept.txt')[0] and '%PDF' in session('head -c 8 ~/Documents/kinds/paper.pdf')[0])
        time.sleep(8)
        shot('after-the-restart')


# ================================================================ doubles
ASKS = ('Extract here', 'Run in Terminal')


def browser():
    """Why the browser's first start is slow: the same start with and without its files in memory, and with and without a profile."""
    put('/tmp/open.py', OPEN)
    put('/tmp/watch.py', WATCH)
    ff, profile = '/usr/lib/hearth-browser/firefox', HOME + '/.local/share/nimbus/hearth-browser'
    say('its files: ' + pc.run('du -sh %s; ls -laS %s | head -6; ls -la %s/browser/omni.ja' % (ff, ff, ff))[0])
    fresh, cold = 'rm -rf %s ~chris/.cache/mozilla' % profile, 'sync; echo 3 > /proc/sys/vm/drop_caches'
    for name, before in (('new-profile-cold', (fresh, cold)), ('new-profile-in-memory', (fresh,)), ('second-start-in-memory', ()), ('second-start-cold', (cold,)), ('new-profile-in-memory-again', (fresh,))):
        for c in before:
            pc.run(c, 60)
        session('python3 -I /tmp/watch.py > /tmp/watch.txt 2>&1 &')
        a = tell('open gtk-launch hearth-browser')
        say('BROWSER %-28s %s ms' % (name, a.get('ms')))
        time.sleep(3)
        shot(name)
        print(session('pkill -f /tmp/watc[h].py; sleep 0.3; cat /tmp/watch.txt; tail -5 /tmp/app.log')[0][-6000:], flush=True)
        windows_closed()
        pc.until('! pgrep -f hearth-browser/firefox/firefox', 20)
    pc.run(cold, 60)
    say('all its files read once: ' + pc.run('time cat $(find %s -type f) > /dev/null' % ff, 120)[0])


WATCH = r'''#!/usr/bin/env python3
# every half second: what each of the person's processes that began since then used and waits for
import os, time
def now():
    r = {}
    for p in filter(str.isdigit, os.listdir('/proc')):
        try:
            if os.stat('/proc/' + p).st_uid != os.getuid(): continue
            s = open('/proc/%s/stat' % p).read(); f = s[s.rindex(')') + 2:].split()
            io = dict(l.split(': ') for l in open('/proc/%s/io' % p).read().splitlines())
            r[p] = (s[s.index('(') + 1:s.rindex(')')], f[0], int(f[11]) + int(f[12]), int(f[9]), int(io['read_bytes']) >> 20, open('/proc/%s/wchan' % p).read())
        except (OSError, ValueError, KeyError): pass
    return r
old = now(); t = time.time(); last = {}
while time.time() - t < 25:
    time.sleep(0.5); n = now()
    rows = ['%s[%s] %s cpu+%d major+%d read+%dMB %s' % (v[0], p, v[1], v[2] - last.get(p, (0,)*6)[2], v[3] - last.get(p, (0,)*6)[3], v[4] - last.get(p, (0,)*6)[4], v[5]) for p, v in n.items() if p not in old and int(p) != os.getpid()]
    cpu = open('/proc/stat').readline().split()[1:6]
    print('%.1f s  all: %s | %s' % (time.time() - t, ' '.join(cpu), ' · '.join(rows)), flush=True); last = n
'''


def near():
    """The pretend access point on, and Settings' Wi-Fi page with its network on it."""
    street = pc.run('T=/tmp/street; mkdir -p $T; . /usr/lib/hearth-test/street.sh; street_up', 90)
    check('(a pretend access point)', street[1] == 0, street)


def pick():
    settings_page('wifi')
    time.sleep(12)
    p = pc.find('Hearth Test', tries=6, left=pc.w * 0.25)
    if not check('Settings lists the network', p is not None, pc.words[:600]):
        return None
    pc.click(*p)
    time.sleep(3)
    return p


def pw_box(tries=3):
    """Where the password's box is: by its words, or left of its Connect button (a box that has the typing has a line in its words)."""
    b = pc.find('Password for', tries=tries, left=pc.w * 0.25)
    c = None if b else pc.where('Connect', left=pc.w * 0.4, exact=True)
    n = None if b or c else pc.where('Hearth Test', left=pc.w * 0.25)
    # (its grey words with the typing's line in them, and a greyed Connect, can't always be read: then right under its network. Whether
    # it was there shows in what the typing does, and in the picture.)
    return b or (c and (c[0] - 330, c[1])) or (n and (n[0] + 60, n[1] + 72))


ON_AIR = 'nmcli -t -f DEVICE,STATE device | grep -q "^wlan0:connected"'
ADDRESS = 'ip -4 -o address show wlan0 | grep -q "inet "'


def wifi():
    """The right password the first time, by mouse and typing; then a restart."""
    near()
    if not pick():
        return
    shot('picked')
    b = pw_box(3)
    if not check('it asks for the password', b is not None, pc.words[:600]):
        return
    pc.click(*b)
    pc.type('correct horse')
    time.sleep(0.5)
    shot('typed')
    pc.key('ret')
    check('it joins', pc.until(ON_AIR, 60), pc.run('nmcli -c no device')[0])
    check('and has an address', pc.until(ADDRESS, 20), pc.run('ip -4 -o address')[0])
    time.sleep(4)
    shot('joined')
    check('and Settings says so', pc.shows('Connected to Hearth Test'), pc.words[:600])
    windows_closed()
    pc.key('meta_l-a')
    time.sleep(3)
    shot('quick-settings')
    pc.key('esc')
    pc.run('sync; (sleep 2; reboot) >/dev/null 2>&1 &')
    pc.let_it(20)
    if check('it restarts', pc.listen()) and check('to the login screen', pc.until('ls /run/user/*/hearth-greeter-ready', 150)):
        near()
        time.sleep(3)
        pc.type(PASSWORD)
        pc.key('ret')
        check('and signs in', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 120))
        check('it joins by itself after the restart', pc.until(ON_AIR, 120), pc.run('nmcli -c no device; nmcli -c no -f NAME,TYPE,AUTOCONNECT connection')[0])
        check('with an address', pc.until(ADDRESS, 20), pc.run('ip -4 -o address')[0])
        settings_page('wifi')
        time.sleep(8)
        shot('after-the-restart')


def wifiwrong():
    """A wrong password first, then the right one."""
    near()
    if not pick():
        return
    b = pw_box(3)
    if not check('it asks for the password', b is not None, pc.words[:600]):
        return
    pc.click(*b)
    pc.type('wrong word 1')
    t = time.time()
    pc.key('ret')
    # (NetworkManager tries for a while: until nothing asks it to join any more)
    time.sleep(3)
    pc.until('! pgrep -f "nmcli.*wifi connect"', 90)
    say('it gave up after %d s' % (time.time() - t))
    time.sleep(3)
    shot('wrong')
    say('NetworkManager has now: ' + pc.run('nmcli -c no -f NAME,TYPE connection; nmcli -c no device')[0])
    said = check('it says the password was wrong, in words', pc.shows("password didn't work", 'Type it again', 'wrong password'), pc.words[:700])
    again = pw_box(1)
    if not check('and asks again by itself', again is not None):
        p = pc.where('Hearth Test', left=pc.w * 0.25)
        if p:
            pc.click(*p)
            time.sleep(4)
            shot('picked-again')
            again = pw_box(2)
            check('or when the network is picked again', again is not None, pc.words[:600])
    if again:
        pc.click(*again)
        pc.key('ctrl-a')
        pc.type('correct horse')
        pc.key('ret')
    check('the right password joins it', pc.until(ON_AIR, 75) and pc.until(ADDRESS, 20), pc.run('nmcli -c no device')[0])
    time.sleep(4)
    shot('joined-after-all')
    # ---- the router's password was changed: the saved one is wrong now, the right one is typed
    pc.run("nmcli connection modify 'Hearth Test' wifi-sec.psk 'some old one'; nmcli connection down 'Hearth Test'")
    settings_page('home')
    time.sleep(3)
    if pick():
        time.sleep(45)
        shot('saved-one-is-wrong')
        b = pw_box(2)
        if check('a saved password that is wrong now is asked for', b is not None, pc.words[:600]):
            pc.click(*b)
            pc.key('ctrl-a')
            pc.type('correct horse')
            pc.key('ret')
            check('and the new one joins it', pc.until(ON_AIR, 75) and pc.until(ADDRESS, 20), pc.run('nmcli -c no device; ' + SAVED)[0])
            time.sleep(4)
            shot('saved-one-joined')
    forget()


SAVED = 'nmcli -t -f NAME,TYPE connection | grep wireless'


def forget():
    """Forget, for a saved network nearby that isn't connected, and for one that isn't in reach."""
    pc.run('nmcli connection down "Hearth Test"; nmcli connection add type wifi ifname "*" con-name "Far Away" ssid "Far Away" autoconnect no')
    settings_page('home')
    time.sleep(3)
    settings_page('wifi')
    time.sleep(10)
    shot('forget-both')
    for name in ('Hearth Test', 'Far Away'):
        row = pc.find(name, tries=2, left=pc.w * 0.25)
        b = row and pc.find('Forget', tries=2, left=pc.w * 0.4, top=row[1] - 30, bottom=row[1] + 45)
        if not check('%s can be forgotten' % name, bool(b), pc.words[:600]):
            continue
        pc.click(*b)
        time.sleep(1.5)
        shot('forget-asked-' + name.split()[0])
        # (its buttons aren't always read; the red Forget is a little left of and under the first one, on both pages)
        again = (b[0] - 73, b[1] + 60) if pc.shows("won't join it", 'won’t join it', 'need its password again') else None
        if check('and it asks once more', again is not None and name in pc.run(SAVED)[0], pc.words[:600]):
            pc.click(*again)
            check('%s is gone' % name, pc.until('! { %s | grep -q "%s"; }' % (SAVED, name), 15), pc.run(SAVED)[0])
            time.sleep(4)
            shot('forgotten-' + name.split()[0])


def forgetrust():
    near()
    pc.run('nmcli connection add type wifi ifname "*" con-name "Hearth Test" ssid "Hearth Test" autoconnect no wifi-sec.key-mgmt wpa-psk wifi-sec.psk "some old one"')
    forget()


def forgetqml():
    pc.run('mount --bind /dev/null /bin/hearth-settings-app; pkill -u %s -x quickshell' % ME)
    time.sleep(23)
    pc.until('pgrep -u %s -x quickshell' % ME, 40)
    forgetrust()


def baredit():
    """The bar and dock editor, opened from Settings with the keyboard: it has the keys, and Esc closes it."""
    shown = lambda: '"shown":true' in ipc('bardock state').replace(' ', '')
    settings_page('desktop-layout')
    time.sleep(4)
    ipc('bardock open')
    time.sleep(2)
    shot('open')
    check('the editor opens', shown())
    before = state()
    pc.key('down', 'ret', 'down', 'ret', wait=0.4)
    check('Enter and the arrows change nothing in the window behind it', state() == before)
    pc.key('esc')
    time.sleep(1)
    check('Esc closes it', not shown(), ipc('bardock state')[:200])
    ipc('bardock close')
    p = pc.find('Bar and dock', tries=2, left=pc.w * 0.35)
    if p:
        ipc('bardock say ""')
        time.sleep(2)
        pc.type('ab')
        time.sleep(0.5)
        shot('typed-in-it')
        pc.key('esc')
        time.sleep(0.6)
        first = shown()
        pc.key('esc')
        time.sleep(0.6)
        pc.key('esc')
        time.sleep(1)
        check('and after typing in "Say what you\'d like changed": Esc empties it, leaves it, closes the editor', first and not shown(), ipc('bardock state')[:200])
        shot('closed')


def wifiraw():
    """What nmcli itself says and when, for a wrong and the right password, and NetworkManager's state meanwhile (as root)."""
    near()
    put('/tmp/raw.py', RAW)
    pc.until('nmcli device wifi rescan; sleep 3; nmcli -t -f SSID device wifi list | grep -q "Hearth Test"', 60)
    print('RAW ' + pc.run('python3 -I /tmp/raw.py 2>&1', 150)[0], flush=True)


RAW = r'''import subprocess, threading, time
for pw in ('wrong word 1', 'correct horse'):
    t = time.time(); said = []
    p = subprocess.Popen(['nmcli', '--ask', 'device', 'wifi', 'connect', 'Hearth Test'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    def read():
        for b in iter(lambda: p.stdout.read1(4096), b''): said.append((round(time.time() - t, 1), b))
    threading.Thread(target=read, daemon=True).start()
    p.stdin.write((pw + '\n').encode()); p.stdin.close(); last = ''
    while p.poll() is None and time.time() - t < 45:
        s = subprocess.run("nmcli -t -f TYPE,STATE device | grep ^wifi: ; nmcli -t -f GENERAL.REASON device show wlan0", shell=True, capture_output=True, text=True).stdout.replace('\n', ' ')
        if s != last: print('%5.1f s  %s' % (time.time() - t, s), flush=True); last = s
        time.sleep(0.3)
    print('ended', p.poll()); p.kill(); time.sleep(0.3)
    for x in said[:40]: print('   said at', x[0], repr(x[1])[:300])
    subprocess.run(['nmcli', 'connection', 'delete', 'Hearth Test'])
    time.sleep(8); subprocess.run('nmcli device wifi list --rescan yes >/dev/null', shell=True)
'''


def wifiqml():
    """The same in Mantel's own Settings, which opens where the Rust one isn't."""
    pc.run('mount --bind /dev/null /bin/hearth-settings-app; pkill -u %s -x quickshell' % ME)
    time.sleep(15)
    pc.until('pgrep -u %s -x quickshell' % ME, 40)
    time.sleep(8)
    wifiwrong()


def wifiout():
    """After a wrong password was kept: does a restart clear it, and is there a way out in Settings?"""
    near()
    if not pick():
        return
    b = pw_box(3)
    if not check('it asks for the password', b is not None, pc.words[:600]):
        return
    pc.click(*b)
    pc.type('wrong word 1')
    pc.key('ret')
    time.sleep(3)
    pc.until('! pgrep -f "nmcli.*wifi connect"', 90)
    say('kept after the wrong password: ' + pc.run(SAVED)[0])
    windows_closed()
    pc.run('sync; (sleep 2; reboot) >/dev/null 2>&1 &')
    pc.let_it(20)
    if not check('it restarts', pc.listen()) or not check('to the login screen', pc.until('ls /run/user/*/hearth-greeter-ready', 150)):
        return
    say('kept after a restart: ' + (pc.run(SAVED)[0] or 'nothing'))
    near()
    time.sleep(3)
    pc.type(PASSWORD)
    pc.key('ret')
    check('and signs in', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 120))
    time.sleep(10)
    settings_page('wifi')
    time.sleep(12)
    shot('after-the-restart')
    p = pc.find('Add a hidden network', tries=3, left=pc.w * 0.25)
    if not p:
        return
    pc.click(*p)
    time.sleep(2)
    shot('hidden')
    a, b = pc.find('Network name', tries=2, left=pc.w * 0.25), pc.find('Password (leave', tries=1, left=pc.w * 0.25)
    if check('the hidden network has its two boxes', a and b, pc.words[:600]):
        pc.click(*a)
        pc.key('shift-h')
        pc.type('earth')
        pc.key('spc', 'shift-t')
        pc.type('est')
        pc.click(*b)
        pc.type('correct horse')
        shot('hidden-typed')
        pc.key('ret')
        check('joined by typing its name as a hidden network', pc.until(ON_AIR, 75) and pc.until(ADDRESS, 20), pc.run('nmcli -c no device; ' + SAVED)[0])
        time.sleep(4)
        shot('hidden-joined')


def clip():
    """Pasting from the clipboard list, taken apart."""
    h = 'python3 /usr/share/nimbus/desktop/shell/hearth-clipboard '
    session('printf "first thing copied" | wl-copy; sleep 1; printf "second thing copied" | wl-copy; sleep 1')
    listed = session(h + 'list')[0]
    say('the list: ' + listed[:700])
    by_name('text')
    time.sleep(7)
    pc.key('a', 'b')
    time.sleep(1)
    shot('typed-by-hand')
    for name, cmd in (('wtype-word', 'wtype hello'), ('wtype-ctrl-v', 'wtype -M ctrl -k v -m ctrl'), ('wtype-ctrl-v-text', 'wtype -M ctrl v -m ctrl'), ('hearth-type-ctrl-v', 'HEARTH_TYPE_ROUTE=kwin python3 /usr/share/nimbus/desktop/shell/hearth-type -M ctrl -k v -m ctrl'), ('hand-ctrl-v', None)):
        if cmd:
            say('%s: %s' % (name, session(cmd + '; echo "ended $?"')))
        else:
            pc.key('ctrl-v')
        time.sleep(1.5)
        shot(name)
    try:
        first = [x for x in json.loads(listed.strip().split('\n')[-1]).get('items', []) if 'first' in json.dumps(x)]
    except ValueError:
        first = []
    if first:
        say('the helper pastes: %s' % (session(h + 'paste ' + str(first[0]['id'])),))
        time.sleep(1.5)
        shot('helper-paste')
        say('now to paste: ' + session('timeout 5 wl-paste')[0])
    pc.key('meta_l-v')
    time.sleep(2.5)
    pc.key('down')
    time.sleep(0.5)
    shot('list')
    pc.key('ret')
    time.sleep(3)
    shot('from-the-list')
    say('now to paste: ' + session('timeout 5 wl-paste')[0])
    check('what was picked in the list is in the text', pc.words.lower().replace(' ', '').count('thingcopied') >= 3, pc.words[:400])
    windows_closed()


def speed():
    """How long things take to open when nothing of them is in memory, neither here nor on the machine this PC is pretended on; and
    from power on to the desktop. With the browser's files read first and not (PACK in the environment: how the system is packed)."""
    put('/tmp/open.py', OPEN)
    ff = '/usr/lib/hearth-browser/firefox'
    put('/tmp/read-first.sh', '#!/bin/sh\ncat %s/libxul.so %s/omni.ja %s/browser/omni.ja > /dev/null &\nexec gtk-launch hearth-browser' % (ff, ff, ff))

    def cold():
        pc.run('sync; echo 3 > /proc/sys/vm/drop_caches', 60)
        subprocess.run(['sudo', 'sh', '-c', 'sync; echo 3 > /proc/sys/vm/drop_caches'])

    how = pc.run('dd if=/dev/vda2 bs=1 skip=20 count=2 2>/dev/null | od -An -tu2')[0].strip()
    say('SPEED packed with %s; memory: %s' % ({'4': 'xz', '6': 'zstd'}.get(how, how), pc.run('free -m | sed -n 2p')[0]))
    cold()
    t = time.time()
    pc.run('dd if=/dev/vda2 of=/dev/null bs=1M count=1000', 200)
    say('SPEED the drive: 1000 MB in %.1f s' % (time.time() - t))
    session('hearth-browser about:blank & sleep 25', 60)      # (its profile is made)
    windows_closed()
    for turn in (1, 2, 3):
        for name, cmd in (('Files', 'gtk-launch hearth-files'), ('Settings', 'gtk-launch hearth-settings'), ('browser', 'gtk-launch hearth-browser'), ('browser, read first', 'sh /tmp/read-first.sh')):
            pc.until('! pgrep -f hearth-browser/firefox/firefox', 20)
            pc.run('pkill firefox; sleep 1')
            cold()
            a = tell('open ' + cmd)
            say('SPEED %-20s %s ms' % (name, a.get('ms')))
            time.sleep(3)
            windows_closed()
    log = lambda: open('console-day-speed.log', errors='replace').read()
    for turn in (1, 2):
        n = len(log())
        pc.run('sync; (sleep 2; reboot) >/dev/null 2>&1 &')
        pc.let_it(4)
        while "Hearth's boot loader" not in log()[n:]:
            pc.let_it(0.2)
        subprocess.run(['sudo', 'sh', '-c', 'echo 3 > /proc/sys/vm/drop_caches'])
        t = time.time()
        pc.let_it(8)
        if not check('it restarts', pc.listen()) or not check('to the login screen', pc.until('ls /run/user/*/hearth-greeter-ready', 150, 0.3)):
            return
        say('SPEED boot loader to login screen  %.1f s' % (time.time() - t))
        time.sleep(3)
        pc.type(PASSWORD)
        pc.key('ret')
        t = time.time()
        check('and signs in', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 120, 0.3))
        say('SPEED password to desktop          %.1f s' % (time.time() - t))
        time.sleep(10)


def cold():
    """Why a first start is slow: what's read from the drive and waited for, with different read-ahead."""
    put('/tmp/open.py', OPEN)
    put('/tmp/map.py', "import mmap, os, sys, time\nf = open(sys.argv[1], 'rb'); m = mmap.mmap(f.fileno(), 0, prot=mmap.PROT_READ); t = time.time(); n = len(m); s = 0\nstep = int(sys.argv[2])\nfor i in range(0, n, step): s += m[i]\nprint('%s: %d MB every %d KB: %.2f s' % (os.path.basename(sys.argv[1]), n >> 20, step >> 10, time.time() - t))")

    def drop():
        pc.run('sync; echo 3 > /proc/sys/vm/drop_caches', 60)
        subprocess.run(['sudo', 'sh', '-c', 'sync; echo 3 > /proc/sys/vm/drop_caches'])
    say('COLD the system: ' + pc.run('mount | grep -E " / | /usr" ; cat /sys/block/vda/queue/read_ahead_kb; cat /sys/class/bdi/*/read_ahead_kb | sort | uniq -c; ls -laS /usr/lib/*.so* | head -8; ls -la /usr/libexec/hearth/apps/hearth-settings-app; zcat /proc/config.gz 2>/dev/null | grep SQUASHFS')[0])
    big = pc.run('ls -S /usr/lib/libLLVM*.so* /usr/lib/hearth-browser/firefox/libxul.so 2>/dev/null | head -2')[0].split()
    count = "awk '{print $6/2048}' /sys/block/vda/stat | true; read a b c d e < /sys/block/vda/stat; echo $((c / 2048)) $a; grep pgmajfault /proc/vmstat"
    for ra in (128, 1024, 4096):
        pc.run('for f in /sys/block/vda/queue/read_ahead_kb /sys/class/bdi/*/read_ahead_kb; do echo %d > $f; done' % ra)
        for b in big:
            for step in (4096, 1 << 20):
                drop()
                say('COLD %4d KB ahead, %s' % (ra, pc.run('python3 -I /tmp/map.py %s %d' % (b, step), 200)[0].strip()))
        for name, cmd in (('Settings', 'gtk-launch hearth-settings'), ('Settings', 'gtk-launch hearth-settings'), ('Calculator', 'gtk-launch hearth-calculator'), ('browser', 'gtk-launch hearth-browser')):
            pc.run('pkill firefox; sleep 1')
            drop()
            was = pc.run(count)[0].split()
            a = tell('open ' + cmd)
            now = pc.run(count)[0].split()
            try:
                read = 'read %d MB in %d goes, waited for the drive %d times' % (int(now[0]) - int(was[0]), int(now[1]) - int(was[1]), int(now[3]) - int(was[3]))
            except (ValueError, IndexError):
                read = '%s %s' % (was, now)
            say('COLD %4d KB ahead, %-10s %s ms; %s' % (ra, name, a.get('ms'), read))
            time.sleep(2)
            windows_closed()


def firststart():
    """The real case: the PC is turned on (nothing of it in the memory of the machine under it either), you sign in, wait for the desktop,
    and open one app. A restart for each. And what it waited for: the drive or the processor (/proc/pressure)."""
    session('hearth-browser about:blank & sleep 25', 60)      # (its profile is made)
    windows_closed()
    log = lambda: open('console-day-firststart.log', errors='replace').read()
    for name, cmd in (('browser', 'hearth-browser'),) * 2:
        n = len(log())
        pc.run('sync; (sleep 2; reboot) >/dev/null 2>&1 &')
        pc.let_it(4)
        while "Hearth's boot loader" not in log()[n:]:
            pc.let_it(0.2)
        subprocess.run(['sudo', 'sh', '-c', 'echo 3 > /proc/sys/vm/drop_caches'])
        pc.let_it(8)
        if not check('it restarts', pc.listen()) or not check('to the login screen', pc.until('ls /run/user/*/hearth-greeter-ready', 150)):
            return
        time.sleep(3)
        pc.type(PASSWORD)
        pc.key('ret')
        check('and signs in', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 120))
        time.sleep(15)
        put('/tmp/open.py', OPEN)
        psi = "for x in io cpu memory; do echo $x $(sed -n '/some/s/.*total=//p' /proc/pressure/$x 2>/dev/null); done; read a b c d < /sys/block/vda/stat; echo MB $((c / 2048)); free -m | sed -n 2p"
        was = pc.run(psi)[0]
        if name == 'browser':
            put('/tmp/watch.py', WATCH.replace('time.sleep(0.5)', 'time.sleep(0.25)'))
            session('python3 -I /tmp/watch.py > /tmp/watch.txt 2>&1 &')
        a = tell('open gtk-launch ' + cmd)
        say('FIRST %-10s %s ms after signing in | before: %s | after: %s' % (name, a.get('ms'), ' '.join(was.split()), ' '.join(pc.run(psi)[0].split())))
        time.sleep(3)
        shot('first-' + name)
        if name == 'browser':
            print(session('pkill -u %s -f /tmp/watc[h].py; sleep 0.3; cut -c1-1500 /tmp/watch.txt | head -60; tail -20 /tmp/app.log' % ME)[0], flush=True)


def idle():
    """Only the desktop, nothing open, ten minutes: what each program used of one processor core, how often it woke, how many programs were
    started, and what the machine itself spent (its own interruptions, and the time the machine under it took away: steal)."""
    windows_closed()
    put('/tmp/idle.py', IDLE)
    pc.run('(sleep 90; exec python3 -I /tmp/idle.py 600) > /tmp/idle.txt 2>&1 &')
    for _ in range(12):
        time.sleep(62)
    time.sleep(5)
    print('IDLE ' + pc.run('cat /tmp/idle.txt')[0], flush=True)
    pc.key('shift')          # (the screen turned itself off after ten minutes)
    time.sleep(4)
    shot('left-alone')


IDLE = r'''import os, sys, time
def procs():
    r = {}
    for p in filter(str.isdigit, os.listdir('/proc')):
        try:
            s = open('/proc/%s/stat' % p).read(); f = s[s.rindex(')') + 2:].split(); c = open('/proc/%s/cmdline' % p).read().replace(chr(0), ' ').strip() or '[' + s[s.index('(') + 1:s.rindex(')')] + ']'
            w = 0
            for t in os.listdir('/proc/%s/task' % p):
                w += sum(int(l.split()[1]) for l in open('/proc/%s/task/%s/status' % (p, t)) if 'ctxt_switches' in l)
            r[p] = (c[:110], int(f[11]) + int(f[12]), w)
        except (OSError, ValueError): pass
    return r
def stat():
    t = open('/proc/stat').read().split('\n'); return [int(x) for x in t[0].split()[1:9]], next(int(l.split()[1]) for l in t if l.startswith('processes ')), next(int(l.split()[1]) for l in t if l.startswith('intr '))
T = int(sys.argv[1]); a, x = procs(), stat(); t = time.time(); new = {}
# (once a second, only the list of numbers: which programs came and went in between)
seen = set(a)
while time.time() - t < T:
    time.sleep(1)
    for p in filter(str.isdigit, os.listdir('/proc')):
        if p not in seen:
            seen.add(p)
            try: c = open('/proc/%s/cmdline' % p).read().replace(chr(0), ' ').strip()[:90]
            except OSError: c = '?'
            new[c] = new.get(c, 0) + 1
y, b = stat(), procs(); T = time.time() - t; n = os.cpu_count()
d = [j - i for i, j in zip(x[0], y[0])]
print('%d s, %d cores. Of ONE core: ' % (T, n) + ', '.join('%s %.2f%%' % (k, v / T) for k, v in zip('user nice system idle iowait irq softirq steal'.split(), d) if k not in ('idle', 'iowait')))
own = [p for p in b if '/tmp/idle.py' in b[p][0]]
busy = sum(d) - d[3] - d[4]
print('all of it: %.2f%% of one core, %.2f%% of the PC; without steal %.2f%% of the PC. This measuring itself: %.2f%% of one core. %d programs started, %.0f interruptions a second' % (busy / T, busy / T / n, (busy - d[7]) / T / n, sum(b[p][1] - (a[p][1] if p in a else 0) for p in own) / T, y[1] - x[1], (y[2] - x[2]) / T))
rows = sorted(((b[p][1] - a[p][1], b[p][2] - a[p][2], b[p][0]) for p in b if p in a), key=lambda r: (-r[0], -r[1]))
print('programs together: %.2f%% of one core' % (sum(r[0] for r in rows) / T))
for r in rows[:14]: print('  %5.2f%%  %6.1f wakes/s  %s' % (r[0] / T, r[1] / T, r[2]))
print('woke most:')
for r in sorted(rows, key=lambda r: -r[1])[:14]: print('  %6.1f wakes/s  %5.2f%%  %s' % (r[1] / T, r[0] / T, r[2]))
print('came and went:', '; '.join('%dx %s' % (v, k) for k, v in sorted(new.items(), key=lambda q: -q[1])[:15]))
'''


def packed():
    """The browser from the same drive, packed as a real PC's system is (xz), packed with zstd, and not packed at all (as on Debian)."""
    put('/tmp/open.py', OPEN)
    ff, cold = '/usr/lib/hearth-browser/firefox', 'sync; echo 3 > /proc/sys/vm/drop_caches'
    say('this system is packed with (1 gzip, 4 xz, 5 lz4, 6 zstd): ' + pc.run('for d in /dev/vda2 /dev/vda3; do dd if=$d bs=1 skip=20 count=2 2>/dev/null | od -An -tu2; done; nproc; cat /sys/block/vda/queue/read_ahead_kb')[0])
    say(pc.run('mkdir -p /run/xz /run/zstd; for n in "b xz" "c zstd"; do set -- $n; mount -t squashfs -o ro /dev/vd$1 /run/$2; done; ls /run/xz | head -3; cp -a %s /data/ff-plain 2>/dev/null || cp -a %s /home/ff-plain; ls -d /data/ff-plain /home/ff-plain 2>/dev/null' % (ff, ff), 200)[0])
    plain = pc.run('ls -d /data/ff-plain /home/ff-plain 2>/dev/null | head -1')[0].strip()
    say('the drive itself: ' + pc.run(cold + '; dd if=/dev/vdb of=/dev/null bs=1M 2>&1 | tail -1; ' + cold + '; dd if=/dev/vdc of=/dev/null bs=1M 2>&1 | tail -1', 120)[0])
    for name, at in (('xz', '/run/xz'), ('zstd', '/run/zstd'), ('plain', plain), ('the system', ff)):
        t = pc.run(cold + '; time cat $(find %s -type f) > /dev/null' % at, 200)[0]
        say('READ %-10s %s' % (name, ' '.join(t.split())))
    session('hearth-browser about:blank & sleep 15', 60)      # (the profile is made, and the libraries it needs have been used once)
    windows_closed()
    for turn in (1, 2):
        for name, at in (('xz', '/run/xz'), ('zstd', '/run/zstd'), ('plain', plain), ('the system', ff)):
            pc.until('! pgrep -f hearth-browser/firefox/firefox', 20)
            pc.run('pkill firefox; sleep 1; ' + cold, 60)
            a = tell('open env HEARTH_FIREFOX_DIR=%s hearth-browser' % at)
            say('START %-10s %s ms' % (name, a.get('ms')))
            time.sleep(2)
            windows_closed()


def unheard():
    """Restarted while nobody reads the second serial line: hearth-boot once stopped in a loop of panics there."""
    log = lambda: open('console-day-unheard.log', errors='replace').read()
    n = len(log())
    pc.run('sync; (sleep 2; reboot) &')
    # As it was when it stopped (ci/scratch-everyday-hands-full): nobody reads for 15 seconds, then words are typed into the line while the
    # start program may still be at it. Only not reading didn't stop it (run 51950864229, three times out of three).
    time.sleep(15)
    say('the shell answers again: %s' % pc.listen())
    end = time.time() + 60
    while time.time() < end and '[hearth-init]' not in log()[n:]:
        time.sleep(2)
    t = log()[n:]
    check('it starts again with a serial line nobody reads at first', '[hearth-init]' in t and 'PANIC' not in t, t[-1500:])


def rows():
    """Settings' rows by the keyboard and by a controller: the outline is there, and Enter / A does what a click does."""
    dev = pc.run("for d in /dev/vd?; do head -c 4 $d | grep -q ELF && echo $d; done")[0].strip()
    pc.run('cp %s /run/hands && chmod 755 /run/hands; mkfifo /run/pad.in; { /run/hands pad < /run/pad.in > /run/pad.out 2>&1 & }; exec 9> /run/pad.in; sleep 3' % dev)
    for page in ('wifi', 'bluetooth', 'keyboard', 'printers', 'appearance', 'signin', 'online-accounts', 'hs-overview', 'browser', 'steam'):
        settings_page(page)
        time.sleep(5)
        seen = {}
        for how in ('keys', 'controller'):
            # (Down is in the list on the left first; Enter, or A, goes into the page)
            if how == 'keys':
                pc.key('ret')
            else:
                pc.run('echo a 90 >&9')
            time.sleep(0.8)
            for n in range(3):
                if how == 'keys':
                    pc.key('down')
                else:
                    pc.run('echo down 90 >&9')
                    time.sleep(0.5)
            time.sleep(0.6)
            shot('row-%s-%s' % (page, how))
            seen[how] = pc.words
            if how == 'keys':
                pc.key('ret')
                time.sleep(2)
                shot('row-%s-entered' % page)
                settings_page(page)
                time.sleep(3)
        windows_closed()


def doubles():
    """The same files, by a double click in Hearth Files, as a person opens them."""
    put('/tmp/make.sh', MAKE)
    session('sh /tmp/make.sh', 200)
    files = [x for x in session('ls ~/Documents/kinds')[0].split() if '.' in x]
    nothing = []
    for f in files:
        ipc('files open %s/Documents/kinds' % HOME)
        time.sleep(5)
        if f == files[0]:
            shot('in-files')
        had = [(w['appId'], w['title']) for w in windows()]      # (an id is only a place in the list)
        p = pc.find(f, tries=1, left=pc.w * 0.28) or pc.find(f.split('.')[0], tries=2, left=pc.w * 0.28)
        if not p:
            note('%s could not be read on the picture, so it was not tried' % f)
            nothing.append(f + ' (not found on the picture)')
            continue
        pc.point(p[0], p[1] - 40)
        t = time.time()
        for _ in (1, 2):
            pc.button(True)
            pc.button(False)
        new, f_seen = [], set()
        while time.time() - t < 14 and not new:
            new = [w for w in windows() if (w['appId'], w['title']) not in had]
            if not new and time.time() - t > 4 and 'asked' not in f_seen:
                f_seen.add('asked')
                shot(f.replace('.', '-') + '-after-4-s')
                if pc.shows(*ASKS):
                    new = [{'appId': 'files', 'title': 'a question in Files'}]
        took = time.time() - t
        time.sleep(3)
        shot(f.replace('.', '-'))
        say('DOUBLE %-14s %s %s' % (f, '%.1f s' % took if new else 'no window', [(w['appId'], w['title']) for w in new]))
        if not new:
            nothing.append('%s: %s' % (f, pc.words[:160]))
        for _ in range(4):
            if not windows():
                break
            pc.key('alt-f4')
            time.sleep(1)
        pc.key('esc')
        if windows():
            session('pkill -KILL -f "^/usr/libexec/hearth/apps/|^/usr/bin/hearth-|^/bin/hearth-|firefox" -u 1000; true')
            time.sleep(2)
    check('a double click in Files opens each kind in a window (or see the picture for what it says)', not nothing, ' || '.join(nothing))


# ================================================================ settings
SAFE = ('notifications sounds sound power power-profiles clipboard search mouse keyboard accessibility appearance glass bar-dock desktop-layout windows fonts look-more datetime region spellcheck '
        'recent-files controller usb-devices drives startup privacy gameperf kde-trash wallpaper-more memory boot devices autostart login-screen').split()


def pages():
    t = open(os.path.join(REPO, 'hosts/hearth-ui/apps/settings/src/pages_list.rs')).read()
    return re.findall(r'Page \{ id: "([^"]+)", cat: "[^"]+", label: "([^"]+)"', t)


def state():
    """Every setting there is, as files say it."""
    t = session('for f in ~/.local/share/nimbus/desktop.json ~/.config/hearth/*.json ~/.config/hearth/*.conf ~/.config/nimbus/*; do [ -f "$f" ] && echo "== $f" && cat "$f"; done; echo "== gsettings"; gsettings list-recursively | grep -E "org.gnome.desktop.(interface|sound|privacy|input|a11y)"', 60)[0]
    out = {}
    for part in t.split('\n== ' if '\n== ' in t else '== '):
        name, _, body = part.partition('\n')
        try:
            d = json.loads(body)
        except ValueError:
            d = dict(enumerate(body.split('\n')))
        for k, v in (d.items() if isinstance(d, dict) else [('', d)]):
            out['%s · %s' % (name.replace('== ', ''), k)] = v
    return out


def settings():
    bad = []
    everything = pages()
    say('%d pages' % len(everything))
    half = os.environ.get('PAGES')      # A:B of them
    if half:
        a, b = half.split(':')
        everything = everything[int(a):int(b)]
    for n, (page, label) in enumerate(everything):
        pc.point(pc.w / 2 + n % 7, pc.h - 4)
        settings_page(page)
        time.sleep(3.5)
        shot('page-' + page)
        raw = re.search(r'.{0,60}(Errno|Traceback|No such file|Error:|undefined|\bnull\b|\bNaN\b|command not found|not provided|exit code).{0,80}', pc.words)
        if raw:
            bad.append('%s: %s' % (page, raw[0]))
        if len(pc.words) < 60:
            bad.append(page + ': nothing on it')
        if pgrep('hearth-settings-app') == 0:
            bad.append(page + ': Settings is gone')
    windows_closed()
    check('no page says something a person can\'t read, or nothing', not bad, ' || '.join(bad))


def pgrep(what):
    return len(pc.run('pgrep -u %s -f %s' % (ME, what))[0].split())


def changes():
    """The first control of each page used with the keyboard alone, then signed out: still so?"""
    start, used = state(), 0
    for page in SAFE:
        before = state()
        ipc('settings page ' + page)
        time.sleep(3)
        # (Down is in the list on the left; Enter goes into the page, onto its first control; Enter again uses that one, or Right does)
        pc.key('down', 'ret', wait=0.5)
        time.sleep(0.5)
        pc.key('ret')
        time.sleep(1.2)
        if state() == before:
            pc.key('right', wait=0.5)
            pc.key('ret')
            time.sleep(1.2)
        shot('used-' + page)
        after = state()
        d = ['%s: %s → %s' % (k.split('/')[-1], json.dumps(before.get(k))[:60], json.dumps(after.get(k))[:60]) for k in after if after.get(k) != before.get(k)]
        say('CHANGED on %s: %s' % (page, ' ; '.join(d)[:500] or 'nothing'))
        used += bool(d)
        pc.key('esc')
        if page == 'accessibility':
            pc.key('meta_l-esc')         # (its first setting is the magnifier)
        if page == 'desktop-layout':
            pc.key('esc')                # (the first one left "Say what you'd like changed", where the typing is)
            time.sleep(1)
            check('Esc closes the bar and dock editor opened from Settings', '"shown":true' not in ipc('bardock state').replace(' ', ''), ipc('bardock state')[:300])
            ipc('bardock close')
        if pc.run('pgrep -u %s -f "hearth-browser|firefox"' % ME)[1] == 0:
            pc.run('pkill -u %s -f firefox' % ME)
    windows_closed()
    time.sleep(3)
    check('the keyboard alone changes a setting on most pages', used > len(SAFE) * 0.5, used)
    mine = state()
    say('%d settings differ from a new account\'s' % sum(1 for k in mine if mine[k] != start.get(k)))
    settings_page('changes')
    time.sleep(5)
    shot('all-changes')
    windows_closed()
    if log_out_and_in():
        then = state()
        lost = ['%s: %s → %s' % (k, json.dumps(mine[k])[:80], json.dumps(then.get(k))[:80]) for k in mine if then.get(k) != mine[k]]
        check('signed out and in, every setting is as it was left', not lost, ' || '.join(lost)[:3000])


# ================================================================ hands
def hands():
    dev = pc.run("for d in /dev/vd?; do head -c 4 $d | grep -q ELF && echo $d; done")[0].strip()
    t = pc.run('cp %s /run/hands && chmod 755 /run/hands; for h in touch pad; do mkfifo /run/$h.in; done; '
               '{ /run/hands touch < /run/touch.in > /run/touch.out 2>&1 & }; exec 8> /run/touch.in; { /run/hands pad < /run/pad.in > /run/pad.out 2>&1 & }; exec 9> /run/pad.in; sleep 3; cat /run/*.out' % dev)[0]
    if not check('a pretend touch screen and controller are plugged in', t.count('ready') == 2, t):
        return
    time.sleep(3)
    shot('plugged-in')

    def tap(x, y, ms=80, x2=None, y2=None):
        k = lambda v, m: int(v * 32767 / m)
        pc.run('echo %d %d %d %s >&8' % (k(x, pc.w), k(y, pc.h), ms, '' if x2 is None else '%d %d' % (k(x2, pc.w), k(y2, pc.h))))
        time.sleep(0.4 + ms / 1000)

    def touch_word(words, **part):
        p = pc.find(words, **part)
        if p:
            tap(*p)
        return bool(p)

    def pad(*buttons, ms=90, wait=0.35):
        for b in buttons:
            pc.run('echo %s %d >&9' % (b, ms))
            time.sleep(wait + ms / 1000)

    # ---- a finger
    tap(pc.w * 0.5, pc.h * 0.4, 1200)
    time.sleep(1.5)
    shot('touch-held-on-the-desktop')
    pc.key('esc')
    for name, a in (('from-bottom', (0.5, 0.999, 0.5, 0.6)), ('from-left', (0.001, 0.5, 0.35, 0.5)), ('from-right', (0.999, 0.5, 0.65, 0.5)), ('from-top', (0.5, 0.001, 0.5, 0.4))):
        tap(pc.w * a[0], pc.h * a[1], 300, pc.w * a[2], pc.h * a[3])
        time.sleep(2)
        shot('touch-' + name)
        pc.key('esc', 'esc')
        ipc('launcher close')
        time.sleep(1)
    session('sh $NIMBUS_SHARE/desktop/open.sh files')
    time.sleep(7)
    if check('a finger opens a folder in Files', touch_word('Documents', left=pc.w * 0.2) and True):
        time.sleep(2)
    shot('touch-files')
    windows_closed()
    settings_page('home')
    time.sleep(6)
    check('a finger opens a page of Settings', touch_word('Personalization', right=pc.w * 0.4))
    time.sleep(2.5)
    shot('touch-settings')
    tap(pc.w * 0.6, pc.h * 0.75, 400, pc.w * 0.6, pc.h * 0.3)
    time.sleep(1.5)
    shot('touch-settings-slid')
    if touch_word('Find a setting'):
        time.sleep(3)
        shot('touch-keyboard')
        check('the on-screen keyboard comes for a text box', '"open":true' in ipc('keyboard state').replace(' ', '') or pc.shows('qwert'), ipc('keyboard state')[:300])
    windows_closed()
    ipc('keyboard close')

    # ---- a controller
    pad('a')
    time.sleep(2)
    shot('pad-first')
    pad('menu')
    time.sleep(2)
    shot('pad-menu-button')
    pad('b', 'b')
    pad('view')
    time.sleep(2)
    shot('pad-view-button')
    pad('b', 'b')
    settings_page('home')
    time.sleep(6)
    pad('down', 'down')
    time.sleep(1)
    shot('pad-settings')
    pad('a')
    time.sleep(1.5)
    shot('pad-settings-a')
    pad('rb')
    time.sleep(1.5)
    shot('pad-settings-rb')
    pad('down', 'down', 'down', 'right', 'a')
    time.sleep(1.5)
    shot('pad-settings-down')
    windows_closed()
    ipc('launcher open')
    time.sleep(2)
    pad('down', 'right')
    time.sleep(1)
    shot('pad-app-menu')
    pad('a')
    time.sleep(6)
    shot('pad-app-opened')
    check('a controller opens an app from the menu', bool(windows()), pc.words[:300])
    windows_closed()
    for word in ('files', 'store', 'task-manager', 'text'):
        session('sh $NIMBUS_SHARE/desktop/open.sh %s' % word if word == 'files' else 'gtk-launch hearth-' + word)
        time.sleep(8)
        pad('down', 'down', 'right')
        shot('pad-in-' + word)
        pad('b')
        windows_closed()


# ================================================================ full
def full():
    session('mkdir -p ~/Documents; printf "keep me" > ~/Documents/keep.txt')
    before = state()
    say('room before: ' + pc.run('df -h /data | tail -1')[0])
    pc.run('chown %s /home/%s; su -s /bin/sh -c "head -c 100G /dev/zero > ~/Videos/big.bin" %s; sync' % (ME, ME, ME), 400)
    say('room now: ' + pc.run('df -B1 /data | tail -1')[0])
    time.sleep(40)
    shot('full')
    settings_page('storage')
    time.sleep(8)
    shot('full-storage')
    windows_closed()
    # ---- things people do then
    by_name('text')
    time.sleep(7)
    pc.type('no room for this')
    pc.key('ctrl-s')
    time.sleep(4)
    pc.key('ctrl-a')
    pc.type('norm.txt')
    pc.key('ret')
    time.sleep(3)
    shot('full-saving')
    left = session('ls -la ~/Documents ~/norm.txt; cat ~/Documents/norm.txt | wc -c')[0]
    say('saved on a full drive: ' + left.replace('\n', ' | '))
    windows_closed()
    pc.key('esc', 'ret')
    ipc('settings set mode light')
    time.sleep(3)
    changed = state()
    say('a setting changed on a full drive: ' + str([k for k, v in changed.items() if before.get(k) != v])[:600])
    session('gtk-launch hearth-files')
    time.sleep(8)
    shot('full-files')
    windows_closed()
    if log_out_and_in(name='full-signed-in'):
        check('it says the drive is nearly full, and what to do', pc.shows('nearly full') and pc.find('Free up space', tries=2) is not None, pc.words[:500])
        pc.key('esc')
        time.sleep(2)
        asked = pc.shows('Free up space')
        time.sleep(100)
        shot('full-later')
        check('once: the question is not there again two minutes later (its notice may stay)', not asked and not pc.shows('Free up space'), pc.words[:300])
        then = state()
        lost = ['%s: %s → %s' % (k, json.dumps(v)[:60], json.dumps(then.get(k))[:60]) for k, v in changed.items() if then.get(k) != v]
        check('a full drive loses no setting', not lost, ' || '.join(lost)[:2500])
    check('nor a file', 'keep me' in session('cat ~/Documents/keep.txt')[0])
    # ---- restarted while it's full
    pc.run('sync; (sleep 2; reboot) &')
    pc.let_it(17)
    if check('a full PC starts again', pc.listen()) and check('to the login screen', pc.until('ls /run/user/*/hearth-greeter-ready', 150), pc.run('df -h; tail -20 /run/log/login.log')[0]):
        time.sleep(4)
        shot('full-restarted')
        pc.type(PASSWORD)
        pc.key('ret')
        check('and signs in', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 120), pc.run('tail -5 /run/log/greeter.log')[0])
        time.sleep(15)
        shot('full-desktop')
        pc.take_mouse()
        session('rm ~/Videos/big.bin')
        time.sleep(3)
        ipc('settings set mode dark')
        time.sleep(4)
        check('with room again, settings are saved again', '"mode": "dark"' in session('cat ~/.local/share/nimbus/desktop.json')[0].replace('":"', '": "'), session('cat ~/.local/share/nimbus/desktop.json; cat ~/.local/state/nimbus/settings-events.log')[0][:500])
        shot('room-again')


# ================================================================ web
def web():
    here = 'http://10.0.2.2:8900/'
    title = lambda: ' '.join(w['title'] for w in windows())

    def go(url, wait=8):
        pc.key('ctrl-l', wait=0.4)
        for c in url:
            pc.key({'.': 'dot', '/': 'slash', ':': 'shift-semicolon', '-': 'minus', '?': 'shift-slash', '=': 'equal'}.get(c, c), wait=0.06)
        pc.key('ret')
        time.sleep(wait)

    by_name('browser')
    time.sleep(12)
    shot('browser')
    go(here + 'media.html', 14)
    shot('media')
    t = title()
    say('the page says: ' + t)
    for kind in ('mp4', 'webm', 'mp3'):
        check('the browser plays %s' % kind, kind + ':plays' in t, t)
    go('https://www.wikipedia.org', 12)
    shot('wikipedia')
    go('https://www.youtube.com', 15)
    shot('youtube')
    # ---- a download that takes half a minute, with the cable pulled in the middle
    go(here + 'slow.bin', 5)
    shot('downloading')
    links = re.findall(r'(\S+): index=0,type=nic', pc.monitor('info network', 0.4)) or ['virtio-net-pci.0']
    say('partly there: ' + session('ls -la ~/Downloads')[0].replace('\n', ' | '))
    for n in links:
        pc.qmp('set_link', name=n, up=False)
    time.sleep(20)
    shot('cable-out-downloading')
    go('https://example.com', 6)
    shot('cable-out-page')
    session('gtk-launch hearth-store')
    time.sleep(12)
    shot('cable-out-store')
    pc.key('alt-f4')
    for n in links:
        pc.qmp('set_link', name=n, up=True)
    check('the cable back in, it\'s connected again', pc.until('nmcli --colors no -t -f STATE general | grep -qx connected', 40))
    go('https://example.com', 10)
    shot('cable-back-page')
    go(here + 'quick.zip', 6)
    shot('downloaded')
    got = session('cd ~/Downloads && ls -la && sha256sum *.zip')[0]
    check('a download is in Downloads, whole', open('web.sha').read().split()[0] in got, got)
    windows_closed()
    pc.key('ret')
    time.sleep(1)


# ================================================================ store
def store():
    session('gtk-launch hearth-store')
    time.sleep(15)
    shot('front')
    for word in ('Updates', 'Installed', 'Library', 'Games', 'Apps', 'Settings', 'Featured'):
        p = pc.where(word, right=pc.w * 0.35, exact=True) or pc.where(word, bottom=pc.h * 0.2, exact=True)
        if p:
            pc.click(*p)
            time.sleep(7)
            shot('page-' + word.lower())
            say('STORE %s: %s' % (word, pc.words[:900]))
            pc.see('pages/list')
        else:
            say('STORE has no "%s"' % word)
    say('system parts: ' + pc.run('hearth-update status --json; hearth-update updates')[0][:1500].replace('\n', ' | '))
    windows_closed()


# ================================================================ crash
def crash():
    session('gtk-launch hearth-text')
    time.sleep(7)
    pc.type('words not saved yet')
    time.sleep(3)
    pc.run('pkill -ABRT -u %s -f "hearth-text"' % ME)
    time.sleep(5)
    shot('app-crashed')
    check('an app that crashed is said to have', pc.shows('stopped working', 'closed by itself'), pc.words[:400])
    t = session('python3 /usr/share/nimbus/desktop/shell/hearth_reliability.py summary; journalctl -o json --since=@1 MESSAGE_ID=fc2e22bc6ee647b6b90729ab34a250b1; cat /proc/sys/kernel/core_pattern')[0]
    check('and Reliability history has it', 'closed unexpectedly' in t, t[-900:])
    pc.key('esc')
    session('gtk-launch hearth-text')
    time.sleep(8)
    shot('app-opened-again')
    windows_closed()
    session('gtk-launch hearth-text; sleep 1; gtk-launch hearth-calculator')
    time.sleep(8)
    old = pc.run('pgrep -u %s -x quickshell' % ME)[0].split()
    pc.run('pkill -SEGV -u %s -x quickshell' % ME)
    time.sleep(2)
    shot('mantel-crashed')
    back = pc.until('p=$(pgrep -u %s -x quickshell | head -1); [ -n "$p" ] && [ "$p" != "%s" ]' % (ME, (old or [''])[0]), 40)
    check('Mantel comes back by itself', back, pc.run('tail -20 %s/.local/share/nimbus/session.log' % HOME)[0])
    time.sleep(10)
    shot('mantel-back')
    check('and the windows are still there', len(windows()) >= 2, [w['title'] for w in windows()])
    pc.key('meta_l')
    time.sleep(2)
    shot('menu-after')
    pc.key('esc')
    pc.run('pkill -SEGV -u %s -x firebox' % ME)
    time.sleep(3)
    shot('window-manager-crashed')
    ok = pc.until('ls /run/user/*/hearth-greeter-ready || { p=$(pgrep -u %s -x quickshell | head -1); [ -n "$p" ]; }' % ME, 90)
    time.sleep(15)
    shot('after-window-manager')
    check('the window manager gone: a desktop or the login screen comes back', ok and pc.shows('Chris', 'Password', 'Files', 'Hearth'), pc.words[:400])
    say(pc.run('ps -u %s -o comm= | sort | uniq -c | tr "\\n" " "; tail -25 %s/.local/share/nimbus/session.log; ls -la /var/lib/hearth/crashes %s/.local/state/hearth/crashes' % (ME, HOME, HOME))[0][-3000:])
    # ---- a program that eats all the memory
    if pc.run('[ -e /run/user/1000/hearth-shell-up ]')[1] == 0 and pc.run('pgrep -u %s -x quickshell' % ME)[1] == 0:
        session("systemd-run --user --quiet python3 -c 'b=[]\nwhile True: b.append(bytearray(64<<20))'")
        time.sleep(40)
        shot('memory-eaten')
        check('a program that eats all the memory doesn\'t take the desktop with it', pc.run('pgrep -u %s -x quickshell && pgrep -u %s "firebox|labwc"' % (ME, ME))[1] == 0, pc.run('dmesg | tail -10')[0])
        say(pc.run('dmesg | grep -iE "out of memory|oom" | tail -4; free -m; tail -5 /run/log/*oom*')[0][-1500:])


# ================================================================ rest
def rest():
    hours = float(os.environ.get('REST_HOURS', '3'))
    pc.run("cat > /tmp/rest.py <<'HEARTH-END'\n%s\nHEARTH-END" % r'''
import os, time
def procs():
    r = {}
    for p in filter(str.isdigit, os.listdir('/proc')):
        try:
            s = open(f'/proc/{p}/stat').read(); f = s[s.rindex(')') + 2:].split(); c = open(f'/proc/{p}/cmdline').read().replace('\0', ' ').strip()
            if c: r[p] = (c[:70], (int(f[11]) + int(f[12])) / os.sysconf('SC_CLK_TCK'), next((int(l.split()[1]) for l in open(f'/proc/{p}/smaps_rollup') if l.startswith('Pss:')), 0) // 1024, len(os.listdir(f'/proc/{p}/fd')))
        except (OSError, StopIteration): pass
    return r
a = procs(); x = open('/proc/stat').readline().split()[1:9]; time.sleep(60); b = procs(); y = open('/proc/stat').readline().split()[1:9]
d = [int(j) - int(i) for i, j in zip(x, y)]
m = {l.split(':')[0]: int(l.split()[1]) // 1024 for l in open('/proc/meminfo')}
print('USED %d BUSY %.1f PROGRAMS %d' % (m['MemTotal'] - m['MemAvailable'], (sum(d) - d[3] - d[4]) / os.sysconf('SC_CLK_TCK') / 60 * 100, len(b)))
for p, r in sorted(b.items(), key=lambda v: -v[1][2])[:12]: print('  %4d MB %4d files %5.1f%% %s' % (r[2], r[3], (r[1] - a[p][1]) / 0.6 if p in a else 0, r[0]))
print('  busiest: ' + '; '.join('%.1f%% %s' % ((b[p][1] - a[p][1]) / 0.6, b[p][0]) for p in sorted((q for q in b if q in a), key=lambda q: a[q][1] - b[q][1])[:4]))
''')
    for a in ('files', 'text', 'settings'):
        session('gtk-launch hearth-' + a)
        time.sleep(5)
    shot('left-alone')
    rows, end = [], time.time() + hours * 3600
    while time.time() < end:
        t = pc.run('python3 /tmp/rest.py', 120)[0]
        m = re.search(r'USED (\d+) BUSY ([\d.]+)', t)
        if m:
            rows.append((int(m[1]), float(m[2])))
        say('REST ' + t)
        time.sleep(540)
    pc.key('shift')
    time.sleep(5)
    shot('hours-later')
    say('memory: ' + ' '.join(str(r[0]) for r in rows) + ' MB; busy: ' + ' '.join('%.0f' % r[1] for r in rows) + ' %')
    if len(rows) > 4:
        early, late = rows[2][0], rows[-1][0]
        check('memory stays flat over %.1f hours' % hours, late < early + 80, (early, late))
        check('and the processor idle', max(r[1] for r in rows[2:]) < 8, [r[1] for r in rows])
    if '"locked":true' in ipc('lock state').replace(' ', ''):
        pc.type(PASSWORD)
        pc.key('ret')
        time.sleep(4)
    shot('hours-later-desktop')
    logs = pc.run('du -sh /run/log /data/system/log %s/.local/share/nimbus %s/.local/state 2>/dev/null; ls -laS /run/log | head -6' % (HOME, HOME))[0]
    say('logs: ' + logs)


if __name__ == '__main__':
    PARTS = {'first': first, 'apps': apps, 'kinds': kinds, 'doubles': doubles, 'settings': settings, 'changes': changes, 'hands': hands, 'full': full, 'web': web, 'store': store, 'crash': crash, 'rest': rest, 'browser': browser, 'unheard': unheard, 'basics': basics, 'packed': packed, 'idle': idle, 'speed': speed, 'cold': cold, 'firststart': firststart, 'clip': clip, 'wifi': wifi, 'wifiwrong': wifiwrong, 'wifiqml': wifiqml, 'wifiraw': wifiraw, 'baredit': baredit, 'forgetrust': forgetrust, 'forgetqml': forgetqml, 'wifiout': wifiout, 'rows': rows}
    if day.PART == 'first':
        begin = day.begin
        day.begin = lambda: begin(slowly=True)
    day.go(PARTS)

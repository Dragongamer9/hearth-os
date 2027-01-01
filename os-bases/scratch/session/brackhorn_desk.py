"""Brackhorn Desktop in the finished system, in a virtual PC: signed in to, and used with keys and a mouse (tests.d/31-brackhorn-desktop.sh): the menu,
files, settings, locking, pictures of the screen, another size and resolution (going back by itself), a second screen, and how busy it is at rest.
   brackhorn_desk.py OUT soft|card"""
import json, os, socket, struct, subprocess, sys, time
OUT, HOW = sys.argv[1:3]
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE + '/../qt')
from hand import Hand, check, fails, say
os.environ['PC_SIZE'] = '1920x1080'
# The graphics card without 3D has a second plug; what's in it is told through QEMU's VNC server for it.
real = subprocess.Popen
class Popen(real):
    def __init__(self, a, *k, **kw):
        if a and a[0] == 'qemu-system-x86_64' and HOW == 'soft':
            a = [w + ',id=gpu0,max_outputs=2' if w.startswith('virtio-gpu-pci') else w for w in a] + ['-vnc', '127.0.0.1:7,display=gpu0,head=1']
        super().__init__(a, *k, **kw)
subprocess.Popen = Popen
class Second:
    def __init__(self):
        s = self.s = socket.create_connection(('127.0.0.1', 5907), 10)
        s.recv(12); s.sendall(b'RFB 003.008\n'); n = s.recv(1)[0]; s.recv(n); s.sendall(b'\1'); s.recv(4); s.sendall(b'\1')
        time.sleep(0.5); s.recv(4096); s.sendall(struct.pack('>BBHii', 2, 0, 2, 0, -308)); time.sleep(1)
    def size(self, w, h): self.s.sendall(struct.pack('>BBHHBBIHHHHI', 251, 0, w, h, 1, 0, 0, 0, 0, w, h, 0))
subprocess.run('rm -f d.img; truncate -s 20G d.img; printf \'label: gpt\\nstart=2048, size=41938944, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, name="HEARTH-DATA"\\n\' | sfdisk -q d.img; mkfs.ext4 -q -F -L HEARTH-DATA -E offset=1048576 d.img 20969472k', shell=True, check=True)
pc = Hand('desk-' + HOW, ['-qmp', 'unix:qmp.sock,server=on,wait=off', '-kernel', OUT + '/bzImage', '-initrd', OUT + '/initramfs.cpio.gz', '-append', 'console=ttyS0 panic=-1 loglevel=4 hearth.test.shell=ttyS1'], ['d.img'], gl=HOW == 'card')
def end():
    try:
        for c in ('tail -40 /home/*/.local/share/nimbus/session.log', 'tail -c 6000 /home/*/.local/share/nimbus/brackhorn.log', 'cat /home/*/.local/state/brackhorn/*.log | tail -c 6000', 'tail -20 /run/log/login.log /run/log/logind.log', 'ps -eo pid,user,rss,pcpu,args --sort=-rss | cut -c1-140 | head -24', 'dmesg | tail -12'):
            print('$ ' + c); print(pc.run(c, 40)[0], flush=True)
    finally: pc.p.kill(); print('desk %s: %s' % (HOW, 'everything worked' if not fails else '; '.join(fails)))
    sys.exit(bool(fails))
pc.lost = end
if not check('it starts', pc.listen()) or not check("the first start's page", pc.until('ls /run/user/*/hearth-greeter-ready', 200)): end()
time.sleep(5)
pc.type('Chris Test'); pc.key('ret', 'ret'); time.sleep(1); pc.type('correcthorse'); pc.key('ret'); pc.type('correcthorse'); pc.key('ret')
if not check('Brackhorn Desktop runs after signing in', pc.until('pgrep -x brackhorn', 120)): pc.see('hearth-scratch-desk-%s-0-nothing' % HOW); end()
time.sleep(15)
check('and keeps running', pc.run('cat /home/*/.local/share/nimbus/session.log | grep -c "desktop mode: Brackhorn"')[0].strip() == '1')
n = pc.see('hearth-scratch-desk-%s-1-desktop' % HOW); check('the desktop is on the screen', n > 3)
check('icons are on the desktop', pc.until('pgrep -f "^brackhorn-files --desktop"', 20) and pc.shows('Trash'), pc.words)
pc.take_mouse()
def app(cmd):
    pc.run("su -s /bin/sh -c 'export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus WAYLAND_DISPLAY=$(ls /run/user/1000 | grep -xE \"wayland-[0-9]+\" | head -1) DISPLAY=:0 XDG_CURRENT_DESKTOP=Brackhorn PATH=/usr/lib/brackhorn:$PATH; setsid %s >>/tmp/apps.log 2>&1 &' chris" % cmd)
print(pc.run('ls /usr/libexec/hearth/apps | tr "\\n" " "; ls /usr/share/applications | wc -l; grep -lE "Hearth (Store|Settings|Forge|Files)" /usr/share/applications/*.desktop | head; grep -h ^Exec $(grep -lE "^Name=(Hearth )?(Store|Settings|Forge|Files|Firefox)" /usr/share/applications/*.desktop)')[0])
def shot(n):
    time.sleep(3); pc.see('hearth-scratch-desk-%s-%s' % (HOW, n))
def windows(): return pc.run('grep -c "window mapped" /home/*/.local/state/brackhorn/brackhorn.log')[0]
def said(w): return pc.run('grep -c "%s" /home/*/.local/state/brackhorn/brackhorn.log' % w)[0].strip()
def me(cmd, t=40): return pc.run("su -s /bin/sh -c 'export XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=$(ls /run/user/1000 | grep -xE \"wayland-[0-9]+\" | head -1); %s' chris" % cmd, t)[0].strip()
print(me('grim -h 2>&1 | head -1; wlr-randr 2>&1 | head -12'))
got = me('timeout 20 grim /tmp/g.png 2>&1; head -c 24 /tmp/g.png | od -An -tu1 | tr -d "\\n"'); check('a program can picture the screen', '137  80  78  71' in got, got)
got = me('timeout 20 grim -g "10,10 300x200" -t ppm /tmp/g.ppm 2>&1; head -c 11 /tmp/g.ppm | tr "\\n" " "'); check('and a part of it', 'P6 300 200' in got, got)
check('it says it is up', 'up after' in pc.run('grep "brackhorn: up after" /home/*/.local/share/nimbus/session.log')[0])
pc.key('meta_l'); shot('2-menu'); pc.key('esc')
for name, cmd in (('files', 'brackhorn-files'), ('settings', '/usr/libexec/hearth/apps/hearth-settings-app')):
    n = windows(); app(cmd); time.sleep(12); check(name + ' opens a window', windows() != n, pc.run('tail -4 /tmp/apps.log')[0])
shot('3-windows')
pc.key('meta_l-l'); time.sleep(3)
check('the Windows key and L lock the screen', said('screen locked') == '1'); shot('4-locked')
pc.type('wrongone'); pc.key('ret'); time.sleep(4); check('a wrong password keeps it locked', said('screen unlocked') == '0'); shot('5-wrong')
pc.key('meta_l-e'); pc.key('alt-f4'); time.sleep(2); n = windows()
pc.key('esc'); pc.type('correcthorse'); pc.key('ret'); time.sleep(4)
check('the right one opens it', said('screen unlocked') == '1'); shot('6-open'); check('and nothing was opened from behind the lock', windows() == n)
pc.key('alt-f4'); time.sleep(1); pc.key('alt-f4'); time.sleep(1); n = windows(); app('brackhorn-settings display'); time.sleep(8); check('the new Settings opens', windows() != n, pc.run('tail -6 /tmp/apps.log')[0]); shot('8-settings')
def ask(o=''): return pc.run("su -s /bin/sh -c 'python3 /run/ask.py %s' chris 2>&1" % (o and json.dumps(o).replace('"', '\\"').join(['"', '"'])), 30)[0].strip()
import base64
pc.run('echo %s | base64 -d > /run/ask.py; chmod 644 /run/ask.py' % base64.b64encode(open(HERE + '/brackhorn_ask.py', 'rb').read()).decode())
first = ask(); print('the desktop says: ' + first)
one = first.split()[0]; now = first.split()[1]; other = min((m for m in first.split('modes: ')[-1].split()[:6] if '@' in m and m.split('@')[0] != now.split('@')[0]), key=lambda m: int(m.split('x')[0]) * int(m.split('x')[1].split('@')[0]), default='')   # (the smallest: 5120 by 2160 drawn by a processor takes seconds)
got = ask({'set': 'scale', 'screen': one, 'value': 1.5}); check('Settings makes everything bigger', 'x1.5' in got, got); shot('9-bigger')
got = ask({'set': 'scale', 'screen': one, 'value': 1.0}); check('and back', 'x1.0' in got or 'x1 ' in got, got)
got = ask({'set': 'hdr', 'screen': one, 'value': True}); check("what the screen can't do is said", "can't show HDR" in got, got)
if other:
    got = ask({'set': 'mode', 'screen': one, 'value': other}); check('another resolution is tried', other.split('@')[0] in got and 'trial' in got, got); shot('10-keep')
    time.sleep(16); got = ask(); check('and goes back by itself when nobody keeps it', now in got and 'kept' in got, got)
    ask({'set': 'mode', 'screen': one, 'value': other}); got = ask({'set': 'mode-keep', 'value': True}); check('or stays when it is kept', other in got and 'kept' in got, got)
    ask({'set': 'mode', 'screen': one, 'value': now}); ask({'set': 'mode-keep', 'value': True})
print(pc.run('cat /home/*/.config/brackhorn/config.toml | grep -A12 "display"; ls /home/*/.config/brackhorn')[0])
# Settings' pages that the system itself fills in: each opens, says what's really there, and what's chosen is kept.
pc.run('echo %s | base64 -d > /run/panel.py; chmod 644 /run/panel.py' % base64.b64encode(open(HERE + '/brackhorn_panel.py', 'rb').read()).decode())
def panel(page, *do):
    t = pc.run("su -s /bin/sh -c 'export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus WAYLAND_DISPLAY=$(ls /run/user/1000 | grep -xE \"wayland-[0-9]+\" | head -1); python3 -B /run/panel.py %s \"$(echo %s | base64 -d)\"' chris 2>&1" % (page, base64.b64encode(json.dumps(do).encode()).decode()), 90)[0].strip()
    print('--- %s %s\n%s' % (page, json.dumps(do), t), flush=True); return t
got = panel('system'); check("System says what's in the PC", all(w in got for w in ('Brackhorn OS 1', 'Processor |', 'Memory |', 'free of', 'Go to sleep |', 'button=Puts the PC to sleep', 'ended with 0')), got)
check('and that everything is fine', 'Everything is fine' in got, got + pc.run('systemctl list-units --failed; df -h /home')[0])
got = panel('system', {'id': 'sleep', 'at': 0}, {'id': 'button', 'at': 2}); check('when it sleeps and what the power button does are kept', 'sleep=5 minutes' in got and 'button=Asks what to do' in got and 'sleep_minutes = 5' in pc.run('cat /home/*/.config/brackhorn/config.toml')[0], got)
got = panel('system', {'id': 'sleep', 'at': 7}); check('and it can stay awake', 'sleep=Never' in got, got)
pc.key('alt-f4'); time.sleep(1); pc.monitor('system_powerdown'); shot('13-power-button'); check('the power button asks', pc.shows('Restart', 'Shut down'), pc.words); pc.key('esc')
got = panel('system', {'id': 'tidy', 'on': True}, {'id': 'tidy-yes', 'yes': True}); check('Clean up by itself says what it does, and is on', '90 days' in got and 'tidy=True' in got, got)
got = panel('sound'); check('Sound knows the speakers and the microphone', all(w in got for w in ('Play sound on |', 'volume=', 'Listen with |', 'mic=', 'quiet=False')), got)
got = panel('sound', {'id': 'volume', 'at': 0.4, 'last': True}, {'id': 'balance', 'at': 0.25, 'last': True}); check('the volume and the balance change', 'volume=40' in got and 'balance=Left 50' in got, got)
got = panel('sound', {'id': 'balance', 'at': 0.5, 'last': True}, {'id': 'quiet', 'on': True}); check('Quiet the room is on', 'quiet=True' in got and 'balance=Even' in got, got + pc.run('systemctl --user -M chris@ status hearth-quiet-room 2>&1 | tail -5; tail -5 /home/*/.local/share/nimbus/session.log')[0])
got = me('pactl get-default-source; timeout 3 pw-record --raw --rate 48000 --channels 1 --format s16 - | wc -c'); check('and apps hear the microphone through it', got.startswith('hearth_quiet_room') and int(got.split()[-1]) > 90000, got)
got = panel('sound', {'id': 'quiet', 'on': False}); check('and off again', 'quiet=False' in got and 'hearth_quiet' not in me('pactl get-default-source; pactl list short sources'), got)
got = panel('network', {'id': 'details'}); check('Network knows the cable, and its details', 'Cable | Connected' in got and 'Router: 10.0.2.2' in got and 'Airplane mode |' in got, got)
got = panel('bluetooth'); check('without Bluetooth its page says so', 'Bluetooth | This PC has none' in got, got)
got = panel('printers'); check('Printers looks for one, and has none yet', 'look=Look for printers' in got and 'None yet |' in got and 'ended with 0' in got, got)
got = panel('apps', {'id': 'find'}, {'id': 'find-this', 'text': 'no such app'}); check('Apps counts them, knows what opens what, and finds', 'store=Open the Store' in got and 'Web pages |' in got and 'None fit "no such app"' in got and 'ended with 0' in got, got)
got = panel('accounts', {'id': 'after-sleep', 'on': False}); check('Accounts knows who is here, and the lock after sleep is a choice', '| You. Can change this PC.' in got and 'after-sleep=False' in got and 'lock_after_sleep = false' in pc.run('cat /home/*/.config/brackhorn/config.toml')[0], got)
got = panel('accounts', {'id': 'after-sleep', 'on': True}); check('and on again', 'after-sleep=True' in got, got)
got = panel('time', {'id': 'hours', 'at': 1}, {'id': 'week', 'at': 1}); check('Time and language: the clock and the week are kept', 'week=Monday' in got and 'hours_24 = true' in pc.run('cat /home/*/.config/brackhorn/config.toml')[0] and 'ended with 0' in got, got)
got = panel('time', {'id': 'hours', 'at': 0}, {'id': 'week', 'at': 0}); check('and back', 'week=Sunday' in got and 'Language |' in got, got)
got = panel('access', {'id': 'text', 'at': 0.66, 'last': True}, {'id': 'one-key', 'on': True}); check('Accessibility: bigger text, and one key at a time', 'text=120%' in got and 'one-key=True' in got and 'ended with 0' in got, got); shot('14-bigger-text')
got = panel('access', {'id': 'text', 'at': 0, 'last': True}, {'id': 'one-key', 'on': False}); check('and back to the usual', 'text=100%' in got and 'one-key=False' in got, got)
got = panel('access', {'id': 'colors', 'at': 1}, {'id': 'flash', 'on': True}, {'id': 'mono', 'on': True}); check('Accessibility: colors, the light for sounds, one sound for both ears', 'flash=True' in got and 'mono=True' in got and 'colors = "green"' in pc.run('cat /home/*/.config/brackhorn/config.toml')[0], got); shot('14-colors')
t = me('export DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus; pactl unload-module module-remap-sink; pactl list short sinks; echo --; systemctl --user start brackhorn-access.service; echo code $?; pactl list short sinks', 60)
check('and signing in puts one sound for both ears back', 'hearth_mono' in t.split('--')[-1] and 'hearth_mono' not in t.split('--')[0], t)
got = panel('access', {'id': 'colors', 'at': 0}, {'id': 'flash', 'on': False}, {'id': 'mono', 'on': False}); check('and they go again', 'flash=False' in got and 'mono=False' in got, got)
t = pc.run('head -c 96000 /dev/zero > /tmp/z.raw; ffmpeg -v error -y -f s16le -ar 16000 -ac 1 -i /tmp/z.raw /tmp/z.wav; whisper-cli --help 2>&1 | head -3; echo; whisper-cli -m /nowhere -f /tmp/z.wav -l auto -nt -np 2>&1 | tail -2'); check('talking into words is in the system, and only wants its voice', 'usage' in t[0] and 'initialize whisper context' in t[0], t[0])
got = panel('privacy', {'id': 'each'}); check('Privacy says how each thing is, and nothing is counted until it is turned on', 'Firewall |' in got and 'Updates |' in got and 'count=False' in got and 'ended with 0' in got, got)
for i, (page, *words) in enumerate((('time', 'Time zone', 'Measurements'), ('access', 'Bigger text', 'One key at a time'), ('privacy', 'What apps may use', 'Firewall'), ('printers', 'Add a printer', 'Your printers'), ('apps', 'Your apps', 'Find an app'), ('accounts', 'Signing in', 'Add someone'), ('system', 'Everything is fine', 'Clean up by itself'), ('sound', 'Play sound on', 'Quiet the room'), ('network', 'Cable', 'Airplane mode'), ('bluetooth', 'This PC has none'), ('input', 'Pointer speed', 'Shortcuts'), ('personalization', 'Pick a picture', 'Where the bar is'))):
    app('brackhorn-settings ' + page); time.sleep(8); shot('14-%d-%s' % (i, page)); check('the page %s is on the screen' % page, pc.shows(*words), pc.words); pc.key('alt-f4'); time.sleep(1)
for edge in ('left', 'top', 'bottom'): got = ask({'set': 'bar-edge', 'value': edge}); shot('15-bar-' + edge)
pics = pc.run('ls /usr/share/brackhorn/wallpapers')[0].split(); check('four more wallpapers are there', len(pics) == 4, str(pics))
if pics: ask({'set': 'wallpaper', 'value': '/usr/share/brackhorn/wallpapers/' + pics[0]}); shot('16-wallpaper'); ask({'set': 'wallpaper', 'value': '/usr/share/brackhorn/wallpaper.jpg'})
# Its own apps are the ones people get: files open in them, and ours that do the same aren't in the menu.
me('mkdir -p /tmp/o/folder; cd /tmp/o; echo hello > a.txt; cp /tmp/g.png b.png; ffmpeg -v error -y -f lavfi -i testsrc=d=20:s=320x240:r=30 -pix_fmt yuv420p c.mp4; ffmpeg -v error -y -f lavfi -i sine=d=20 d.wav; ls')
# (the icons on the desktop are Files too, and stay)
def is_(prog): return '-f "^(/usr/lib/brackhorn/)?brackhorn-files .*/"' if prog == 'brackhorn-files' else '-x ' + prog[:15]
for what, prog in (('a.txt', 'brackhorn-notepad'), ('b.png', 'brackhorn-viewer'), ('c.mp4', 'brackhorn-videos'), ('d.wav', 'brackhorn-music'), ('folder', 'brackhorn-files')):
    app('gio open /tmp/o/' + what); check('%s opens in %s' % (what, prog), pc.until('pgrep ' + is_(prog), 20), pc.run('ps -u 1000 -o args= | tail -8; tail -4 /tmp/apps.log')[0]); time.sleep(4)
    shot('17-' + what.split('.')[-1]); check('and stays open', pc.run('pgrep ' + is_(prog))[1] == 0, pc.run('tail -4 /tmp/apps.log')[0]); pc.run('pkill ' + is_(prog))
pc.run('echo %s | base64 -d > /run/show.sh' % base64.b64encode(b'gdbus call --session --dest org.freedesktop.FileManager1 --object-path /org/freedesktop/FileManager1 --method org.freedesktop.FileManager1.ShowItems "[\'file:///tmp/o/a.txt\']" ""\n').decode()); app('sh /run/show.sh')
check('"Show in folder" is its own Files', pc.until('pgrep ' + is_('brackhorn-files'), 20), pc.run('ps -u 1000 -o args= | tail -8; tail -6 /tmp/apps.log')[0]); shot('18-show-in-folder'); pc.run('pkill ' + is_('brackhorn-files'))
pc.key('ctrl-meta_l-o'); shot('20-keyboard'); check('the on-screen keyboard comes', pc.shows('Enter', 'Ctrl', '123'), pc.words); pc.key('ctrl-meta_l-o'); time.sleep(1)
pc.key('meta_l-n'); shot('21-calendar'); check('and the calendar', pc.shows('alarm'), pc.words); pc.key('esc')
pc.key('meta_l'); time.sleep(2); pc.type('terminal'); shot('19-menu-terminal'); check('one Terminal in the menu, not two', pc.words.count('Terminal') <= 2, pc.words); pc.key('esc'); pc.key('esc')
print(pc.run('grep -h hearth-pc-panel /home/*/.local/share/nimbus/*.log /tmp/apps.log | tail -5')[0])
# The Store in the look of the desktop's own apps.
app('/usr/libexec/hearth/apps/hearth-store-app'); time.sleep(12); shot('17-store'); check('the Store has the look of the desktop\'s apps', pc.shows('On this PC', 'Store settings', 'Test versions'), pc.words); pc.key('alt-f4'); time.sleep(1)
# Game Mode without Steam on the PC: the desktop comes back and says why in a notice, and a click on it opens Steam's page in the Store.
if HOW == 'card':
    pc.key('alt-f4'); time.sleep(1); up = pc.run('stat -c %Y.%i /run/user/1000/hearth-shell-up')[0]
    app('nimbus-mode steam')
    check('Game Mode without Steam: the desktop comes back', pc.until('test -e /run/user/1000/hearth-shell-up && [ "$(stat -c %%Y.%%i /run/user/1000/hearth-shell-up)" != "%s" ]' % up.strip(), 90))
    check('and the reason is told once', pc.until('test -e /run/user/1000/hearth-steam-notice-shown', 40), pc.run('tail -8 /home/*/.local/share/nimbus/session.log; cat /run/user/1000/hearth-steam-mode-failed')[0])
    shot('11-needs-steam'); check('in words on the screen', pc.shows('Game Mode needs Steam', 'Click here to get it'), pc.words)
    pc.click(1700, 980); check("a click on it opens Steam's page in the Store", pc.until('pgrep -u 1000 -f "hearth-store-app.*--app steam"', 30), pc.run('ps -u 1000 -o args= | tail -12')[0])
    time.sleep(8); shot('12-steam-page')
if HOW == 'soft':
    try:
        two = Second(); two.size(1280, 1024); time.sleep(6)
        got = pc.run('grep -hiE "output (connected|disconnected)|new output" /home/*/.local/state/brackhorn/brackhorn.log | tail -5; cat /sys/class/drm/card*-*/status')[0]
        check('a second screen is found', got.count('\nconnected') >= 2 or got.startswith('connected\nconnected'), got)
        got = me('grim -t ppm /tmp/g.ppm 2>&1; head -c 12 /tmp/g.ppm | tr "\\n" " "; ls /tmp/g.ppm'); check('the desktop is on both, side by side', 'P6 3200 1080' in got, got)
        me('grim -s 0.6 /tmp/two.png'); pc.run('cp /tmp/two.png /tmp/t2.png')
        inside, pc.inside = pc.inside, True; pc.see('hearth-scratch-desk-soft-7-two-screens'); pc.inside = inside
        two.size(0, 0); time.sleep(6); print('taken out again: ' + pc.run('cat /sys/class/drm/card*-*/status; pgrep -x brackhorn')[0])
        check('and it still runs', pc.run('cat /home/*/.local/share/nimbus/session.log | grep -c "desktop mode: Brackhorn"')[0].strip() == '1')
    except Exception as e: check('a second screen', False, repr(e))
say('at rest:'); time.sleep(20)
print(pc.run('a=$(awk \'{print $14+$15}\' /proc/$(pgrep -x brackhorn | head -1)/stat); sleep 20; b=$(awk \'{print $14+$15}\' /proc/$(pgrep -x brackhorn | head -1)/stat); echo "Brackhorn Desktop used $(( (b-a) * 100 / 2000 ))% of one processor in 20 s at rest"; grep VmRSS /proc/$(pgrep -x brackhorn | head -1)/status; cat /tmp/files.log', 60)[0])
end()

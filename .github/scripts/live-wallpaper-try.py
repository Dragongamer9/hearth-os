#!/usr/bin/env python3
"""Live wallpapers, tried for real (live-wallpaper.yml): Mantel on stock labwc and on Firebox inside Hearth OS's own
image, with the test wallpapers this repo draws itself. Every type plays, is measured and photographed under Mantel's
icons; then what must hold it still, what must not be reachable, and what happens when one breaks.
Runs inside the image: live-wallpaper-try.py labwc|firebox PLAYER MAKE-WALLPAPERS VIDEO MANTEL OUT [FIREBOX]"""
import glob, http.server, json, os, shutil, signal, subprocess, sys, threading, time

wm, player, make, video, mantel, out = sys.argv[1:7]
firebox = sys.argv[7] if len(sys.argv) > 7 else ''
HOME, RUN = f'/tmp/lw-{wm}/home', f'/tmp/lw-{wm}/run'
os.makedirs(HOME + '/Desktop', exist_ok=True); os.makedirs(RUN, exist_ok=True); os.chmod(RUN, 0o700); os.makedirs(out, exist_ok=True)
os.makedirs('/usr/local/bin', exist_ok=True); shutil.copy(player, '/usr/local/bin/hearth-live-wallpaper')
POWER = f'/tmp/lw-{wm}/power'; os.makedirs(POWER + '/BAT0', exist_ok=True)
open(POWER + '/BAT0/type', 'w').write('Battery'); open(POWER + '/BAT0/status', 'w').write('Full')
env = dict(os.environ, HOME=HOME, XDG_RUNTIME_DIR=RUN, LIBGL_ALWAYS_SOFTWARE='1', GBM_ALWAYS_SOFTWARE='1', WLR_RENDERER_ALLOW_SOFTWARE='1', WLR_LIBINPUT_NO_DEVICES='1',
           LIBSEAT_BACKEND='noop', HEARTH_POWER_SUPPLY=POWER, HEARTH_CHECKS='1', NIMBUS_SHARE=mantel, HEARTH_WM=wm, XDG_CURRENT_DESKTOP='Nimbus:wlroots', XDG_SESSION_TYPE='wayland')
for k in ('XDG_CONFIG_HOME', 'XDG_DATA_HOME', 'XDG_CACHE_HOME', 'XDG_STATE_HOME', 'WAYLAND_DISPLAY'): env.pop(k, None)
fails, notes = [], []
def ok(good, what, seen=''):
    line = f"{'ok' if good else 'FAIL'} {what}" + (f' ({seen})' if seen != '' else '')
    print(line, flush=True); notes.append(line)
    if not good: fails.append(line)
    return good
def sh(*a, t=30):
    try: return subprocess.run(a, env=env, capture_output=True, text=True, timeout=t)
    except subprocess.TimeoutExpired: return subprocess.CompletedProcess(a, 99, '', 'too slow')
def hlw(*a):
    r = sh('hearth-live-wallpaper', *a, t=60)
    try: return json.loads(r.stdout.strip().splitlines()[-1])
    except Exception: return {'ok': False, 'error': f'no answer: {r.returncode} {r.stdout[-200:]} {r.stderr[-300:]}'}
def screen(n=None): s = hlw('state').get('screens', {}); return s.get(n or S1, {})
def until(f, t=40, every=.5):
    end = time.time() + t; v = f()
    while not v and time.time() < end: time.sleep(every); v = f()
    return v
def shot(name=None, o=None):
    """The screen's pixels, every 8th of every 8th row; kept as a PNG when it has a name."""
    if name: sh('grim', '-o', o or S1, f'{out}/{wm}-{name}.png')
    r = subprocess.run(['grim', '-t', 'ppm', '-o', o or S1, '-'], env=env, capture_output=True, timeout=30).stdout
    try:
        head = r.split(b'\n', 3); w, h = map(int, head[1].split()); px = head[3]
        return [[tuple(px[(y * w + x) * 3:(y * w + x) * 3 + 3]) for x in range(0, w, 8)] for y in range(0, h, 8)]
    except Exception: return []
def differ(a, b, top=0.0, bottom=1.0):
    """The share of points that changed clearly, between two heights of the screen."""
    if not a or not b: return -1
    n = c = 0
    for y in range(int(len(a) * top), int(len(a) * bottom)):
        for p, q in zip(a[y], b[y]): n += 1; c += sum(abs(i - j) for i, j in zip(p, q)) > 24
    return round(c / max(n, 1), 4)
MID = (.12, .8)     # without Mantel's bar and its clock

# ---- the compositor
conf = f'/tmp/lw-{wm}/conf'; os.makedirs(conf, exist_ok=True); open(conf + '/rc.xml', 'w').write('<labwc_config><core><decoration>server</decoration></core><desktops number="2"/></labwc_config>'); open(conf + '/autostart', 'w').close()
ways = ([('headless:' + c, {'WLR_BACKENDS': 'headless', 'WLR_RENDER_DRM_DEVICE': c}) for c in sorted(glob.glob('/dev/dri/card*'))] + [('headless', {'WLR_BACKENDS': 'headless'})]
        + ([('headless pixman', {'WLR_BACKENDS': 'headless', 'WLR_RENDERER': 'pixman'})] if wm == 'labwc' else []))
comp = None; how = ''
for how, more in ways:
    log = open(f'{out}/{wm}-compositor.log', 'w')
    for f in glob.glob(RUN + '/wayland-*'): os.remove(f)
    comp = subprocess.Popen([firebox if wm == 'firebox' else 'labwc', '-C', conf], env=dict(env, WLR_HEADLESS_OUTPUTS='2', **more), stdout=log, stderr=log)
    time.sleep(4); socks = [f for f in glob.glob(RUN + '/wayland-*') if not f.endswith('.lock')]
    if comp.poll() is None and socks:
        env['WAYLAND_DISPLAY'] = os.path.basename(socks[0])
        r = sh('wlr-randr')
        if 'Enabled: yes' in r.stdout: break
    comp.kill(); comp.wait(); comp = None
if not comp: ok(False, f'{wm} starts', open(f'{out}/{wm}-compositor.log').read()[-600:]); open(f'{out}/{wm}-results.txt', 'w').write('\n'.join(notes)); sys.exit(1)
names = [l.split()[0] for l in sh('wlr-randr').stdout.splitlines() if l and not l[0].isspace()]
S1, S2 = names[0], names[1] if len(names) > 1 else ''
for i, n in enumerate(names): sh('wlr-randr', '--output', n, '--custom-mode', '1920x1080' if i == 0 else '1280x720')
ok(True, f'{wm} starts', f'{how}, screens {names}')

# ---- the wallpapers, a stand-in server that a wallpaper must not reach, and Mantel with icons on its desktop
asked = []
class Web(http.server.BaseHTTPRequestHandler):
    def do_GET(self): asked.append(self.path); self.send_response(200); self.end_headers(); self.wfile.write(b'hi')
    def log_message(self, *a): pass
srv = http.server.HTTPServer(('127.0.0.1', 0), Web); threading.Thread(target=srv.serve_forever, daemon=True).start()
r = sh(make, HOME, video, str(srv.server_port)); ok(r.returncode == 0, 'the test wallpapers are made', r.stderr[-300:])
for n in ('Trip plan.txt', 'Budget.txt', 'Notes.txt'): open(f'{HOME}/Desktop/{n}', 'w').write('hello')
os.makedirs(HOME + '/Desktop/Pictures from Dad', exist_ok=True); os.makedirs(HOME + '/.config/nimbus', exist_ok=True)
open(HOME + '/.config/nimbus/browser-choice.json', 'w').write('{"asked": true}')
if shutil.which('dbus-daemon'):
    sh('dbus-daemon', '--session', '--fork', f'--address=unix:path={RUN}/bus'); env['DBUS_SESSION_BUS_ADDRESS'] = f'unix:path={RUN}/bus'
mlog = open(f'{out}/{wm}-mantel.log', 'w')
def start_mantel(): return subprocess.Popen(['quickshell', '-p', mantel + '/desktop/shell'], env=dict(env, QSG_RHI_BACKEND='opengl'), stdout=mlog, stderr=mlog)
m = start_mantel(); time.sleep(25)
ok(m.poll() is None, 'Mantel runs'); normal = shot('0-normal-wallpaper')

# ---- the list
l = hlw('list'); w = {i['id']: i for i in l.get('wallpapers', [])}
ok(len(w) == 8, 'the list finds the wallpapers on the other drive', len(w))
ok('Windows program' in str(w.get('1000000004', {}).get('why_not')), 'a Windows program is refused in plain words')
ok(w.get('1000000004', {}).get('title') == 'A Program', 'a title is plain text', w.get('1000000004', {}).get('title'))
ok(not w.get('1000000007', {}).get('playable', True), 'a file outside its folder is refused')
ok("isn't installed" in str(l.get('wallpaper_engine', {}).get('note')), "it says Wallpaper Engine isn't installed")

def cost(sec=8, o=None):
    a = screen(o); t = time.time(); time.sleep(sec); b = screen(o)
    return round((b.get('cpu_seconds', 0) - a.get('cpu_seconds', 0)) / (time.time() - t) * 100, 1), b
def play(id, name, kind):
    r = hlw('play', id); ok(r.get('ok'), f'{name}: play', r.get('error', ''))
    t = time.time(); s = until(lambda: (lambda s: s if s.get('playing') and s.get('title') == name and not s.get('starting') else None)(screen()), 90)
    if not ok(bool(s), f'{name}: shows', '' if s else json.dumps(screen())[:700]): return False
    first = round(time.time() - t, 1); time.sleep(3)
    ok(s.get('sandboxed'), f'{name}: in its box')
    a = shot(f'{kind}'); time.sleep(1.2); b = shot(f'{kind}-moments-later')
    ok(differ(normal, a, *MID) > .3, f'{name}: covers the normal wallpaper', differ(normal, a, *MID))
    if kind != 'picture': ok(differ(a, b, *MID) > .002, f'{name}: moves', differ(a, b, *MID))
    c, s = cost()
    say = f"{name} on {wm}: first picture after {first} s; {s.get('fps')} pictures a second; {json.dumps({k: v for k, v in (s.get('stats') or {}).items() if k not in ('ev',)})}; {round(s.get('memory', 0) / 1048576)} MB; {c}% of one processor (all drawn by the processor here)"
    if s.get('loaded'): say += f"; {json.dumps(s['loaded'])}"
    print(say); notes.append('note ' + say)
    if kind != 'picture':
        hlw('pause'); time.sleep(3); a = shot(); c, s = cost(10); b = shot()
        ok(s.get('paused') == 'you' and c <= 1.5, f'{name}: paused, it uses next to nothing', f"{c}%, {s.get('paused_why')}"); ok(0 <= differ(a, b, *MID) < .001, f'{name}: paused, it is still', differ(a, b, *MID))
        hlw('resume'); time.sleep(3); a = shot(); time.sleep(1.2); ok(differ(a, shot(), *MID) > .002, f'{name}: moves again')
    return True

# ---- each type
got = {}
for id, name, kind in (('1000000001', 'Test Video', 'video'), ('1000000002', 'Ember Lake', 'scene'), ('1000000003', 'Sound Bars', 'web'), (HOME + '/my-picture.png', 'my-picture', 'picture')):
    got[kind] = play(id, name, kind)
    if kind == 'scene' and got[kind]:
        s = screen(); L = s.get('loaded') or {}
        ok(L.get('layers', 0) >= 4 and L.get('effects', 0) >= 1 and L.get('particles', 0) >= 1 and L.get('texts', 0) >= 1 and not L.get('effects_left_out'), 'scene: layers, the effect, particles and words loaded', json.dumps(L))
        a = shot(); r = hlw('options', '1000000002', 'embers=false', 'ripples=3', 'hills=0.2 0.9 0.4'); ok(r.get('ok'), 'scene: its options', r.get('error', '')); time.sleep(1)
        until(lambda: not screen().get('starting') and screen().get('playing')); time.sleep(3); ok(differ(a, shot('scene-options'), *MID) > .03, 'scene: its options change it')
        ok(not hlw('options', '1000000002', 'ripples=99').get('ok'), 'an option past its end is refused')
        v = until(lambda: screen().get('color'), 60); ok(bool(v), 'its main color is told', v)
        try: j = json.load(open(RUN + '/hearth-live-wallpaper.json')); ok(j['screens'][S1]['color'] == v and os.path.isfile(j['screens'][S1]['still']), 'and Mantel has it, with a still picture'); shutil.copy(j['screens'][S1]['still'], f'{out}/{wm}-scene-still.png')
        except Exception as e: ok(False, 'and Mantel has it, with a still picture', e)
        hlw('play', '1000000005'); s = until(lambda: screen().get('title') == 'Ember Lake, calm' and screen(), 60); ok(bool(s), 'a preset of another wallpaper plays')
    if kind == 'web' and got[kind]:
        ok(not asked, 'web: nothing reached the network', asked)
        r = hlw('options', '1000000003', 'bars=1 0.3 0.1', 'words=told as it runs'); ok(r.get('ok'), 'web: its options', r.get('error', '')); p = hlw('state')['screens'][S1]; time.sleep(3); shot('web-options'); ok(not screen().get('starting'), 'web: takes them without starting again')
        hlw('set', '--for', '1000000003', 'network=true'); ok(bool(until(lambda: asked, 40)), 'web: goes online only when allowed', asked); hlw('set', '--for', '1000000003', 'network=')

# ---- what holds it still
hlw('play', '1000000001'); until(lambda: screen().get('type') == 'video' and not screen().get('starting')); time.sleep(2)
why = lambda: screen().get('paused')
def window(*a):
    p = subprocess.Popen(['foot', *a, 'sleep', '600'], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); time.sleep(3); return p
p = window(); ok(why() is None, 'a small window over it: it keeps moving', why()); shot('window-over'); p.kill(); p.wait()
p = window('--maximized'); ok(until(lambda: why() == 'maximized', 10), 'a maximized window: it pauses', why()); ok(screen(S2).get('paused') is None if S2 else True, 'the other screen goes on', screen(S2).get('paused') if S2 else '')
hlw('set', 'pause_when_covered=false'); ok(why() is None, 'unless that switch is off', why()); hlw('set', 'pause_when_covered='); p.kill(); p.wait(); ok(until(lambda: why() is None, 10), 'closed: it moves again', why())
p = window('--fullscreen'); ok(until(lambda: why() == 'fullscreen', 10), 'a full-screen window, as a game is: it pauses', why()); p.kill(); p.wait(); until(lambda: why() is None, 10)
p = subprocess.Popen(['hearth-live-wallpaper', 'hold', 'locked'], env=env, stdout=subprocess.DEVNULL); ok(until(lambda: why() == 'locked', 10), 'locked: it pauses', why()); p.kill(); p.wait(); ok(until(lambda: why() is None, 10), 'unlocked: it moves again', why())
open(POWER + '/BAT0/status', 'w').write('Discharging'); ok(until(lambda: why() == 'battery', 15), 'on battery: it pauses', why()); hlw('set', 'pause_on_battery=false'); ok(until(lambda: why() is None, 10), 'unless that switch is off', why()); open(POWER + '/BAT0/status', 'w').write('Full'); hlw('set', 'pause_on_battery=')

# ---- a screen of its own, and a list that changes
if S2:
    hlw('play', '1000000002', '--screen', S2); ok(until(lambda: screen(S2).get('title') == 'Ember Lake' and screen().get('title') == 'Test Video', 60), 'each screen its own'); time.sleep(2); shot('second-screen', S2)
    r = hlw('turns', S2, '1', '1000000003', '1000000001'); v = screen(S2).get('list') or {}; ok(r.get('ok') and len(v.get('coming', [])) == 2, 'a list for a screen', json.dumps(v)); ok(until(lambda: screen(S2).get('id') == '1000000001', 100, 2), 'it changes by itself after its minute', screen(S2).get('id')); hlw('stop', '--screen', S2)

# ---- when things go wrong: the normal wallpaper shows
def normal_again(what):
    time.sleep(3); d = differ(normal, shot(), *MID); ok(0 <= d < .2, f'{what}: the normal wallpaper shows', d)
hlw('play', '1000000006'); s = until(lambda: screen().get('stepped_aside') and screen(), 60); ok(bool(s), 'a damaged wallpaper steps aside', json.dumps((s or screen()).get('stepped_aside'))); normal_again('damaged')
hlw('play', '1000000001'); until(lambda: screen().get('playing') and not screen().get('starting')); time.sleep(1)
def crash():
    for d in glob.glob('/proc/[0-9]*/cmdline'):
        try:
            c = open(d, 'rb').read().split(b'\0')
            if c[0].endswith(b'hearth-live-wallpaper') and c[1:2] == [b'player']: os.kill(int(d.split('/')[2]), signal.SIGKILL)
        except (OSError, IndexError): pass
crash(); ok(bool(until(lambda: screen().get('playing') and not screen().get('starting'), 40)), 'its player killed once: it plays again'); time.sleep(2)
crash(); ok(bool(until(lambda: screen().get('stepped_aside'), 40)), 'killed twice: it steps aside', json.dumps(screen().get('stepped_aside'))); normal_again('killed twice')
ok(json.load(open(HOME + '/.config/nimbus/live-wallpaper.json')).get('all') == '1000000001', 'the choice itself is kept'); hlw('retry'); ok(bool(until(lambda: screen().get('playing'), 40)), 'Try again works')

# ---- Mantel starting again puts its wallpaper above; ours goes above that by itself
m.terminate(); m.wait(); time.sleep(1); m = start_mantel(); time.sleep(28); d = differ(normal, shot('mantel-started-again'), *MID); ok(d > .3, 'Mantel started again: the live wallpaper is above again', d)
subprocess.run(['pkill', '-9', '-x', 'hearth-live-wal'], check=False); normal_again('everything of it killed')
hlw('stop'); hlw('quit'); time.sleep(1); ok(not os.path.exists(RUN + '/hearth-live-wallpaper.json'), 'quit leaves nothing behind')
ok(not any(b'live' in open(f, 'rb').read().split(b'\0')[0] for f in glob.glob('/proc/[0-9]*/cmdline') if os.path.exists(f)), 'no process is left')
bad = [l for l in open(f'{out}/{wm}-mantel.log', errors='replace') if 'LiveWall' in l or ('Wallpaper.qml' in l and 'rror' in l)]; ok(not bad, "Mantel's log is clean", ' '.join(bad)[:500])
m.terminate(); comp.terminate(); open(f'{out}/{wm}-results.txt', 'w').write('\n'.join(notes) + '\n')
sys.exit(1 if fails else 0)

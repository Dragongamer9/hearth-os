#!/usr/bin/python3
"""Firebox's window animations and small videos, for real: the real Firebox, headless, with real windows, keys and a
mouse. Pictures are taken in the middle of each animation (made about ten times slower for that) and the window is
measured in them by its color. Run inside Hearth OS's image by firebox.yml's motion job.

  firebox-motion-test.py FIREBOX OUT [--crash-only]
      FIREBOX      the program; with --crash-only one with AddressSanitizer, for closing, killing and unplugging in the
                   middle of animations
      OUT          results.txt ("ok NAME: what" and "FAIL NAME: what"), the pictures, Firebox's log
"""
import os
import re
import shutil
import signal
import subprocess
import sys
import time

FIREBOX, OUT = sys.argv[1], sys.argv[2]
CRASH_ONLY = '--crash-only' in sys.argv
HERE = os.path.dirname(os.path.abspath(__file__))
HOME = '/tmp/motion-home'
RUN = '/tmp/motion-run'
CONF = '/tmp/motion-conf'
TRACE = '/tmp/motion-trace'
W, H = 1280, 720
SLOW = 10       # how many times slower than for a person
failed = []
env = dict(os.environ, HOME=HOME, XDG_RUNTIME_DIR=RUN, XDG_CONFIG_HOME=HOME + '/.config', XDG_DATA_HOME=HOME + '/.local/share',
           LIBGL_ALWAYS_SOFTWARE='1', GBM_ALWAYS_SOFTWARE='1', WLR_RENDERER_ALLOW_SOFTWARE='1', WLR_LIBINPUT_NO_DEVICES='1',
           LIBSEAT_BACKEND='noop', WLR_BACKENDS='headless', WLR_HEADLESS_OUTPUTS='1', FIREBOX_MOTION_TRACE=TRACE,
           FIREBOX_MOTION_TEST='force:%d' % SLOW, ASAN_OPTIONS='detect_leaks=0:abort_on_error=0:exitcode=99',
           LC_ALL='C.UTF-8', QSG_RHI_BACKEND='opengl')
for k in ('WAYLAND_DISPLAY', 'DISPLAY', 'WLR_DRM_DEVICES', 'WLR_RENDER_DRM_DEVICE'):
    env.pop(k, None)


def say(ok, name, what=''):
    line = '%s %s: %s' % ('ok' if ok else 'FAIL', name, what)
    print(line, flush=True)
    with open(OUT + '/results.txt', 'a') as f:
        f.write(line + '\n')
    if not ok:
        failed.append(name)
    return ok


RC = '''<labwc_config>
<placement><policy>center</policy></placement>
<theme><cornerRadius>10</cornerRadius><dropShadows>yes</dropShadows></theme>
<desktops number="3"/>
<keyboard>
%s
<keybind key="Insert"><action name="ForEach"><then><action name="Focus"/></then></action></keybind>
</keyboard>
</labwc_config>''' % '\n'.join('<keybind key="%s"><action name="%s"%s/></keybind>' % k for k in [
    ('F1', 'Iconify', ''), ('F2', 'ToggleMaximize', ''), ('F3', 'SnapToEdge', ' direction="left"'),
    ('F4', 'GoToDesktop', ' to="right" wrap="no"'), ('F5', 'GoToDesktop', ' to="left" wrap="no"'),
    ('F6', 'ToggleFloatingVideo', ''), ('F7', 'ToggleFullscreen', ''), ('F8', 'Close', ''),
    ('F9', 'VirtualOutputAdd', ' output_name="Second"'), ('F10', 'VirtualOutputRemove', ' output_name="Second"'),
    ('F11', 'NextWindow', ''), ('F12', 'ToggleMagnify', ''), ('Pause', 'ToggleShowDesktop', '')])


def conf(text, live=True):
    os.makedirs(HOME + '/.config/hearth', exist_ok=True)
    with open(HOME + '/.config/hearth/firebox.conf', 'w') as f:
        f.write(text)
    if live:
        box.proc.send_signal(signal.SIGHUP)
        time.sleep(0.8)


class Box:
    """Firebox, running."""
    def __init__(self, how, extra=None):
        shutil.rmtree(RUN, ignore_errors=True)
        os.makedirs(RUN, mode=0o700)
        os.makedirs(CONF, exist_ok=True)
        open(CONF + '/rc.xml', 'w').write(RC)
        open(CONF + '/autostart', 'w').close()
        open(TRACE, 'w').close()
        e = dict(env, **(extra or {}))
        if how:     # the pretend graphics card's own screen (vkms): its card hands out buffers, a render-only one doesn't
            e.update(WLR_BACKENDS='drm', WLR_DRM_DEVICES=how)
            e.pop('WLR_HEADLESS_OUTPUTS', None)
        self.log = open(OUT + '/firebox.log', 'a')
        self.proc = subprocess.Popen([FIREBOX, '-V', '-C', CONF], env=e, stdout=self.log, stderr=self.log)
        for _ in range(100):
            names = [n for n in os.listdir(RUN) if re.fullmatch(r'wayland-\d+', n)]
            if names or self.proc.poll() is not None:
                break
            time.sleep(0.2)
        env.pop('WAYLAND_DISPLAY', None)
        self.up = bool(names) and self.proc.poll() is None
        if self.up:
            env['WAYLAND_DISPLAY'] = names[0]
            for _ in range(10):
                time.sleep(1)
                out = run('wlr-randr')
                self.up = 'Enabled: yes' in out and self.proc.poll() is None
                if self.up or self.proc.poll() is not None:
                    break
            self.log.write('--- %s: wlr-randr: %s\n' % (how or 'headless', out[-300:]))
            self.log.flush()
            screen = self.screen = out.split()[0] if out.split() else 'HEADLESS-1'
            for how_mode in ('--mode', '--custom-mode'):
                run('wlr-randr', '--output', screen, how_mode, '%dx%d' % (W, H))
                time.sleep(0.6)
                now_is = run('wlr-randr')
                if re.search(r'%dx%d px.*current' % (W, H), now_is):
                    break
            else:
                self.up = False
                self.log.write('--- no %dx%d on %s: %s\n' % (W, H, screen, now_is[-600:]))
                self.log.flush()

    def alive(self):
        return self.proc.poll() is None

    def stop(self):
        if self.alive():
            self.proc.terminate()
        try:
            return self.proc.wait(30)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            return 'did not stop'


def run(*cmd):
    try:
        return subprocess.run(cmd, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=30).stdout.decode(errors='replace')
    except (OSError, subprocess.TimeoutExpired) as e:
        return str(e)


def key(name):
    run('wtype', '-k', name)


def mouse(*steps):
    run('python3', HERE + '/virtual-pointer.py', *[str(s) for s in steps])


windows = []


def window(color='2060ff', title='window', size='640x360', script='sleep 600', *more):
    p = subprocess.Popen(['foot', '-c', '/dev/null', '-o', 'colors.background=' + color, '-o', 'colors.foreground=' + color, '-T', title, '-w', size,
                          *more, 'sh', '-c', script], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    windows.append(p)
    return p


def close_all():
    for p in windows:
        if p.poll() is None:
            p.kill()
        p.wait()
    windows.clear()
    time.sleep(0.4)
    settle()


def steps(since=0):
    """The animations' own words: [(what, ms, kind, x, y, w, h, alpha)]"""
    out = []
    with open(TRACE) as f:
        for line in f:
            p = line.split()
            if len(p) >= 8 and p[0] in ('step', 'end') and int(p[1]) >= since:
                out.append((p[0], int(p[1]), p[2]) + tuple(float(v) for v in p[3:8]))
    return out


def frames(since):
    n = 0
    with open(TRACE) as f:
        for line in f:
            p = line.split()
            n += p[:1] == ['frame'] and int(p[1]) >= since
    return n


def now():
    return int(time.clock_gettime(time.CLOCK_MONOTONIC) * 1000)


def settle(limit=8):
    """Until nothing moves"""
    end = time.time() + limit
    while time.time() < end:
        last = steps(now() - 350)
        if not last:
            return
        time.sleep(0.1)


def started(kind, since, limit=5):
    """Until an animation of this kind is a quarter on its way or so"""
    end = time.time() + limit
    while time.time() < end:
        mine = [s for s in steps(since) if s[2] == kind and s[0] == 'step']
        if mine:
            return mine
        time.sleep(0.02)
    return []


class Picture:
    def find(self, channel):
        """The box around a window by its main color (0 red, 1 green, 2 blue), also when it's half faded: (x, y, w, h, brightest)"""
        a, b = [c for c in (0, 1, 2) if c != channel]
        x1, y1, x2, y2, top = self.w, self.h, -1, -1, 0
        for y in range(0, self.h, 2):
            row = self.px[y]
            for x in range(0, self.w, 2):
                i = x * 4
                v = row[i + channel]
                if v > 40 and v > 2 * row[i + a] and v > 2 * row[i + b]:
                    x1, y1, x2, y2, top = min(x1, x), min(y1, y), max(x2, x), max(y2, y), max(top, v)
        return (x1, y1, x2 - x1 + 2, y2 - y1 + 2, top) if x2 >= 0 else None


def picture(name):
    path = OUT + '/' + name + '.ppm'
    subprocess.run(['grim', '-t', 'ppm', path], env=env, timeout=30)
    p = Picture()
    b = open(path, 'rb').read()
    m = re.match(rb'P6\s+(\d+)\s+(\d+)\s+(\d+)\s', b)
    p.w, p.h = int(m.group(1)), int(m.group(2))
    body, p.px = memoryview(b)[m.end():], []
    for y in range(p.h):
        row = body[y * p.w * 3:(y + 1) * p.w * 3]
        full = bytearray(p.w * 4)
        full[0::4], full[1::4], full[2::4] = bytes(row[0::3]), bytes(row[1::3]), bytes(row[2::3])
        p.px.append(full)
    return p


BLUE, GREEN, RED = 2, 1, 0


def middle(kind, since, name, wait=0.35):
    """A picture a while into an animation of this kind, and what it said it drew around then"""
    if not started(kind, since):
        say(False, name, 'no %s animation started' % kind)
        return None
    time.sleep(wait)
    p = picture(name)
    if not steps(now() - 200):
        say(False, name, 'the animation was over before the picture')
        return None
    return p


def between(v, a, b, slack=3):
    return min(a, b) + slack < v < max(a, b) - slack


def looks():
    # ---- open
    t = now()
    window()
    mid = middle('open', t, 'open-middle')
    settle()
    end = picture('open-end').find(BLUE)
    if mid:
        m = mid.find(BLUE)
        say(bool(m and end) and between(m[2], end[2] * 0.9, end[2], 0) and m[4] < end[4], 'open', 'middle %s, end %s' % (m, end))

    # ---- maximize and back
    for name, a in (('maximize', 'F2'), ('unmaximize', 'F2'), ('snap', 'F3'), ('unsnap-to-maximize', 'F2'), ('back', 'F2')):
        before = picture('before').find(BLUE)
        t = now()
        key(a)
        mid = middle('glide', t, name + '-middle')
        settle()
        after = picture(name + '-end').find(BLUE)
        if mid and before and after:
            m = mid.find(BLUE)
            i = 2 if abs(after[2] - before[2]) > 20 else 3
            say(bool(m) and between(m[i], before[i], after[i]), name, 'before %s, middle %s, end %s' % (before, m, after))

    # ---- minimize and restore
    start = picture('before').find(BLUE)
    t = now()
    key('F1')
    mid = middle('minimize', t, 'minimize-middle')
    settle()
    say(picture('minimize-end').find(BLUE) is None, 'minimize-end', 'nothing left')
    if mid:
        m = mid.find(BLUE)
        say(bool(m) and m[2] < start[2] - 10 and m[1] + m[3] / 2 > start[1] + start[3] / 2 + 10, 'minimize',
            'start %s, middle %s' % (start, m))
    t = now()
    key('Insert')           # focused, as its button on the bar does
    mid = middle('restore', t, 'restore-middle')
    settle()
    after = picture('restore-end').find(BLUE)
    if mid:
        m = mid.find(BLUE)
        say(bool(m) and bool(after) and m[2] < after[2] - 10, 'restore', 'middle %s, end %s (was %s)' % (m, after, start))
    if not after:
        close_all()
        window()
        time.sleep(1)
        settle()

    # ---- the Mac theme: a minimized window pours into the dock (long and thin on its way), and back out
    conf('blur=0\nanimations=normal\nminimize=pour\n')
    start = picture('pour-before').find(BLUE)
    t = now()
    key('F1')
    mid = middle('minimize', t, 'pour-middle')
    settle()
    say(picture('pour-end').find(BLUE) is None, 'pour-end', 'nothing left')
    if mid and start:
        m = mid.find(BLUE)
        say(bool(m) and m[2] < start[2] - 10 and m[3] / m[2] > start[3] / start[2] * 1.15, 'pour', 'start %s, middle %s' % (start, m))
    key('Insert')
    settle()
    say(picture('pour-back').find(BLUE) == start, 'pour-back', 'where it was')
    conf('blur=0\nanimations=normal\n')

    # ---- the slide between desktops
    key('F4')
    time.sleep(0.3)
    settle()
    say(picture('desktop-2-empty').find(BLUE) is None, 'desktop 2 is empty')
    window('20c040', 'green')
    time.sleep(1)
    settle()
    green = picture('desktop-2').find(GREEN)
    for name, a, sign in (('slide-left', 'F5', 1), ('slide-right', 'F4', -1)):
        t = now()
        key(a)
        mid = middle('switch-in', t, name + '-middle', 0.2)
        settle()
        end = picture(name + '-end')
        if mid:
            b, g = mid.find(BLUE), mid.find(GREEN)
            say(bool(b or g) and (not b or b[0] != start[0] or b[2] != start[2]) and (not g or g[0] != green[0] or g[2] != green[2]), name,
                'blue %s, green %s in the middle' % (b, g))
        left = end.find(BLUE if sign == 1 else GREEN), end.find(GREEN if sign == 1 else BLUE)
        say(bool(left[0]) and left[1] is None, name + '-end', str(left))
    close_all()
    key('F5')
    time.sleep(0.3)
    settle()

    # ---- close
    window()
    time.sleep(1)
    settle()
    start = picture('before').find(BLUE)
    t = now()
    key('F8')
    mid = middle('close', t, 'close-middle', 0.2)
    settle()
    say(picture('close-end').find(BLUE) is None, 'close-end', 'nothing left')
    if mid:
        m = mid.find(BLUE)
        say(bool(m) and between(m[2], start[2] * 0.9, start[2], 0) and m[4] < start[4], 'close', 'start %s, middle %s' % (start, m))
    close_all()

    # ---- glass moves with its window
    conf('blur=60\nanimations=normal\n')
    window('f5f1e8', 'behind', '900x560', 'i=0; while [ $i -lt 60 ]; do printf "\\033[4%dm%200s\\033[0m\\n" $((i % 6 + 1)) " "; i=$((i+1)); done; sleep 600')
    time.sleep(1)
    window('101418', 'glass', '500x300', 'sleep 600', '--app-id=hearth-glass-demo', '-o', 'colors.alpha=0.45')
    time.sleep(1.5)
    settle()
    picture('glass-rest')
    t = now()
    key('F2')
    middle('glide', t, 'glass-middle')
    settle()
    picture('glass-end')
    close_all()
    conf('blur=0\nanimations=normal\n')


def input_works():
    # ---- a click, and a key, in the middle of an animation
    got = '/tmp/motion-got'
    listen = 'stty raw -echo; printf "\\033[?1000h"; touch /tmp/motion-ready; dd bs=1 count=6 2>/dev/null | od -An -v -tu1 > %s.part; date +%%s%%N > %s.time; mv %s.part %s; sleep 600' % (got, got, got, got)

    def ready():
        for _ in range(100):
            if os.path.exists('/tmp/motion-ready'):
                os.unlink('/tmp/motion-ready')
                time.sleep(0.1)
                return
            time.sleep(0.02)
        say(False, 'the listening app', 'never got ready')

    def landed(name, t, kind):
        for _ in range(60):
            if os.path.exists(got):
                break
            time.sleep(0.05)
        still = [s for s in steps(now() - 200) if s[0] == 'step' and s[2] == kind]
        data = open(got).read().split() if os.path.exists(got) else []
        say(bool(still) and data[:4] == ['27', '91', '77', '32'], name, 'the app got %s, still moving: %s' % (' '.join(data), bool(still)))

    # a mouse that stays plugged in: an app only listens to one it has seen on its seat
    plugged = subprocess.Popen(['python3', HERE + '/virtual-pointer.py', 'to', '5', '5', 'sleep', '120000'], env=env)
    time.sleep(0.5)
    conf('blur=0\nanimations=slow\n')
    for f in (got, got + '.part', '/tmp/motion-ready'):
        if os.path.exists(f):
            os.unlink(f)
    t = now()
    window('2060ff', 'clicked', '640x360', listen)
    started('open', t)
    ready()
    mouse('to', W // 2, H // 2, 'click', 272)
    landed('a click while the window opens', t, 'open')
    settle()
    os.unlink(got) if os.path.exists(got) else None
    close_all()

    window('2060ff', 'clicked', '640x360', listen)
    ready()
    settle()
    t = now()
    key('F2')
    started('glide', t)
    time.sleep(0.25)
    # far outside what is drawn at this moment, inside where the window really is
    mouse('to', 20, H - 30, 'click', 272)
    landed('a click where the window really is', t, 'glide')
    settle()
    close_all()

    os.unlink(got) if os.path.exists(got) else None
    t = now()
    window('2060ff', 'typed', '640x360', 'stty raw -echo; touch /tmp/motion-ready; dd bs=1 count=1 2>/dev/null | od -An -tx1 > %s.part; mv %s.part %s; sleep 600' % (got, got, got))
    started('open', t)
    ready()
    run('wtype', 'x')
    for _ in range(40):
        if os.path.exists(got):
            break
        time.sleep(0.05)
    still = bool(steps(now() - 200))
    data = open(got).read().split() if os.path.exists(got) else []
    say(still and data == ['78'], 'a key while the window opens', 'the app got %s, still moving: %s' % (data, still))
    settle()
    plugged.kill()
    plugged.wait()
    conf('blur=0\nanimations=normal\n')


def rest():
    # ---- nothing at rest
    time.sleep(2)
    t = now()
    time.sleep(3)
    n = frames(t)
    say(n == 0, 'at rest', '%d frames in 3 seconds, 2 seconds after the last animation' % n)
    close_all()

    # ---- turned round in the middle: on from where it is
    window()
    time.sleep(1)
    settle()
    t = now()
    key('F2')
    started('glide', t)
    time.sleep(0.4)
    key('F2')
    time.sleep(0.6)
    settle()
    s = steps(t)
    ends = [i for i, x in enumerate(s) if x[0] == 'end']
    ok, what = False, 'only one animation'
    if ends and ends[0] + 1 < len(s):
        a, b = s[ends[0]], s[ends[0] + 1]
        ok = abs(a[5] - b[5]) < 80 and abs(a[3] - b[3]) < 60
        what = 'was at %s, went on at %s' % (a[3:], b[3:])
    say(ok, 'turned round in the middle', what)
    close_all()


def off():
    # ---- Reduce motion, and Animations off: no frame in between
    for name, text in (('reduce motion', 'blur=0\nanimations=normal\nreduce_motion=1\n'), ('animations off', 'blur=0\nanimations=off\nreduce_motion=0\n')):
        conf(text)
        t = now()
        window()
        time.sleep(1)
        a = picture('off-open').find(BLUE)
        key('F2')
        time.sleep(1)
        b = picture('off-maximized').find(BLUE)
        key('F1')
        time.sleep(0.5)
        c = picture('off-minimized').find(BLUE)
        key('F4')
        time.sleep(0.3)
        key('F5')
        time.sleep(0.3)
        s = steps(t)
        say(not s and bool(a) and bool(b) and b[2] > a[2] + 100 and c is None, name, '%d steps; open %s, maximized %s, minimized %s' % (len(s), a, b, c))
        close_all()
    # An older Mantel says nothing about it in firebox.conf: its own settings do
    os.makedirs(HOME + '/.local/share/nimbus', exist_ok=True)
    open(HOME + '/.local/share/nimbus/desktop.json', 'w').write('{"look": "hearth", "reduceMotion": true}')
    conf('blur=0\n')
    t = now()
    window()
    time.sleep(1)
    say(not steps(t), 'reduce motion with an older Mantel', '%d steps' % len(steps(t)))
    os.unlink(HOME + '/.local/share/nimbus/desktop.json')
    close_all()
    conf('blur=0\nanimations=normal\nreduce_motion=0\n')


def video():
    # ---- any window as a small video on top
    window()
    time.sleep(1)
    settle()
    was = picture('video-before').find(BLUE)
    t = now()
    key('F6')
    mid = middle('glide', t, 'video-middle')
    settle()
    small = picture('video-small').find(BLUE)
    ok = bool(small) and small[2] < was[2] * 0.75 and abs(W - 16 - small[0] - small[2]) < 8 and abs(H - 16 - small[1] - small[3]) < 8
    say(ok, 'small video', 'was %s, middle %s, now %s' % (was, mid and mid.find(BLUE), small))
    if small:
        say(abs(small[2] / small[3] - was[2] / was[3]) < 0.15, 'it keeps its shape', '%.2f and %.2f' % (was[2] / was[3], small[2] / small[3]))
    window('20c040', 'green', '1200x660')
    time.sleep(1)
    settle()
    p = picture('video-over-another')
    say(p.find(BLUE) and p.find(BLUE)[:4] == small[:4], 'it stays on top', str(p.find(BLUE)))
    key('F4')
    time.sleep(0.3)
    settle()
    p = picture('video-desktop-2')
    say(p.find(BLUE) and p.find(BLUE)[:4] == small[:4] and p.find(GREEN) is None, 'it is on every desktop', str(p.find(BLUE)))
    # dragged by its title bar towards the top left: it settles in that corner
    if small:
        x, y = small[0] + 60, small[1] - 12
        mouse('to', x, y, 'sleep', 100, 'press', 272, 'sleep', 60, 'move', -150, -100, 'sleep', 60, 'move', -400, -250, 'sleep', 100, 'release', 272, 'sleep', 100)
        time.sleep(0.3)
        settle()
        corner = picture('video-corner').find(BLUE)
        say(bool(corner) and corner[0] < 40 and corner[1] < 70 and corner[2:4] == small[2:4], 'dragged to another corner', str(corner))
    key('F6')
    time.sleep(0.5)
    settle()
    back = picture('video-back').find(BLUE)
    say(bool(back) and all(abs(back[i] - was[i]) < 4 for i in range(4)), 'it goes back as it was', 'was %s, now %s' % (was, back))
    close_all()
    key('F5')
    time.sleep(0.3)
    settle()

    # maximized before: maximized again after
    window()
    time.sleep(1)
    settle()
    key('F2')
    time.sleep(0.5)
    settle()
    was = picture('video-max-before').find(BLUE)
    for _ in range(2):
        key('F6')
        time.sleep(0.5)
        settle()
    back = picture('video-max-back').find(BLUE)
    say(was and back and all(abs(back[i] - was[i]) < 4 for i in range(4)), 'a maximized one is maximized again', 'was %s, now %s' % (was, back))
    close_all()

    # ---- a browser's own picture in picture
    for title in ('Picture-in-Picture', 'Picture in picture'):
        window('20c040', 'green', '1200x660')
        time.sleep(1)
        window('2060ff', title, '400x225')
        time.sleep(1)
        settle()
        a = picture('browser-pip').find(BLUE)
        key('F4')
        time.sleep(0.3)
        settle()
        b = picture('browser-pip-desktop-2').find(BLUE)
        say(bool(a) and abs(W - 16 - a[0] - a[2]) < 8 and abs(H - 16 - a[1] - a[3]) < 8 and b == a, title, '%s, on desktop 2 %s' % (a, b))
        key('F5')
        time.sleep(0.3)
        close_all()


X11 = r'''
import ctypes, ctypes.util, sys, time
x = ctypes.CDLL(ctypes.util.find_library("X11") or "libX11.so.6")
x.XOpenDisplay.restype = ctypes.c_void_p
x.XDefaultRootWindow.argtypes = [ctypes.c_void_p]; x.XDefaultRootWindow.restype = ctypes.c_ulong
x.XCreateSimpleWindow.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int, ctypes.c_int, ctypes.c_uint, ctypes.c_uint, ctypes.c_uint, ctypes.c_ulong, ctypes.c_ulong]
x.XCreateSimpleWindow.restype = ctypes.c_ulong
x.XStoreName.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_char_p]
x.XMapWindow.argtypes = [ctypes.c_void_p, ctypes.c_ulong]; x.XFlush.argtypes = [ctypes.c_void_p]
x.XNextEvent.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
d = x.XOpenDisplay(None)
if not d: sys.exit("no X11 display")
w = x.XCreateSimpleWindow(d, x.XDefaultRootWindow(d), 0, 0, 640, 360, 0, 0, 0x2060ff)
x.XStoreName(d, w, b"an X11 app"); x.XMapWindow(d, w); x.XFlush(d)
e = ctypes.create_string_buffer(256)
while True: x.XNextEvent(d, e)
'''


def x11():
    socks = [n for n in sorted(os.listdir('/tmp/.X11-unix'))] if os.path.isdir('/tmp/.X11-unix') else []
    if not socks:
        say(False, 'X11 apps', 'no X server came with Firebox')
        return
    env['DISPLAY'] = ':' + socks[-1][1:]
    t = now()
    p = subprocess.Popen(['python3', '-c', X11], env=env, stderr=subprocess.PIPE)
    windows.append(p)
    mid = middle('open', t, 'x11-open-middle', 0.4) if started('open', t, 15) else None
    settle()
    a = picture('x11-open-end').find(BLUE)
    m = mid and mid.find(BLUE)
    say(bool(m and a) and m[4] < a[4], 'an X11 app opens', 'middle %s, end %s %s' % (m, a, p.poll()))
    t = now()
    key('F2')
    mid = middle('glide', t, 'x11-maximize-middle')
    settle()
    b = picture('x11-maximize-end').find(BLUE)
    m = mid and mid.find(BLUE)
    say(bool(a and b and m) and between(m[2], a[2], b[2]), 'an X11 app maximizes', 'before %s, middle %s, end %s' % (a, m, b))
    t = now()
    key('F1')
    m = middle('minimize', t, 'x11-minimize-middle')
    m = m and m.find(BLUE)
    say(bool(m and b) and m[2] < b[2], 'an X11 app minimizes', str(m))
    settle()
    p.kill()
    time.sleep(0.5)
    say(box.alive(), 'an X11 app killed while minimized')
    close_all()


LOCK = '''import QtQuick
import Quickshell
import Quickshell.Wayland
ShellRoot { WlSessionLock { locked: true; WlSessionLockSurface { color: "#c02020" } } }
'''


def lock():
    d = '/tmp/motion-lock'
    os.makedirs(d, exist_ok=True)
    open(d + '/shell.qml', 'w').write(LOCK)
    window()
    time.sleep(1)
    settle()
    q = subprocess.Popen(['quickshell', '-p', d + '/shell.qml'], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    windows.append(q)
    # windows keep opening and closing until the lock is there
    ok = None
    for _ in range(12):
        p = window('20c040', 'green')
        time.sleep(0.5)
        shot = picture('lock')
        red = shot.find(RED)
        p.kill()
        time.sleep(0.1)
        if red and red[2] >= W - 4 and red[3] >= H - 4:
            again = picture('lock')
            ok = again.find(BLUE) is None and again.find(GREEN) is None and shot.find(BLUE) is None
            break
    say(bool(ok), 'locked while windows move', 'only the lock screen is seen' if ok else 'locked: %s' % ok)


def crash():
    """Whatever happens in the middle of an animation, Firebox goes on"""
    def still(name):
        time.sleep(0.3)
        say(box.alive(), 'goes on: ' + name)
        if not box.alive():
            raise SystemExit('Firebox ended at: ' + name)

    for kind, k in (('open', None), ('glide', 'F2'), ('glide', 'F3'), ('minimize', 'F1'), ('switch-in', None), ('glide', 'F6')):
        p = window()
        q = window('20c040', 'green')
        t = now()
        if k:
            time.sleep(1)
            settle()
            t = now()
            key(k)
        elif kind == 'switch-in':
            time.sleep(1)
            settle()
            key('F4')
            time.sleep(0.2)
            key('F5')
        started(kind, t, 3) or started('switch-out', t, 1)
        q.kill()
        time.sleep(0.1)
        p.kill()
        still('apps killed during %s (%s)' % (kind, k))
        close_all()
    window()
    window('20c040', 'green')
    time.sleep(1)
    for k in ('F2', 'F1', 'F11', 'F4', 'F5', 'F3', 'F6', 'F6', 'F7', 'F7', 'F8', 'F12', 'F2', 'F12', 'Pause', 'Pause', 'F4', 'F5', 'F4'):
        key(k)
        time.sleep(0.07)
    still('many keys in a row')
    box.proc.send_signal(signal.SIGHUP)
    still('settings read again')
    close_all()
    key('F5')
    settle()
    # the screen goes off, and one is unplugged, in the middle
    window()
    time.sleep(1)
    settle()
    t = now()
    key('F2')
    started('glide', t)
    run('wlr-randr', '--output', box.screen, '--off')
    still('the screen turned off')
    time.sleep(3)
    run('wlr-randr', '--output', box.screen, '--on', '--custom-mode', '%dx%d' % (W, H))
    time.sleep(1)
    still('the screen back on')
    settle()
    key('F9')
    time.sleep(1)
    out = run('wlr-randr')
    say('Second' in out, 'a second screen', '')
    run('wlr-randr', '--output', 'Second', '--custom-mode', '%dx%d' % (W, H), '--pos', '%d,0' % W)
    time.sleep(0.5)
    mouse('to', 100, 100, 'move', W + 200, 100)
    window('20c040', 'green')
    time.sleep(1)
    settle()
    t = now()
    key('F2')
    started('glide', t)
    key('F10')
    still('a screen unplugged during a glide')
    settle()
    for k in ('F1', 'F4'):
        key('F9')
        time.sleep(0.5)
        run('wlr-randr', '--output', 'Second', '--custom-mode', '%dx%d' % (W, H), '--pos', '%d,0' % W)
        mouse('to', 100, 100, 'move', W + 200, 100)
        window('20c040', 'green')
        time.sleep(1)
        key(k)
        time.sleep(0.2)
        key('F10')
        still('a screen unplugged during ' + k)
        settle()
    key('F5')
    close_all()
    # Firebox itself ends while everything moves
    for _ in range(3):
        window()
    time.sleep(0.4)
    key('F4')
    time.sleep(0.1)
    code = box.stop()
    say(code == 0, 'closing Firebox in the middle', 'code %s' % code)


def start_box(extra=None):
    ways = ['/dev/dri/' + n for n in sorted(os.listdir('/dev/dri')) if n.startswith('card')] if os.path.isdir('/dev/dri') else []
    for how in ways + ['']:
        b = Box(how, extra)
        if b.up:
            return b
        b.stop()
    log = [x for x in open(OUT + '/firebox.log', errors='replace').read().splitlines() if re.search(r'rror|fail|enderer|EGL|GBM|gbm|allocator|output', x)]
    say(False, 'Firebox', "didn't come up (tried %s): %s" % (', '.join(w or 'headless' for w in ways + ['']), ' / '.join(x[-160:] for x in log[-14:])))
    print(open(OUT + '/firebox.log', errors='replace').read()[-6000:])
    raise SystemExit(1)


os.makedirs(OUT, exist_ok=True)
os.makedirs(HOME, exist_ok=True)
conf('blur=0\nanimations=normal\n', live=False)
box = start_box()
try:
    if not CRASH_ONLY:
        for part in (looks, input_works, rest, off, video, x11, lock):
            try:
                part()
            except Exception as e:      # one part's trouble doesn't hide the others'
                import traceback
                traceback.print_exc()
                say(False, part.__name__, repr(e))
            if not box.alive():
                say(False, part.__name__, 'Firebox ended, code %s' % box.proc.poll())
                box = start_box()
            if part is not lock:
                close_all()
        close_all()
        box.stop()
        # without a graphics card, and nobody asking for them: no animations
        box = start_box({'FIREBOX_MOTION_TEST': ''})
        t = now()
        window()
        time.sleep(1)
        say(not steps(t), 'none without a graphics card', '%d steps' % len(steps(t)))
        close_all()
        box.stop()
        box = start_box()
    crash()
finally:
    for p in windows:
        if p.poll() is None:
            p.kill()
    if box.alive():
        box.stop()
    shutil.copy(TRACE, OUT + '/trace.txt')
    print('%d failed: %s' % (len(failed), ', '.join(failed)))
sys.exit(1 if failed else 0)

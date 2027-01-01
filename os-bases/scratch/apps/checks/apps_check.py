#!/usr/bin/python3
"""The apps part's checks, inside the running system (checks.d/50-apps.sh; os-bases/scratch/apps/README.md).

  apps_check.py quick          every program finds its libraries; file kinds, default apps, menu entries, icons; sound and
                               video made and played; Flatpak and FUSE as they should be
  apps_check.py full FOLDER    as the person, on a compositor of its own without a screen: each app opens a window (a picture
                               of each in FOLDER), Hearth Browser opens an https page and plays a video, an AppImage and a
                               Flatpak app run, the portals answer. FOLDER also holds what the test brought (tests.d/50-apps.sh).

Prints a line a check; ends with 1 when one failed. Never says "ok" for something it couldn't look at.
"""
import ctypes
import glob
import http.server
import json
import os
import re
import shutil
import signal
import socket
import ssl
import struct
import subprocess
import sys
import threading
import time

UID = GID = 1000
HOME = '/home/hearth'
RUN = '/run/user/1000'
LOADER = '/lib64/ld-linux-x86-64.so.2'
bad = []
ICONS = set()  # every icon name in the system's icon themes


def say(ok, name, text=''):
    print(('ok   ' if ok else 'BAD  ') + name + (': ' + text if text else ''), flush=True)
    if not ok:
        bad.append(name)
    return ok


def as_person():
    os.setsid()
    os.setgroups([GID, 29, 44, 104])
    os.setgid(GID)
    os.setuid(UID)


def person_env(**more):
    e = {'HOME': HOME, 'USER': 'hearth', 'LOGNAME': 'hearth', 'PATH': '/usr/bin:/bin', 'LANG': 'C.UTF-8', 'SHELL': '/bin/sh',
         'XDG_RUNTIME_DIR': RUN, 'XDG_CURRENT_DESKTOP': 'Nimbus', 'XDG_SESSION_TYPE': 'wayland', 'XDG_DATA_DIRS':
         HOME + '/.local/share/flatpak/exports/share:/var/lib/flatpak/exports/share:/usr/local/share:/usr/share',
         'NIMBUS_SHARE': '/usr/share/nimbus'}
    e.update(more)
    return e


def run(cmd, timeout=60, person=False, env=None, cwd=None):
    """(code, what it printed)"""
    try:
        r = subprocess.run(cmd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=timeout, cwd=cwd or '/',
                           env=env or person_env(), preexec_fn=as_person if person else None)
        return r.returncode, r.stdout.decode('utf-8', 'replace').strip()
    except subprocess.TimeoutExpired as e:
        return 124, 'took longer than %d s: %s' % (timeout, (e.stdout or b'').decode('utf-8', 'replace')[-300:])
    except OSError as e:
        return 127, str(e)


def last(text, n=3):
    return ' | '.join(text.splitlines()[-n:])[:400]


# ------------------------------------------------------------------ quick
def elf(path):
    try:
        with open(path, 'rb') as f:
            return f.read(4) == b'\x7fELF'
    except OSError:
        return False


def libraries():
    """Every program and plugin finds every library it needs (what ldd says), so none is missing until someone opens it."""
    files = set()
    for d in ('/bin', '/usr/libexec', '/usr/lib/gstreamer-1.0', '/usr/lib/gio/modules', '/usr/lib/gtk-3.0', '/usr/lib/gdk-pixbuf-2.0',
              '/usr/lib/webkit2gtk-4.1', '/usr/lib/hearth-browser/firefox'):
        for root, _, names in os.walk(d):
            files.update(os.path.join(root, n) for n in names)
    n, wrong = 0, {}
    env = dict(person_env(), LD_LIBRARY_PATH='/usr/lib/hearth-browser/firefox')
    for f in sorted(files):
        if os.path.islink(f) or not elf(f):
            continue
        code, text = run([LOADER, '--list', f], 20, env=env)
        if 'statically linked' in text or 'not a dynamic' in text:
            continue
        n += 1
        with open(f, 'rb') as h:
            if b'__stack_chk_guard' in h.read():
                wrong[f] = ['__stack_chk_guard: made before the compiler was mended (toolchain.sh), it has to be built again']
        miss = sorted(set(re.findall(r'(\S+) => not found', text) + re.findall(r'loading shared libraries: (\S+):', text)
                          + re.findall(r"version `(\S+)' not found", text)))
        if miss:
            wrong[f] = miss
    for f in glob.glob('/usr/lib/*.so.*'):
        with open(f, 'rb') as h:
            # (libssp is where GCC itself keeps that name)
            if not os.path.islink(f) and '/libssp.' not in f and b'__stack_chk_guard' in h.read():
                wrong[f] = ['__stack_chk_guard: made before the compiler was mended (toolchain.sh), it has to be built again']
    for f, miss in list(wrong.items())[:25]:
        print('     %s needs %s' % (f, ' '.join(miss)))
    say(n > 20 and not wrong, 'libraries', '%d programs and plugins looked at, %d without all of theirs' % (n, len(wrong)))
    # (their Print window only had "Print to File" once: GTK's part for printers wasn't built)
    say(bool(glob.glob('/usr/lib/gtk-3.0/*/printbackends/libprintbackend-cups.so')), 'printing', 'GTK programs, Hearth\'s web-view apps among them, can print to a printer')


def entries():
    out = {}
    for f in sorted(glob.glob('/usr/share/applications/*.desktop')):
        fields, group = {}, ''
        for l in open(f, encoding='utf-8'):
            l = l.strip()
            if l.startswith('['):
                group = l
            elif group == '[Desktop Entry]' and '=' in l:
                k, v = l.split('=', 1)
                fields.setdefault(k.strip(), v.strip())
        out[os.path.basename(f)] = fields
    return out


def icon_there(name):
    if name.startswith('/'):
        return os.path.exists(name)
    if not ICONS:
        for d in ('/usr/share/icons', '/usr/share/pixmaps'):
            for _, _, files in os.walk(d):
                ICONS.update(os.path.splitext(f)[0] for f in files if f.endswith(('.svg', '.png')))
    return name in ICONS


def menu():
    es = entries()
    wrong = []
    for did, f in es.items():
        code, text = run(['desktop-file-validate', '/usr/share/applications/' + did], 20)
        for l in text.splitlines():
            # ("Nimbus" and "Brackhorn" are Hearth's desktops; freedesktop.org's list of desktops doesn't have it.)
            if 'error:' in l and 'unregistered value "Nimbus"' not in l and 'unregistered value "Brackhorn"' not in l:
                wrong.append('%s: %s' % (did, l.split('error:')[1].strip()[:140]))
        prog = [w for w in f.get('Exec', '').split() if '=' not in w and w != 'env'][:1]
        if not prog or not shutil.which(prog[0], path='/usr/bin:/bin'):
            wrong.append('%s starts %s, which is not here' % (did, prog))
        if f.get('NoDisplay') != 'true' and not icon_there(f.get('Icon', '?')):
            wrong.append('%s: no picture called %s' % (did, f.get('Icon')))
    for w in wrong[:20]:
        print('     ' + w)
    say(len(es) >= 12 and not wrong, 'menu', '%d apps in the menu, %d things wrong' % (len(es), len(wrong)))
    # What opens what, asked the way every program asks (GIO reads the same lists).
    want = {'text/html': 'hearth-browser.desktop', 'x-scheme-handler/https': 'hearth-browser.desktop', 'inode/directory': 'hearth-files.desktop'}
    for d, types in {'hearth-photos.desktop': ['image/png', 'image/jpeg'], 'hearth-text.desktop': ['text/plain'], 'hearth-player.desktop': ['video/mp4', 'audio/mpeg'],
                     'hearth-documents.desktop': ['application/pdf'], 'hearth-sheets.desktop': ['text/csv']}.items():
        if d in es:
            want.update({t: d for t in types})
    wrong = []
    for t, d in want.items():
        code, text = run(['gio', 'mime', t], 20)
        if d not in (text.splitlines() or [''])[0]:
            wrong.append('%s opens in %s, not %s' % (t, (text.splitlines() or ['nothing'])[0][-60:], d))
    say(not wrong, 'default apps', '; '.join(wrong) or '%d kinds open in the right app' % len(want))
    os.makedirs('/tmp/kinds', exist_ok=True)
    wrong = []
    for name, data, kind in (('a.png', b'\x89PNG\r\n\x1a\n' + b'\0' * 20, 'image/png'), ('b.txt', b'hello', 'text/plain'), ('c.AppImage', b'\x7fELF\2\1\1\0AI\2' + b'\0' * 60, 'application/vnd.appimage'),
                             ('noname', b'%PDF-1.7\n', 'application/pdf'), ('d.flatpakref', b'[Flatpak Ref]\n', 'application/vnd.flatpak.ref'), ('e.docx', b'PK\3\4', 'application/vnd.openxmlformats-officedocument.wordprocessingml.document')):
        open('/tmp/kinds/' + name, 'wb').write(data)
        code, text = run(['gio', 'info', '-a', 'standard::content-type', '/tmp/kinds/' + name], 20)
        if kind not in text:
            wrong.append('%s is seen as %s' % (name, last(text, 1)))
        # ... and by xdg-open, which other people's programs open a file with (it did nothing at all without this)
        code, text = run(['xdg-mime', 'query', 'filetype', '/tmp/kinds/' + name], 20, env=person_env(XDG_CURRENT_DESKTOP='Nimbus:wlroots'))
        if text.strip() != kind:
            wrong.append('xdg-open sees %s as %s' % (name, last(text, 1) or 'nothing'))
    say(not wrong, 'file kinds', '; '.join(wrong) or 'known by name and by what is inside')
    # One program opening another with a file, by GLib's way (gtk-launch, "Open with", a browser's downloads): the app gets that very file.
    apps, got = HOME + '/.local/share/applications', '/tmp/kinds/opened'
    os.chmod('/tmp/kinds', 0o1777)      # (made by root, above: the person writes here now)
    run(['sh', '-c', 'mkdir -p "$1" && printf "[Desktop Entry]\\nType=Application\\nName=Check\\nExec=cp %%f ' + got + '\\n" > "$1/hearth-check.desktop"', '-', apps], 20, person=True)
    code, text = run(['gio', 'launch', apps + '/hearth-check.desktop', '/tmp/kinds/b.txt'], 20, person=True)
    said = ''
    for _ in range(30):
        said = open(got).read() if os.path.exists(got) else ''
        if said:
            break
        time.sleep(0.1)
    say(said == 'hello', 'opening an app from a program, with a file', last(text) or ('the app got the file' if said == 'hello' else 'the app got %r' % said))
    run(['rm', '-f', apps + '/hearth-check.desktop'], 20, person=True)


def media():
    os.makedirs('/tmp/media', exist_ok=True)
    for name, args in (('h264-aac.mp4', ['-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-c:a', 'aac']), ('vp9-opus.webm', ['-c:v', 'libvpx-vp9', '-deadline', 'realtime', '-cpu-used', '8', '-c:a', 'libopus'])):
        f = '/tmp/media/' + name
        code, text = run(['ffmpeg', '-y', '-loglevel', 'error', '-f', 'lavfi', '-i', 'testsrc=size=320x240:rate=25:duration=2', '-f', 'lavfi', '-i', 'sine=frequency=440:duration=2'] + args + ['-shortest', f], 90)
        if not say(code == 0 and os.path.getsize(f) > 2000, 'ffmpeg makes ' + name, last(text)):
            continue
        code, text = run(['gst-launch-1.0', '-q', 'playbin3', 'uri=file://' + f, 'video-sink=fakesink', 'audio-sink=fakesink'], 90, env=person_env(GST_REGISTRY='/tmp/media/registry'))
        say(code == 0 and 'ERROR' not in text, 'GStreamer plays ' + name, last(text))
    want = 'avdec_h264 avdec_h265 avdec_aac avdec_mp3 vp9dec opusdec vorbisdec flacdec matroskademux qtdemux pulsesink autoaudiosink glimagesink waylandsink pipewiresrc'.split()
    miss = [e for e in want if run(['gst-inspect-1.0', '--exists', e], 30, env=person_env(GST_REGISTRY='/tmp/media/registry'))[0] != 0]
    for e in miss:
        code, text = run(['gst-inspect-1.0', e], 30, env=person_env(GST_REGISTRY='/tmp/media/registry'))
        print('     %s: %s' % (e, last(text)))
    if miss:
        print('     ' + last(run(['gst-inspect-1.0', '-b'], 30, env=person_env(GST_REGISTRY='/tmp/media/registry'))[1], 8))
    say(not miss, 'what plays video and sound', 'missing: ' + ' '.join(miss) if miss else ' '.join(want))
    say(os.path.exists('/usr/libexec/gstreamer-1.0/gst-plugin-scanner'), 'GStreamer looks at its plugins in a program of its own')
    code, text = run(['ffmpeg', '-hide_banner', '-hwaccels'], 20)
    say('vaapi' in text and 'vulkan' in text, 'hardware decoding is built in', ' '.join(text.split()[-6:]))


def boxes():
    for cmd in (['flatpak', '--version'], ['ostree', '--version'], ['bwrap', '--version'], ['xdg-dbus-proxy', '--version'], ['gpg', '--version']):
        code, text = run(cmd, 20)
        say(code == 0, cmd[0], (text.splitlines() or ['?'])[0][:120])
    v = re.search(r'(\d+)\.(\d+)', run(['bwrap', '--version'], 20)[1])
    say(bool(v) and (int(v[1]), int(v[2])) >= (0, 10), 'bubblewrap is new enough for Flatpak (0.10)', v[0] if v else '')
    try:
        st = os.stat('/usr/bin/fusermount3')
        say(st.st_mode & 0o4000 and st.st_uid == 0, 'fusermount3 can mount for you', oct(st.st_mode))
    except OSError as e:
        say(False, 'fusermount3', str(e))
    say(os.path.exists('/usr/lib/libfuse.so.2') and os.path.exists('/usr/lib/libfuse3.so.3'), 'FUSE 2 and 3')
    say(os.path.exists('/etc/flatpak/remotes.d/flathub.flatpakrepo') and 'GPGKey=' in open('/etc/flatpak/remotes.d/flathub.flatpakrepo').read(), 'Flathub, with its signing key')


# ------------------------------------------------------------------ a small Wayland client: which windows are open
class Windows(threading.Thread):
    """Watches the open windows through wlr-foreign-toplevel-management, as a taskbar does."""

    def __init__(self, path):
        super().__init__(daemon=True)
        self.s = socket.socket(socket.AF_UNIX)
        self.s.connect(path)
        self.open, self.manager, self.error, self.next = {}, None, '', 3
        self.send(1, 1, struct.pack('<I', 2))  # wl_display.get_registry -> 2
        self.start()

    def send(self, obj, op, body=b''):
        self.s.sendall(struct.pack('<IHH', obj, op, 8 + len(body)) + body)

    def new(self):
        self.next += 1
        return self.next - 1

    @staticmethod
    def text(b, at=0):
        n = struct.unpack_from('<I', b, at)[0]
        return b[at + 4:at + 4 + n - 1].decode('utf-8', 'replace'), at + 4 + (n + 3) // 4 * 4

    def run(self):
        buf = b''
        while True:
            try:
                d = self.s.recv(65536)
            except OSError:
                return
            if not d:
                return
            buf += d
            while len(buf) >= 8:
                obj, op, size = struct.unpack_from('<IHH', buf)
                if len(buf) < size:
                    break
                self.event(obj, op, buf[8:size])
                buf = buf[size:]

    def event(self, obj, op, b):
        if obj == 1 and op == 0:
            self.error = self.text(b, 8)[0]
        elif obj == 2 and op == 0:
            name = struct.unpack_from('<I', b)[0]
            iface, at = self.text(b, 4)
            if iface == 'zwlr_foreign_toplevel_manager_v1':
                self.manager = self.new()
                s = iface.encode() + b'\0'
                s = struct.pack('<I', len(s)) + s + b'\0' * (-len(s) % 4)
                self.send(2, 0, struct.pack('<I', name) + s + struct.pack('<II', 1, self.manager))
        elif obj == self.manager and op == 0:
            self.open[struct.unpack('<I', b)[0]] = {'title': '', 'app': '', 'done': False}
        elif obj in self.open:
            w = self.open[obj]
            if op == 0:
                w['title'] = self.text(b)[0]
            elif op == 1:
                w['app'] = self.text(b)[0]
            elif op == 5:
                w['done'] = True
            elif op == 6:
                self.open.pop(obj, None)

    def list(self):
        return {k: dict(v) for k, v in list(self.open.items()) if v['done']}

    def close(self, k):
        try:
            self.send(k, 5)
        except OSError:
            pass


class Desk:
    """A desktop of its own without a screen: D-Bus, the compositor (labwc, else Firebox), everything as the person."""

    def __init__(self, folder):
        self.folder, self.procs = folder, []
        for d in (RUN, '/tmp/desk', folder + '/pictures', folder + '/logs'):
            os.makedirs(d, exist_ok=True)
            os.chown(d, UID, GID)
        os.chmod(RUN, 0o700)
        with open('/tmp/desk/rc.xml', 'w') as f:
            f.write('<?xml version="1.0"?><labwc_config><core><gap>0</gap></core><placement><policy>center</policy></placement></labwc_config>')
        self.env = person_env(DBUS_SESSION_BUS_ADDRESS='unix:path=%s/check-bus' % RUN)
        self.start('bus', ['dbus-daemon', '--session', '--nofork', '--nopidfile', '--address=unix:path=%s/check-bus' % RUN])
        # labwc, the window manager Firebox comes from: it can draw without a graphics card (Firebox's glass can't; the
        # session part's test runs that one on a screen).
        comp = next((c for c in ('labwc', '/usr/libexec/hearth/firebox') if shutil.which(c, path='/usr/bin:/bin')), None)
        self.name = comp or 'none'
        before = set(glob.glob(RUN + '/wayland-*'))
        if comp:
            self.comp = self.start('compositor', [comp, '-C', '/tmp/desk'], WLR_BACKENDS='headless', WLR_RENDERER='pixman', WLR_LIBINPUT_NO_DEVICES='1', WLR_HEADLESS_OUTPUTS='1')
        self.sock = None
        for _ in range(100):
            new = [s for s in set(glob.glob(RUN + '/wayland-*')) - before if not s.endswith('.lock')]
            if new:
                self.sock = new[0]
                break
            time.sleep(0.2)
        if self.sock:
            time.sleep(1)
            self.windows = Windows(self.sock)
            # No graphics card here: Mesa draws in software, as on a PC whose card has no driver. Hearth's Rust apps pick how they draw by
            # themselves, as in a real session (hosts/hearth-ui/src/app.rs): nothing here picks for them.
            self.env.update(WAYLAND_DISPLAY=os.path.basename(self.sock), LIBGL_ALWAYS_SOFTWARE='1', GDK_BACKEND='wayland', MOZ_ENABLE_WAYLAND='1',
                            WEBKIT_DISABLE_DMABUF_RENDERER='1', WEBKIT_DISABLE_COMPOSITING_MODE='1', QT_QPA_PLATFORM='wayland', QT_QUICK_BACKEND='software')
            # What Hearth's session tells the message bus (nimbus-session), so what the bus starts finds the screen; and sound.
            keys = ('WAYLAND_DISPLAY', 'XDG_CURRENT_DESKTOP', 'XDG_SESSION_TYPE', 'XDG_DATA_DIRS', 'LIBGL_ALWAYS_SOFTWARE', 'QT_QUICK_BACKEND', 'QT_QPA_PLATFORM')
            print('     ' + last(run(['dbus-update-activation-environment'] + [k + '=' + self.env[k] for k in keys], 20, person=True, env=self.env)[1]))
            for name in ('pipewire', 'wireplumber', 'pipewire-pulse'):
                if shutil.which(name, path='/usr/bin:/bin'):
                    self.start(name, [name])
                    time.sleep(0.5)
            for _ in range(50):
                if self.windows.manager:
                    break
                time.sleep(0.1)

    def start(self, name, cmd, **more):
        log = open('%s/logs/%s.log' % (self.folder, name), 'wb')
        p = subprocess.Popen(cmd, stdin=subprocess.DEVNULL, stdout=log, stderr=log, env=dict(self.env, **more), cwd=HOME, preexec_fn=as_person)
        p.log = log.name
        self.procs.append(p)
        return p

    def stop(self, p):
        for s in (signal.SIGTERM, signal.SIGKILL):
            try:
                os.killpg(p.pid, s)
            except OSError:
                pass
            for _ in range(20):
                if p.poll() is not None:
                    return
                time.sleep(0.1)

    def picture(self, name):
        code, text = run(['grim', '%s/pictures/%s.png' % (self.folder, name)], 30, person=True, env=self.env)
        return code == 0 or print('     no picture of %s: %s' % (name, last(text)))

    def wait_window(self, before, seconds, alive=None):
        """The first new window (its id, app and title) and how long it took."""
        t = time.time()
        while time.time() - t < seconds:
            new = {k: v for k, v in self.windows.list().items() if k not in before}
            if new:
                return list(new.items())[0], time.time() - t
            if alive is not None and alive.poll() is not None and time.time() - t > 3:
                time.sleep(1)
                new = {k: v for k, v in self.windows.list().items() if k not in before}
                return (list(new.items())[0] if new else None), time.time() - t
            time.sleep(0.1)
        return None, seconds


# Programs that aren't windows of their own, or need something this machine hasn't got: why, so nothing is quietly skipped.
NO_WINDOW = {'hearth-pad-host': 'follows the controller', 'hearth-g15': 'the keyboard\'s service', 'hearth-lightsd': 'the lights\' service (lights.service starts it)', 'hearth-layout': 'a command', 'hearth-gamma': 'a command',
             'hearth-link': 'a service', 'hearthfetch': 'a command', 'hearth-win': 'a command', 'hearth-files': 'a command',
             'hearth-file-chooser': 'asked for by the portal (checked there)', 'hearth-family-app': 'opens when someone wants to connect'}
START = {'nimbus': [['nimbus', '--windowed', '--page', 'import']],
         'hearth-time': [['hearth-clock'], ['hearth-calendar'], ['hearth-notes'], ['hearth-weather']],
         'hearth-tools': [['hearth-tools', '--app', a] for a in ('disk-usage', 'system-info', 'logs', 'network', 'passwords', 'printers', 'welcome', 'benchmark')],
         'hearth-office': [['hearth-write'], ['hearth-sheets'], ['hearth-slides']]}


def panics(text):
    return [l for l in text.splitlines() if re.search(r"panicked at|error while loading|cannot open shared object|symbol lookup error|Segmentation|Failed to (load|initiali[sz]e)|GLib-GIO-ERROR|Aborted", l)]


def app_windows(desk):
    results = []
    for line in open('/usr/share/hearth/checks/apps.txt'):
        prog = line.split()[0]
        if prog in NO_WINDOW:
            continue
        for cmd in START.get(prog, [[prog]]):
            name = '-'.join(c.lstrip('-') for c in cmd)
            before = set(desk.windows.list())
            p = desk.start('app-' + name, cmd)
            got, took = desk.wait_window(before, 25, p)
            time.sleep(2 if got else 0)
            if got:
                desk.picture(name)
            alive = p.poll() is None
            still = got and got[0] in desk.windows.list()
            log = open(p.log, errors='replace').read()
            wrong = panics(log)
            ok = bool(got) and still and alive and not wrong
            results.append((name, ok, took))
            text = 'a window "%s" (%s) in %.1f s' % (got[1]['title'], got[1]['app'], took) if got else 'no window in %.0f s%s' % (took, '' if alive else ', it closed (code %s)' % p.returncode)
            if got and not (still and alive):
                text += ', which closed again'
            say(ok, 'app ' + name, text + ((' · ' + (last('\n'.join(wrong)) or last(log))) if not ok else ''))
            desk.stop(p)
            for _ in range(20):
                if not set(desk.windows.list()) - before:
                    break
                time.sleep(0.1)
    say(len(results) >= 8, 'apps tried', '%d, %d opened' % (len(results), sum(r[1] for r in results)))
    with open(desk.folder + '/apps.json', 'w') as f:
        json.dump([{'name': n, 'ok': bool(o), 'seconds': round(t, 1)} for n, o, t in results], f)


# ------------------------------------------------------------------ Hearth Browser
class Marionette:
    """Firefox's own remote control, for asking it what it shows."""

    def __init__(self, port):
        end = time.time() + 90
        while True:
            try:
                self.s = socket.create_connection(('127.0.0.1', port), 5)
                break
            except OSError:
                if time.time() > end:
                    raise
                time.sleep(0.5)
        self.s.settimeout(90)
        self.n = 0
        self.read()

    def read(self):
        n = b''
        while True:
            c = self.s.recv(1)
            if not c:
                raise OSError('Firefox hung up')
            if c == b':':
                break
            n += c
        d = b''
        while len(d) < int(n):
            d += self.s.recv(int(n) - len(d))
        return json.loads(d)

    def __call__(self, cmd, **params):
        self.n += 1
        d = json.dumps([0, self.n, cmd, params]).encode()
        self.s.sendall(b'%d:%s' % (len(d), d))
        r = self.read()
        if r[2]:
            raise OSError('%s: %s' % (cmd, json.dumps(r[2])[:700]))
        r = r[3]
        return r['value'] if isinstance(r, dict) and set(r) == {'value'} else r


def web_page():
    """An https page of this computer's own, with a video on it."""
    d = '/tmp/web'
    os.makedirs(d, exist_ok=True)
    for f in ('h264-aac.mp4', 'vp9-opus.webm'):
        if os.path.exists('/tmp/media/' + f):
            shutil.copy('/tmp/media/' + f, d)
    with open(d + '/index.html', 'w') as f:
        f.write('<!doctype html><title>Hearth page</title><h1>Hearth from scratch</h1><video id=v muted loop src=h264-aac.mp4 width=640></video>')
    code, text = run(['openssl', 'req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-days', '2', '-subj', '/CN=localhost', '-addext', 'subjectAltName=DNS:localhost', '-keyout', d + '.key', '-out', d + '.crt'], 60,
                     env=dict(person_env(), RANDFILE='/tmp/rnd'))
    if code != 0:
        raise OSError('no certificate: ' + last(text))

    class H(http.server.SimpleHTTPRequestHandler):
        def __init__(self, *a):
            super().__init__(*a, directory=d)

        def log_message(self, *a):
            pass

    srv = http.server.ThreadingHTTPServer(('127.0.0.1', 8443), H)
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.load_cert_chain(d + '.crt', d + '.key')
    srv.socket = ctx.wrap_socket(srv.socket, server_side=True)
    threading.Thread(target=srv.serve_forever, daemon=True).start()


def browser(desk):
    web_page()
    before = set(desk.windows.list())
    p = desk.start('browser', ['hearth-browser', '--marionette'])
    got, took = desk.wait_window(before, 90, p)
    if not say(bool(got), 'browser window', '"%s" (%s) in %.1f s' % (got[1]['title'], got[1]['app'], took) if got else last(open(p.log, errors='replace').read())):
        return
    say(got[1]['app'] == 'hearth-browser', 'browser is Hearth Browser in the taskbar', got[1]['app'])
    try:
        m = Marionette(2828)
        m('WebDriver:NewSession')
        try:
            m('WebDriver:Navigate', url='https://localhost:8443/')
            say(False, 'browser refuses a certificate nobody vouches for', 'it opened the page')
        except OSError as e:
            say('insecure certificate' in str(e), 'browser refuses a certificate nobody vouches for', str(e)[:90])
        m('WebDriver:DeleteSession')
        m('WebDriver:NewSession', acceptInsecureCerts=True)
        m('WebDriver:Navigate', url='https://localhost:8443/')
        title = m('WebDriver:GetTitle')
        say(title == 'Hearth page', 'browser opens an https page', title)
        played = m('WebDriver:ExecuteAsyncScript', args=[], script='''
            const done = arguments[arguments.length - 1], v = document.getElementById("v");
            v.addEventListener("error", () => done("error " + (v.error && v.error.message)));
            v.addEventListener("timeupdate", () => { if (v.currentTime > 0.3) done("played"); });
            v.play().catch(e => done("refused " + e)); setTimeout(() => done("nothing after 25 s"), 25000);''')
        say(played == 'played', 'browser plays H.264 video', str(played))
        time.sleep(1)
        desk.picture('hearth-browser')
        try:
            m('WebDriver:DeleteSession')
            m('WebDriver:NewSession')  # (certificates checked as usual)
            m('WebDriver:Navigate', url='https://hearthos.fun/')
            print('     a page from the internet, its certificate checked: "%s"' % m('WebDriver:GetTitle'))
            time.sleep(2)
            desk.picture('hearth-browser-internet')
        except OSError as e:
            print('     no page from the internet (not counted: this machine may have none): %s' % e)
        support = m('WebDriver:ExecuteScript', args=[], script='return [navigator.userAgent, matchMedia("(prefers-color-scheme: dark)").matches].join(" · ")')
        print('     ' + str(support))
    except (OSError, ValueError, KeyError) as e:
        say(False, 'browser', '%s · %s' % (e, last(open(p.log, errors='replace').read())))
    wrong = panics(open(p.log, errors='replace').read())
    say(p.poll() is None and not wrong, 'browser stays open', last('\n'.join(wrong)))
    desk.stop(p)


# ------------------------------------------------------------------ other people's apps
def appimage(desk):
    src = desk.folder + '/Hearth-Test.AppImage'
    if not say(os.path.exists(src), 'a test AppImage was brought'):
        return
    app = HOME + '/Downloads/Hearth-Test.AppImage'
    shutil.copy(src, app)
    os.chown(app, UID, GID)
    os.chmod(app, 0o755)
    ran = HOME + '/appimage-ran'
    for how, more in (('mounts itself', {}), ('unpacks and runs', {'APPIMAGE_EXTRACT_AND_RUN': '1'})):
        if os.path.exists(ran):
            os.remove(ran)
        code, text = run([app, 'one', 'two words'], 60, person=True, env=dict(desk.env, **more))
        said = open(ran).read() if os.path.exists(ran) else ''
        say(code == 0 and 'two words' in said and ('.mount_' in said) == (not more), 'AppImage ' + how, (said or last(text)).replace('\n', ' '))
    files = '/usr/share/nimbus/desktop/shell/hearth-files'
    os.chmod(app, 0o644)
    os.path.exists(ran) and os.remove(ran)
    code, text = run([files, 'open', app], 60, person=True, env=desk.env)
    print('     opened before it is allowed to run: ' + last(text, 1))
    say(not os.path.exists(ran), 'AppImage asks before the first start')
    code, text = run([files, 'appimage-run', app, '--trust'], 90, person=True, env=desk.env)
    time.sleep(2)
    say(code == 0 and os.path.exists(ran), 'AppImage opens from Files', last(text, 1))
    code, text = run([files, 'appimage-menu-add', app, '--trust'], 90, person=True, env=desk.env)
    es = glob.glob(HOME + '/.local/share/applications/appimage-*.desktop')
    if say(code == 0 and len(es) == 1 and 'Name=Hearth Test' in open(es[0]).read(), 'AppImage is in the app menu', last(text, 1)):
        moved = HOME + '/Applications/Hearth-Test.AppImage'
        code, text = run([files, 'appimage-menu-remove', moved if os.path.exists(moved) else app], 60, person=True, env=desk.env)
        say(code == 0 and not os.path.exists(es[0]), 'AppImage is out of the app menu again', last(text, 1))


def flatpak(desk):
    repo = desk.folder + '/flatpak-repo'
    if not say(os.path.isdir(repo), 'a test Flatpak was brought'):
        return
    fp = lambda *a, t=120: run(['flatpak'] + list(a), t, person=True, env=desk.env)
    code, text = fp('--user', 'remote-add', '--no-gpg-verify', 'hearthtest', 'file://' + repo)
    say(code == 0, 'Flatpak: a source added', last(text))
    code, text = fp('--user', 'install', '-y', '--noninteractive', 'hearthtest', 'fun.hearthos.Test')
    say(code == 0, 'Flatpak: an app installed for you', last(text))
    code, text = fp('run', 'fun.hearthos.Test', 'hello there')
    say(code == 0 and 'in the box: hello there' in text and 'cannot see your files' in text, 'Flatpak: it runs in its box', last(text, 4))
    say(os.path.exists(HOME + '/.local/share/flatpak/exports/share/applications/fun.hearthos.Test.desktop'), 'Flatpak: it is in the app menu')
    code, text = fp('--user', 'uninstall', '-y', '--noninteractive', 'fun.hearthos.Test')
    say(code == 0 and not os.path.exists(HOME + '/.local/share/flatpak/app/fun.hearthos.Test/current'), 'Flatpak: removed again', last(text))
    # what a person did to everyone's Flathub is as they left it after the setup that runs at every start
    config = '/var/lib/flatpak/repo/config'
    setup = lambda: run(['/usr/libexec/nimbus/hearth-flatpak-setup', '--no-bazaar'], 120)
    everyone = lambda *a: run(['flatpak', a[0], '--system'] + list(a[1:]), 120)
    code, text = setup()
    say(code == 0 and '[remote "flathub"]' in open(config).read(), 'Flathub is there for everyone', last(text))
    kept = open(config).read()
    for what, change in (('turned off', ('remote-modify', '--disable', 'flathub')), ('taken out, with one of their own', ('remote-delete', '--force', 'flathub'))):
        code, text = everyone(*change)
        if 'own' in what:
            everyone('remote-add', '--no-gpg-verify', 'mine', 'file://' + repo)
        theirs = open(config).read()
        c2, t2 = setup()
        say(code == 0 and theirs != kept and c2 == 0 and open(config).read() == theirs, 'Flathub %s stays so' % what, last(text) + ' · ' + last(t2))
    with open(config, 'w') as f:
        f.write(kept)
    code, text = fp('--user', 'remote-add', '--if-not-exists', 'flathub', '/etc/flatpak/remotes.d/flathub.flatpakrepo')
    say(code == 0, 'Flathub added for you', last(text))
    code, text = fp('--user', 'remote-ls', '--app', '--columns=application', 'flathub', t=240)
    if 'org.mozilla.firefox' in text:
        say(True, 'Flathub answers, signature checked', '%d apps' % len(text.splitlines()))
    elif re.search(r'resolve|connect|network|timed out', text, re.I):
        print('     Flathub not reached (not counted: this machine may have no internet): ' + last(text))
    else:
        say(False, 'Flathub answers, signature checked', last(text))


def portals(desk):
    p = desk.start('portal', ['/usr/libexec/xdg-desktop-portal', '-r', '-v'])
    time.sleep(6)
    call = lambda *a, t=30: run(['gdbus', 'call', '--session', '--dest', 'org.freedesktop.portal.Desktop', '--object-path', '/org/freedesktop/portal/desktop'] + list(a), t, person=True, env=desk.env)
    for iface in ('FileChooser', 'Screenshot', 'ScreenCast', 'OpenURI', 'Settings', 'Notification'):
        code, text = call('--method', 'org.freedesktop.DBus.Properties.Get', 'org.freedesktop.portal.' + iface, 'version')
        say(code == 0 and 'uint32' in text, 'portal ' + iface, last(text, 1))
    before = set(desk.windows.list())
    code, text = call('--method', 'org.freedesktop.portal.FileChooser.OpenFile', '', 'Pick a file', '{}')
    got, took = desk.wait_window(before, 25)
    say(code == 0 and bool(got), 'an app asks for a file and Hearth Files opens', '"%s" (%s) in %.1f s' % (got[1]['title'], got[1]['app'], took) if got else last(text) + ' · ' + last(open(p.log, errors='replace').read()))
    if got:
        time.sleep(1.5)
        desk.picture('file-chooser')
    desk.stop(p)


def link(desk):
    """Hearth Link answers once it runs; before that, asking it which TVs there are says nothing on the screen."""
    ask = ['hearth-send-to-tv', '--list']
    code, text = run(ask, 30, person=True, env=desk.env)
    say(code == 1 and '"tvs": []' in text, 'Send to TV without Hearth Link only answers', last(text, 1))
    say(os.path.exists('/usr/lib/systemd/user/default.target.wants/hearth-link.service'), 'Hearth Link starts with every sign-in')
    p = desk.start('hearth-link', ['hearth-link', 'serve'])
    for _ in range(40):
        code, text = run(ask, 30, person=True, env=desk.env)
        if code == 0 or p.poll() is not None:
            break
        time.sleep(0.5)
    say(code == 0 and 'tvs' in text and p.poll() is None, 'Hearth Link runs and answers', last(text, 1) if p.poll() is None else 'it closed: ' + last(open(p.log, errors='replace').read()))


def mount(dev, to):
    os.makedirs(to, exist_ok=True)
    if os.path.ismount(to):
        return True
    libc = ctypes.CDLL(None, use_errno=True)
    return libc.mount(dev.encode(), to.encode(), b'ext4', 0, None) == 0 or print('couldn\'t open %s: %s' % (dev, os.strerror(ctypes.get_errno())))


def full(folder):
    os.path.exists('/tmp/media/h264-aac.mp4') or media()
    for _ in range(45):
        if run(['curl', '-sS', '-m', '5', '-o', '/dev/null', 'https://dl.flathub.org/repo/flathub.flatpakrepo'], 10)[0] == 0:
            print('     the internet is there')
            break
        time.sleep(1)
    else:
        print('     no internet: ' + last(run(['nmcli', 'general'], 10)[1] + '\n' + run(['cat', '/etc/resolv.conf'], 5)[1]))
    desk = Desk(folder)
    if not say(bool(desk.sock) and bool(desk.windows.manager), 'a compositor without a screen', desk.name + ('' if desk.sock else ': it did not start: ' + (last(open(desk.comp.log, errors='replace').read()) if desk.name != 'none' else 'there is none'))):
        return
    for part in (app_windows, browser, appimage, flatpak, portals, link):
        try:
            part(desk)
        except Exception as e:  # one part that breaks doesn't hide the others
            say(False, part.__name__, '%s: %s' % (type(e).__name__, e))
    say(desk.comp.poll() is None, 'the compositor is still up at the end')
    for p in reversed(desk.procs):
        if p.poll() is None:
            desk.stop(p)


if __name__ == '__main__':
    if sys.argv[1:2] == ['full']:
        if sys.argv[2].startswith('/dev/'):
            ok = mount(sys.argv[2], '/run/apps-check')
            full('/run/apps-check') if ok else bad.append('the results disk')
            os.sync()
        else:
            full(sys.argv[2])
    else:
        for part in (libraries, menu, media, boxes):
            try:
                part()
            except Exception as e:
                say(False, part.__name__, '%s: %s' % (type(e).__name__, e))
    print('%s: %s' % ('all right' if not bad else '%d wrong' % len(bad), ', '.join(bad) or 'nothing wrong'))
    sys.exit(1 if bad else 0)

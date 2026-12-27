#!/usr/bin/python3
"""Would this PC lend its cooler's screen to Hearth Cooler Screen? Only looks: it asks for no screen, opens no window,
changes no setting and writes no file. No admin password. Run it in Desktop Mode, as yourself:

    python3 cooler-screen-probe.py

It tells: the cooler's screen and the graphics card it's on; whether the desktop (labwc, Firebox) offers that screen for
lending; whether the graphics driver has what drawing on a lent screen needs; and whether Hearth's Game Mode has already
borrowed it on this very driver. The one thing only a real try shows is the driver saying yes in Desktop Mode: nothing
that only looks can ask that, because asking takes the screen."""
import fcntl
import glob
import json
import os
import re
import socket
import struct
import subprocess
import sys

COOLER = re.compile(r'nautilus\s*lcd|elite\s*lcd|lcd\s*cap|capellix|kraken|titan.*lcd|icue.*lcd|lian\s*li.*lcd|hydroshift|galahad.*lcd|aio\s*lcd|turzx|sensor\s*panel', re.I)


def read(p, mode='r'):
    try:
        with open(p, mode) as f:
            return f.read()
    except OSError:
        return b'' if 'b' in mode else ''


def edid_name(e):
    for o in range(54, 126, 18):
        if len(e) >= 128 and e[o] == e[o + 1] == 0 and e[o + 3] == 0xFC:
            return e[o + 5:o + 18].split(b'\n')[0].decode('ascii', 'replace').strip()
    return ''


def find():
    for d in sorted(glob.glob('/sys/class/drm/card*-*')):
        n = edid_name(read(d + '/edid', 'rb'))
        if COOLER.search(n) and read(d + '/status').strip() == 'connected':
            card, conn = os.path.basename(d).split('-', 1)
            return card, conn, n
    return None


def offers():
    """The screens the desktop would lend (wp_drm_lease_device_v1), or why that can't be told."""
    run, d = os.environ.get('XDG_RUNTIME_DIR') or '/run/user/%d' % os.getuid(), os.environ.get('WAYLAND_DISPLAY')
    if not d:
        s = sorted(x for x in os.listdir(run) if re.fullmatch(r'wayland-\d+', x)) if os.path.isdir(run) else []
        d = s[0] if s else ''
    if not d:
        return None, 'no desktop is running'
    s = socket.socket(socket.AF_UNIX)
    s.settimeout(3)
    try:
        s.connect(d if d.startswith('/') else os.path.join(run, d))
        msg = lambda o, op, body: s.sendall(struct.pack('<II', o, op | (8 + len(body)) << 16) + body)  # noqa: E731
        msg(1, 1, struct.pack('<I', 2))                 # wl_display.get_registry
        msg(1, 0, struct.pack('<I', 3))                 # wl_display.sync
        buf, new, syncs, kind, devs, names = b'', 4, {3}, {2: 'registry'}, 0, {}
        while syncs:
            data, fds, _, _ = socket.recv_fds(s, 65536, 8)
            for fd in fds:
                os.close(fd)
            if not data:
                return None, 'the desktop closed the connection'
            buf += data
            while len(buf) >= 8 and len(buf) >= struct.unpack('<I', buf[4:8])[0] >> 16:
                o, x = struct.unpack('<II', buf[:8])
                m, buf, op = buf[8:x >> 16], buf[x >> 16:], x & 65535
                if o == 1 and op == 0:
                    return None, 'the desktop said no'
                k = kind.get(o)
                if k == 'registry' and op == 0:
                    ln = struct.unpack('<I', m[4:8])[0]
                    if m[8:8 + ln - 1] == b'wp_drm_lease_device_v1':
                        text = m[4:8 + (ln + 3 & ~3)]
                        msg(2, 0, m[:4] + text + struct.pack('<II', 1, new))
                        kind[new] = 'device'
                        devs += 1
                        new += 1
                elif k == 'device' and op == 1:
                    kind[struct.unpack('<I', m[:4])[0]] = 'connector'
                elif k == 'connector' and op == 0:
                    names[o] = m[4:4 + struct.unpack('<I', m[:4])[0] - 1].decode('utf-8', 'replace')
                elif o in syncs:
                    syncs.discard(o)
                    if o == 3 or (o in (kind.get('again') or ())):
                        # once more each: the devices' screens, then the screens' names
                        if len(kind.setdefault('again', [])) < 2:
                            msg(1, 0, struct.pack('<I', new))
                            kind['again'].append(new)
                            syncs.add(new)
                            new += 1
        return sorted(names.values()), '' if devs else "this desktop doesn't lend screens"
    except (OSError, struct.error) as e:
        return None, str(e)
    finally:
        s.close()


def driver(card):
    """The driver's name and version, and whether it has atomic modesetting and enough display engines."""
    out = {}
    try:
        fd = os.open('/dev/dri/' + card, os.O_RDWR | os.O_CLOEXEC)
    except OSError as e:
        return {'error': str(e)}
    try:
        for name, cap in (('planes', 2), ('atomic', 3)):          # DRM_CLIENT_CAP_*: for this look only
            try:
                fcntl.ioctl(fd, 0x4010640D, struct.pack('<QQ', cap, 1))
                out[name] = True
            except OSError:
                out[name] = False
        try:
            r = struct.unpack('<QQQQ' + 'I' * 8, fcntl.ioctl(fd, 0xC04064A0, bytes(64)))   # GETRESOURCES: counts
            out['engines'], out['screens'] = r[5], r[6]
        except OSError as e:
            out['error'] = str(e)
    finally:
        os.close(fd)
    return out


def before():
    """What Hearth's Game Mode said about borrowing it (the system's log, read only)."""
    try:
        t = subprocess.run(['journalctl', '--no-pager', '-o', 'short', '-g', "hearth: the cooler|hearth-cooler-kms:"], capture_output=True, text=True, timeout=60).stdout
    except (OSError, subprocess.TimeoutExpired):
        t = ''
    lines = [x for x in t.splitlines() if 'cooler' in x]
    for p in glob.glob(os.path.expanduser('~/.local/state/hearth/*gamescope*')) + glob.glob(os.path.expanduser('~/.local/share/nimbus/*.log*')):
        lines += ['%s: %s' % (os.path.basename(p), x) for x in read(p).splitlines() if 'hearth: the cooler' in x or 'hearth-cooler-kms:' in x]
    return lines[-6:]


def main():
    f = find()
    if not f:
        print("No cooler's screen is connected.")
        return 1
    card, conn, name = f
    lent, why = offers()
    d = driver(card)
    v = read('/sys/module/nvidia/version').strip()
    can = bool(lent and conn in lent and d.get('atomic') and d.get('planes') and d.get('engines', 0) >= 2)
    print("The cooler's screen: %s on %s (%s)%s" % (name, conn, card, ', Nvidia driver ' + v if v else ''))
    print('The desktop offers to lend: %s' % (', '.join(lent) if lent else 'nothing (%s)' % why if why else 'nothing'))
    print('The driver: %s' % json.dumps(d))
    b = before()
    print("Borrowed before, in Game Mode: %s" % ('' if b else 'nothing in the log'))
    for x in b:
        print('   ' + x[:220])
    print('So: ' + ('everything that can be seen says yes; only a real try can show the driver agreeing.' if can else
                     "it can't be lent now: see the lines above."))
    return 0 if can else 1


if __name__ == '__main__':
    sys.exit(main())

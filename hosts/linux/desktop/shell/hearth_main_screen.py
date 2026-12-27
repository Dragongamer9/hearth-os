"""Which screen is the main one (the owner, Dec 3, 2026: "I need my tv as my main monitor"), for Mantel, Settings ›
Display and Game Mode alike.

Your pick (Settings › Display › Make this the main screen) is kept in ~/.config/nimbus/screens.json as
{"main": {"name", "model", "serial"}}: found again by model and serial when the screen moves to another port, else by its
port. Without a pick, or when that screen isn't plugged in: the first screen that isn't a cooler's or a case's little
screen (an AIO's LCD is a real DisplayPort monitor, like the Corsair Nautilus LCD), external ones before a built-in one.
A cooler screen is never the main screen, a desktop or Game Mode's screen: it's left for the cooler screen app.
Reads only; the pick is written by hearth-screens main (one key, merged, atomic, .bak).
"""
import json
import os
import re

# Little screens on coolers, fans and cases: they're DisplayPort or HDMI monitors with names like these.
COOLER_RE = re.compile(r'nautilus\s*lcd|elite\s*lcd|lcd\s*cap|capellix|kraken|titan.*lcd|icue.*lcd|lian\s*li.*lcd|'
                       r'hydroshift|galahad.*lcd|aio\s*lcd|turzx|sensor\s*panel', re.I)
SCREENS = os.path.join(os.environ.get('XDG_CONFIG_HOME') or os.path.expanduser('~/.config'), 'nimbus', 'screens.json')


def is_cooler(*names):
    return any(n and COOLER_RE.search(str(n)) for n in names)


def saved_main(path=None):
    try:
        with open(path or SCREENS) as f:
            m = json.load(f).get('main')
    except (OSError, ValueError, AttributeError):
        return None
    return m if isinstance(m, dict) and (m.get('name') or m.get('model')) else None


def pick(screens, path=None):
    """screens: [{name, model, serial, internal, description}] in the system's order. The main one's name, or ''."""
    if not screens:
        return ''
    usable = [s for s in screens if not is_cooler(s.get('model'), s.get('description'))]
    m = saved_main(path)
    if m:
        if m.get('model'):
            # (The serial as the desktop and the kernel spell it can differ: the model alone when no serial matches.)
            same = [s for s in usable if (s.get('model') or '') == m['model'] and (not m.get('serial') or (s.get('serial') or '') == m['serial'])] \
                or [s for s in usable if (s.get('model') or '') == m['model']]
            if len(same) == 1 or (same and not m.get('name')):
                return same[0]['name']
            if same:
                return next((s['name'] for s in same if s['name'] == m.get('name')), same[0]['name'])
        if any(s['name'] == m.get('name') for s in usable):
            return m['name']
    if not usable:
        return screens[0]['name']
    usable = sorted(usable, key=lambda s: bool(s.get('internal')))
    return usable[0]['name']


# ------------------------------------------------------------------ the cooler's screen and "screen off when idle"
#
# Settings › Power's "Turn the screen off after" and Server mode's dark screen turn the screens off with
# hearth-screen-power. A cooler's little screen stays on then (the owner's PC, Dec 17, 2026: DP-3, his Nautilus LCD,
# kept going dark), unless you choose otherwise in Hearth Cooler Screen or Settings › Hearth › Cooler screen ("Turn off
# with the other screens when the PC is idle", cooler-screen.json "offIdle", off unless you turn it on). Read only.

SYS_DRM = os.environ.get('HEARTH_SCREENS_SYS', '/sys/class/drm')
COOLER_CONF = os.path.join(os.environ.get('XDG_CONFIG_HOME') or os.path.expanduser('~/.config'), 'nimbus', 'cooler-screen.json')


def edid_name(edid):
    """The monitor name an EDID gives (its 0xFC descriptor), or ''."""
    if len(edid or b'') < 128:
        return ''
    for k in range(4):
        o = 54 + 18 * k
        if edid[o] == 0 and edid[o + 1] == 0 and edid[o + 3] == 0xFC:
            return edid[o + 5:o + 18].split(b'\n')[0].decode('ascii', 'replace').strip()
    return ''


def coolers(sys_drm=None):
    """The connector names (DP-3) of the coolers' screens plugged in now, from the kernel (no compositor needed)."""
    out = []
    base = sys_drm or SYS_DRM
    try:
        names = sorted(os.listdir(base))
    except OSError:
        return out
    for n in names:
        if '-' not in n:
            continue
        d = os.path.join(base, n)
        try:
            with open(os.path.join(d, 'status')) as f:
                if f.read().strip() != 'connected':
                    continue
            with open(os.path.join(d, 'edid'), 'rb') as f:
                edid = f.read()
        except OSError:
            continue
        if is_cooler(edid_name(edid)):
            out.append(n.split('-', 1)[1])        # card0-DP-3 -> DP-3, as wlopm and wlr-randr name it
    return out


def cooler_off_when_idle(path=None):
    """Your choice: the cooler's screen goes off with the others when the PC is idle (off unless you turned it on). A file
    that can't be read counts as off: the screen stays on, nothing is written."""
    try:
        with open(path or COOLER_CONF) as f:
            v = json.load(f)
        return isinstance(v, dict) and v.get('offIdle') is True
    except (OSError, ValueError):
        return False


def idle_exempt(sys_drm=None, conf=None):
    """The screens that stay on when the screens go off for idle."""
    return [] if cooler_off_when_idle(conf) else coolers(sys_drm)


if __name__ == '__main__':
    import sys
    if sys.argv[1:] == ['idle-exempt']:
        print(' '.join(idle_exempt()))
    elif sys.argv[1:] == ['coolers']:
        print(' '.join(coolers()))
    else:
        print('usage: hearth_main_screen.py idle-exempt | coolers', file=sys.stderr)
        sys.exit(2)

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

"""hearth-screens on Firebox: HDR, variable refresh, tearing, and each full-screen game's choice.

What you kept is in screens.json's "firebox" ({"screens": {"DP-1": {"hdr", "sdr", "vrr"}}, "tearing", "games": {app id:
{"mode": "smooth" | "fast", "title"}}}), apart from KWin's old settings, so nothing you once chose there comes on by
itself here. Firebox reads it as ~/.config/hearth/firebox-display.conf, written from it. A change that waits for "Keep
these settings?" goes to $XDG_RUNTIME_DIR/firebox-display.try with the time it ends: Firebox goes back by itself then,
even if Settings is gone. What's really on is read from Firebox's own $XDG_RUNTIME_DIR/firebox-display.json, never
guessed: no file from a running Firebox means it can't be done here, with why.
"""
import json
import os
import signal
import time
import zlib

import hearth_settings_io as io

SDR = 203                       # nits; what ordinary white is on an HDR screen (BT.2408)
TRIAL = 25                      # seconds: longer than Settings' own 15, which puts it back first
VRR = ('automatic', 'never', 'always')
VRR_WORD = {'automatic': 'games', 'never': 'never', 'always': 'always'}
MODES = ('auto', 'smooth', 'fast')
KEYS = ('hdr', 'sdrBrightness', 'vrr')
NEEDS = 'Needs Firebox (Settings › Hearth › Firebox)'
NEEDS_NEWER = "Needs the newest Firebox: get the Session update in the Hearth Store, then sign out and in"
HDR_WHY = {
    'screen-cant': "This screen can't show HDR",
    'graphics-cant': "This PC's graphics can't draw HDR on the desktop",
    'failed': "The screen didn't take the HDR picture, so it went back to the normal one. You can try again",
    'blocked': "Left off this time: the last start with HDR didn't finish. Turn it on again to try",
}


def _runtime(name):
    return os.path.join(os.environ.get('XDG_RUNTIME_DIR') or '/run/user/%d' % os.getuid(), name)


def conf_path():
    return os.path.join(os.environ.get('XDG_CONFIG_HOME') or os.path.expanduser('~/.config'), 'hearth', 'firebox-display.conf')


def _is_firebox(pid):
    try:
        with open('/proc/%d/comm' % int(pid), encoding='utf-8') as f:
            return f.read().strip() == 'firebox'
    except (OSError, ValueError, TypeError):
        return False


def state():
    """What Firebox says is on now, or None when no Firebox that can do this is running."""
    try:
        with open(_runtime('firebox-display.json'), encoding='utf-8') as f:
            s = json.load(f)
    except (OSError, ValueError):
        return None
    return s if isinstance(s, dict) and isinstance(s.get('screens'), dict) and _is_firebox(s.get('pid')) else None


def why_not(s):
    if s:
        return ''
    return NEEDS_NEWER if os.environ.get('HEARTH_WM', '').strip().lower() == 'firebox' else NEEDS


def fill(outs, s=None):
    """Each screen's hdr, sdrBrightness and vrr as they are right now."""
    s = s or state()
    for o in outs:
        one = (s or {}).get('screens', {}).get(o.get('name'))
        if not one:
            why = why_not(s) or 'This screen is off'
            o['hdr'] = {'capable': False, 'on': False, 'why': why}
            o['vrr'] = {'capable': False, 'policy': 'never', 'why': why}
            continue
        word = one.get('hdr')
        o['hdr'] = {'capable': word not in ('screen-cant', 'graphics-cant'), 'on': word == 'on', 'why': HDR_WHY.get(word, '')}
        o['sdrBrightness'] = int(one.get('sdr') or SDR)
        can = bool(one.get('vrrCan'))
        o['vrr'] = {'capable': can, 'policy': one.get('vrr') if one.get('vrr') in VRR else 'automatic', 'now': bool(one.get('vrrNow')),
                    'why': '' if can else "This screen can't follow a game's frame rate"}
    return outs


# ------------------------------------------------------------------ what's kept, and what Firebox reads

def kept(saved_path):
    d = io.load_json(saved_path, {}, repair=False) if os.path.exists(saved_path) else {}
    f = d.get('firebox') if isinstance(d.get('firebox'), dict) else {}
    screens = f.get('screens') if isinstance(f.get('screens'), dict) else {}
    games = f.get('games') if isinstance(f.get('games'), dict) else {}
    return {'screens': {n: dict(e) for n, e in screens.items() if isinstance(e, dict)}, 'tearing': f.get('tearing') is not False,
            'games': {a: dict(g) for a, g in games.items() if isinstance(g, dict) and g.get('mode') in MODES[1:]}}


def body(want):
    """Firebox's lines (display-policy.h) for WANT, the same for the same choices."""
    lines = ['tearing=' + ('asked' if want.get('tearing', True) else 'off')]
    for name in sorted(want['screens']):
        e = want['screens'][name]
        if not name or any(c.isspace() for c in name):
            continue
        lines.append('screen %s hdr=%s sdr=%d vrr=%s' % (name, 'on' if e.get('hdr') else 'off', int(e.get('sdr') or SDR), VRR_WORD.get(e.get('vrr'), 'games')))
    for app in sorted(want['games']):
        if app and '\n' not in app and '\r' not in app:
            lines.append('game=%s %s' % (want['games'][app]['mode'], app))
    return ''.join(x + '\n' for x in lines)


def _rev(text):
    return '%d-%08x' % (int(time.time() * 1000), zlib.crc32(text.encode()))


def _same(path, text):
    try:
        with open(path, encoding='utf-8') as f:
            return ''.join(x for x in f if not x.startswith(('rev=', '#', 'until='))) == text
    except OSError:
        return False


def write_conf(want):
    """firebox-display.conf from what's kept; its rev, or '' when it already says so."""
    text = body(want)
    path = conf_path()
    if _same(path, text):
        return ''
    os.makedirs(os.path.dirname(path), exist_ok=True)
    rev = _rev(text)
    io.write_text(path, '# Written by Hearth Settings (hearth-screens) from screens.json\nrev=%s\n%s' % (rev, text), mode=0o644)
    return rev


def _drop_trial():
    try:
        os.unlink(_runtime('firebox-display.try'))
        return True
    except OSError:
        return False


def _trial():
    """The change that waits for Keep: {'screens', 'tearing', 'games'}, or None."""
    try:
        with open(_runtime('firebox-display.try.json'), encoding='utf-8') as f:
            t = json.load(f)
    except (OSError, ValueError):
        return None
    return t if os.path.exists(_runtime('firebox-display.try')) and t.get('until', 0) > time.time() else None


def tell(rev, wait=4.0):
    """Firebox reads its settings again; what it says once it has (REV), or as it is after WAIT seconds."""
    s = state()
    if not s:
        return None
    try:
        os.kill(int(s['pid']), signal.SIGHUP)
    except OSError:
        return None
    end = time.time() + wait
    while time.time() < end:
        time.sleep(0.05)
        s = state()
        if s and (not rev or s.get('rev') == rev):
            break
    return s


def _changed(base, changes):
    want = json.loads(json.dumps(base))
    for name, e in changes.items():
        cur = want['screens'].setdefault(name, {})
        if 'hdr' in e:
            cur['hdr'] = bool(e['hdr'])
        if e.get('sdrBrightness'):
            cur['sdr'] = max(80, min(500, int(e['sdrBrightness'])))
        if e.get('vrr') in VRR:
            cur['vrr'] = e['vrr']
    return want


def split(outs):
    """({screen: what Firebox does}, {screen: the rest, for wlr-randr})"""
    ours, rest = {}, {}
    for name, e in outs.items():
        mine = {k: v for k, v in e.items() if k in KEYS}
        other = {k: v for k, v in e.items() if k not in KEYS}
        if mine:
            ours[name] = mine
        if other:
            rest[name] = other
    return ours, rest


def refuse(ours, live):
    """Why a change can't be done on these screens (as fill left them), or ''. Putting back "off" is always fine."""
    for name, e in ours.items():
        o = next((x for x in live if x.get('name') == name), None)
        if not o:
            return 'There is no screen called %s now.' % name
        if e.get('hdr') and not o['hdr']['capable']:
            return 'HDR: %s.' % o['hdr'].get('why', NEEDS)
        if 'vrr' in e and e['vrr'] not in VRR:
            return 'Unknown VRR setting %s' % e['vrr']
        if e.get('vrr') == 'always' and not o['vrr']['capable']:
            return 'Variable refresh rate: %s.' % o['vrr'].get('why', NEEDS)
    return ''


def problem_of(ours, s):
    for name, e in ours.items():
        word = (s or {}).get('screens', {}).get(name, {}).get('hdr')
        if e.get('hdr') and word != 'on':
            return HDR_WHY.get(word, "Firebox didn't answer, so HDR stays off. Try again") + '.'
    return ''


def try_out(ours, saved_path):
    """Change it now, not kept: Firebox itself goes back after TRIAL seconds. The problem, or ''."""
    if not state():
        return ''                   # only "off" gets here without Firebox (refuse), and it is off
    have = kept(saved_path)
    want = _changed(_trial() or have, ours)
    want = {k: want[k] for k in ('screens', 'tearing', 'games')}
    if body(_changed(want, {})) == body(_changed(have, {n: {} for n in want['screens']})):
        rev = ''                    # what's kept: the trial just ends
        _drop_trial()
    else:
        text = body(want)
        rev, until = _rev(text), int(time.time()) + TRIAL
        io.write_text(_runtime('firebox-display.try.json'), json.dumps(dict(want, until=until)), mode=0o600)
        io.write_text(_runtime('firebox-display.try'), 'rev=%s\nuntil=%d\n%s' % (rev, until, text), mode=0o600)
    s = tell(rev)
    time.sleep(0.2)                 # the picture with it is on its way: a refusal is known by then
    return problem_of(ours, state() or s)


def keep(names, saved_path, now=None):
    """What's being tried on these screens (or NOW, changed at once) is yours from now on."""
    t = _trial()
    ours = now or {}
    if t:
        s = (state() or {}).get('screens', {})
        for n in names:
            e = t['screens'].get(n)
            if e is not None:
                on = bool(e.get('hdr')) and s.get(n, {}).get('hdr') == 'on'
                ours[n] = dict({'hdr': on, 'sdrBrightness': e.get('sdr') or SDR, 'vrr': e.get('vrr') or 'automatic'}, **ours.get(n, {}))
    if ours:
        save(lambda f: f.update(screens=_changed({'screens': f.get('screens') or {}}, ours)['screens']), saved_path)
    _drop_trial()
    if ours or t:
        rev = write_conf(kept(saved_path))
        return tell(rev)
    return None


def save(change, saved_path):
    def into(d):
        f = d.get('firebox') if isinstance(d.get('firebox'), dict) else {}
        change(f)
        d['firebox'] = f
        d['version'] = 1
    os.makedirs(os.path.dirname(saved_path), exist_ok=True)
    io.update_json(saved_path, into)


def set_tearing(on, saved_path):
    save(lambda f: f.update(tearing=bool(on)), saved_path)
    tell(write_conf(kept(saved_path)))


def set_game(app, mode, title, saved_path):
    """This game: smooth, fast (fastest response) or auto (what the game asks for)."""
    if not app or mode not in MODES or len(app.encode()) > 95 or '\n' in app or '\r' in app:
        raise ValueError("That game can't be set.")

    def change(f):
        games = f.setdefault('games', {})
        if mode == 'auto':
            games.pop(app, None)
        else:
            games[app] = {'mode': mode, 'title': title or games.get(app, {}).get('title') or app}
    save(change, saved_path)
    tell(write_conf(kept(saved_path)))


def full_screen(saved_path, s=None):
    """Settings › Gaming's full-screen games: the ones you chose for, and those that were full screen this sign-in."""
    s = s or state()
    have = kept(saved_path)
    now = {e.get('game') for e in (s or {}).get('screens', {}).values()} - {'', None}
    games = {a: {'id': a, 'title': g.get('title') or a, 'choice': g['mode'], 'now': a in now} for a, g in have['games'].items()}
    for g in (s or {}).get('seen') or []:
        if isinstance(g, dict) and g.get('id') and g['id'] not in games:
            games[g['id']] = {'id': g['id'], 'title': g.get('title') or g['id'], 'choice': 'auto', 'now': g['id'] in now}
    return {'capable': s is not None, 'why': why_not(s), 'tearing': have['tearing'],
            'games': sorted(games.values(), key=lambda g: (not g['now'], g['title'].lower()))}


def at_start(saved_path):
    """Firebox's file is there and says what's kept (it's only a copy)."""
    have = kept(saved_path)
    if have['screens'] or have['games'] or not have['tearing'] or os.path.exists(conf_path()):
        rev = write_conf(have)
        if rev:
            tell(rev)

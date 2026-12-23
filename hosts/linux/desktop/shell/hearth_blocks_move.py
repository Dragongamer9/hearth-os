#!/usr/bin/python3
"""hearth-blocks-move: the ONE-TIME move of every old block layout into the one block format (the Mantel overhaul,
approved Dec 12, 2026; blocks.js has the format, docs/BLOCKS.md the design).

Moved, each once, into ~/.config/nimbus/blocks.json (merged in, atomic, a .bak kept: hearth_settings_io):
  ~/.config/nimbus/widgets.json            the 1.14 desktop widgets (and the bar's), per room (their "activity")
  ~/.local/share/nimbus/screen.json        Build anything's whole-screen desktop (Desk's desktop)
  ~/.local/share/nimbus/lock-screen.json   the lock screen's blocks
  ~/.config/nimbus/bar.json                the bar's items and extra panels (kept as they are, on the bar surface)
  ~/.config/nimbus/apps/<app>.json         an app's own layout (layout.blocks.<page>)
  ~/.config/nimbus/game-mode-ui.json       Game Mode's blocks (its "nimbus.gmblocks")

Red flag 9, the owner's rules for this move:
  * The old files are KEPT: never deleted, never changed. Each gets a copy beside it, FILE.pre-blocks.bak, made before
    anything is written. Old Mantels and the Rust apps go on reading them.
  * No widget is lost: every entry moves, with the record it came from kept in its "from" (a type this Mantel can't
    draw becomes a "kept" block that keeps everything it had).
  * A file that can't be read is left alone: not moved, not marked as moved, never written over (it is tried again
    next time). If blocks.json itself can't be read, nothing at all is written.
  * Once: blocks.json's "moved" says which files moved and when; a moved file is never moved again, so your changes
    after the move are never undone by it.

  hearth_blocks_move.py run      move what hasn't moved yet; prints {"moved": [...], "skipped": [...], "blocks": n}
  hearth_blocks_move.py plan     the same, but writes nothing (what it would do)
Python standard library only.
"""
import json
import os
import re
import shutil
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import hearth_settings_io as io  # noqa: E402

# blocks.js's grid (fit()): kept the same here; test_blocks.py checks they agree.
GAP = 16
GRID = {'snug': 92, 'roomy': 124}
OLD_SCREEN = (1920, 1080)
OLD_INSETS = {'top': 0, 'bottom': 72, 'left': 0, 'right': 0}

# blocks.js's CATALOG, the part the move needs: the 1.14 widget each block grew from, and Build anything's names.
WIDGET = {'clock': 'clock', 'weather': 'weather', 'calendar': 'calendar', 'monitor': 'thispc', 'media': 'media', 'folder': 'folder',
          'photos': 'photos', 'timer': 'timer', 'quicknotes': 'fixlist', 'notes': 'note', 'battery': 'battery', 'apps': 'apps',
          'news': 'news', 'web': 'web', 'calc': 'calc', 'colour': 'colour', 'keys': 'keys', 'windowlist': 'windowlist', 'pager': 'pager'}
LEGACY = {'clock': 'clock', 'weather': 'weather', 'media': 'media', 'music': 'media', 'downloads': 'downloads', 'hero': 'continue',
          'tilerow': 'continue', 'iconrow': 'continue', 'play': 'continue', 'notes': 'fixlist', 'list': 'fixlist', 'text': 'note',
          'friends': 'friends', 'profile': 'friends', 'battery': 'battery', 'status': 'battery', 'tabs': 'apps', 'guide': 'apps',
          'dock': 'apps', 'bar': 'apps', 'windows': 'apps', 'own': 'own', 'widget': 'weather', 'qa': 'kept'}


def fit(w, h, density='snug', ins=None):
    ins = ins or {}
    aw = max(200, w - ins.get('left', 0) - ins.get('right', 0) - 2 * GAP)
    ah = max(160, h - ins.get('top', 0) - ins.get('bottom', 0) - 2 * GAP)
    target = GRID['roomy' if density == 'roomy' else 'snug']
    cols = max(4, (aw + GAP) // (target + GAP))
    rows = max(3, (ah + GAP) // (target + GAP))
    cell = int(min((aw + GAP) / cols, (ah + GAP) / rows) - GAP)
    gw, gh = cols * (cell + GAP) - GAP, rows * (cell + GAP) - GAP
    return {'cols': int(cols), 'rows': int(rows), 'cell': cell, 'gap': GAP,
            'x0': round(ins.get('left', 0) + GAP + (aw - gw) / 2), 'y0': round(ins.get('top', 0) + GAP + (ah - gh) / 2)}


def num(v, d=0):
    return v if isinstance(v, (int, float)) and not isinstance(v, bool) else d


def cells_from_px(x, y, w, h, g):
    step = g['cell'] + g['gap']
    cx = max(0, min(g['cols'] - 1, round((num(x) - g['x0']) / step)))
    cy = max(0, min(g['rows'] - 1, round((num(y) - g['y0']) / step)))
    cw = max(1, min(g['cols'] - cx, round((num(w, 300) + g['gap']) / step)))
    ch = max(1, min(g['rows'] - cy, round((num(h, 200) + g['gap']) / step)))
    return cx, cy, cw, ch


def cells_from_grid(b, cols0, rows0, g):
    sx, sy = g['cols'] / max(1, cols0), g['rows'] / max(1, rows0)
    cx = max(0, min(g['cols'] - 1, round(num(b.get('x')) * sx)))
    cy = max(0, min(g['rows'] - 1, round(num(b.get('y')) * sy)))
    cw = max(1, min(g['cols'] - cx, round(num(b.get('w'), 4) * sx)))
    ch = max(1, min(g['rows'] - cy, round(num(b.get('h'), 2) * sy)))
    return cx, cy, cw, ch


def key(room, surface, bid):
    return 'b:%s|%s|%s' % (room or 'default', surface, bid)


def skey(room, surface):
    return 's:%s|%s' % (room or 'default', surface)


def clean_id(s):
    s = ''.join(c if c.isalnum() or c in '-_.' else '-' for c in str(s))
    return s or 'x'


def read_strict(path):
    """(object, state): state is 'missing', 'ok' or 'unreadable' (never repaired or written here)."""
    try:
        with open(path, 'rb') as f:
            raw = f.read()
    except FileNotFoundError:
        return None, 'missing'
    except OSError:
        return None, 'unreadable'
    try:
        o = json.loads(raw.decode('utf-8'))
    except (ValueError, UnicodeDecodeError):
        return None, 'unreadable'
    return (o, 'ok') if isinstance(o, dict) else (None, 'unreadable')


# ---------------------------------------------------------------- each old file → entries for blocks.json
def from_widgets(o, name):
    g = fit(*OLD_SCREEN, 'snug', OLD_INSETS)
    out, order = {}, {}
    for k, rec in o.items():
        if not k.startswith('w:'):
            continue
        wid = clean_id(k[2:])
        rec = rec if isinstance(rec, dict) else {'value': rec}
        kind = WIDGET.get(rec.get('type'), 'kept')
        room = rec.get('activity') if isinstance(rec.get('activity'), str) and rec.get('activity') else 'default'
        place = 'bar' if rec.get('place') == 'bar' else 'desktop'
        if place == 'bar':
            n = order.get((room, 'bar'), 0)
            order[(room, 'bar')] = n + 1
            cx, cy, cw, ch = num(rec.get('order'), n), 0, 1, 1
        else:
            cx, cy, cw, ch = cells_from_px(rec.get('x'), rec.get('y'), rec.get('w'), rec.get('h'), g)
        e = {'kind': kind, 'page': 0, 'x': int(cx), 'y': int(cy), 'w': int(cw), 'h': int(ch),
             'cfg': rec.get('cfg') if isinstance(rec.get('cfg'), dict) else {}, 'from': {'file': name, 'key': k, 'rec': rec}}
        if place == 'desktop':
            # 1.14 widgets were free: they may overlap. They keep floating where they were until you move them.
            e['float'] = True
            if isinstance(rec.get('screen'), str) and rec.get('screen'):
                e['cfg'] = dict(e['cfg'], screen=rec['screen'])
        out[key(room, place, 'w-' + wid)] = e
    return out


def from_screen(o, name, surface, room='default'):
    lay = o.get('screen') if isinstance(o.get('screen'), dict) else (o if isinstance(o.get('blocks'), list) else None)
    out = {}
    meta = {k: v for k, v in o.items() if k != 'screen'}
    if lay is None:
        if meta:
            out[skey(room, surface)] = {'pages': 1, 'density': 'snug', 'from': {'file': name, 'rec': meta}}
        return out
    grid = lay.get('grid') if isinstance(lay.get('grid'), dict) else {}
    cols0, rows0 = num(grid.get('cols'), 24) or 24, num(grid.get('rows'), 14) or 14
    g = fit(*OLD_SCREEN, 'snug', {'top': 0, 'bottom': 0, 'left': 0, 'right': 0})
    for i, b in enumerate(lay.get('blocks') or []):
        if not isinstance(b, dict):
            b = {'value': b}
        bid = clean_id(b.get('id') or 'b%d' % i)
        cx, cy, cw, ch = cells_from_grid(b, cols0, rows0, g)
        kind = LEGACY.get(b.get('block'), 'kept')
        cfg = {k: v for k, v in b.items() if k not in ('id', 'block', 'x', 'y', 'w', 'h')}
        out[key(room, surface, bid)] = {'kind': kind, 'page': 0, 'x': int(cx), 'y': int(cy), 'w': int(cw), 'h': int(ch), 'float': True,
                                        'cfg': cfg, 'from': {'file': name, 'key': 'blocks[%d]' % i, 'rec': b}}
    rest = {k: v for k, v in lay.items() if k not in ('blocks',)}
    out[skey(room, surface)] = {'pages': 1, 'density': 'snug', 'screen': rest, 'from': {'file': name, 'rec': meta}}
    return out


def from_bar(o, name):
    keep = {k: v for k, v in o.items()}
    return {skey('default', 'bar'): {'pages': 1, 'density': 'snug', 'bar': keep, 'from': {'file': name}}} if keep else {}


def from_app(o, name, app):
    out = {}
    lay = o.get('layout') if isinstance(o.get('layout'), dict) else {}
    pages = lay.get('blocks') if isinstance(lay.get('blocks'), dict) else {}
    for page, blocks in pages.items():
        if not isinstance(blocks, dict):
            continue
        surf = 'app.%s.%s' % (clean_id(app), clean_id(page))
        for bid, b in blocks.items():
            b = b if isinstance(b, dict) else {'value': b}
            # an app's own parts, on the app's own grid (24 × 24 for Mantel's, 12 for the Rust apps')
            out[key('*', surf, clean_id(bid))] = {'kind': 'kept', 'page': 0, 'x': int(num(b.get('x'))), 'y': int(num(b.get('y'))),
                                                   'w': int(max(1, num(b.get('w'), 1))), 'h': int(max(1, num(b.get('h'), 1))),
                                                   'cfg': {'part': bid, 'hidden': b.get('hidden') is True},
                                                   'from': {'file': name, 'key': 'layout.blocks.%s.%s' % (page, bid), 'rec': b}}
    return out


def from_gamemode(o, name):
    out = {}
    v = o.get('nimbus.gmblocks')
    if isinstance(v, str):
        try:
            v = json.loads(v)
        except ValueError:
            v = None
    if not isinstance(v, dict):
        return out
    pages = v.get('pages') if isinstance(v.get('pages'), dict) else v
    g = fit(*OLD_SCREEN, 'snug', {'top': 0, 'bottom': 0, 'left': 0, 'right': 0})
    for page in ('home', 'library', 'quick'):
        blocks = pages.get(page)
        if not isinstance(blocks, list):
            continue
        for i, b in enumerate(blocks):
            b = b if isinstance(b, dict) else {'value': b}
            bid = clean_id(b.get('id') or 'b%d' % i)
            cx, cy, cw, ch = cells_from_grid(b, 24, 14, g)
            cfg = {k: x for k, x in b.items() if k not in ('id', 'block', 'x', 'y', 'w', 'h')}
            out[key('*', 'gamemode.' + page, bid)] = {'kind': LEGACY.get(b.get('block'), 'kept'), 'page': 0, 'x': int(cx), 'y': int(cy),
                                                     'w': int(cw), 'h': int(ch), 'float': True, 'cfg': cfg,
                                                     'from': {'file': name, 'key': '%s[%d]' % (page, i), 'rec': b}}
    return out


def sources(home):
    cfg = os.environ.get('XDG_CONFIG_HOME') or os.path.join(home, '.config')
    share = os.path.join(home, '.local', 'share', 'nimbus')
    nim = os.path.join(cfg, 'nimbus')
    out = [('widgets.json', os.path.join(nim, 'widgets.json'), lambda o, n: from_widgets(o, n)),
           ('screen.json', os.path.join(share, 'screen.json'), lambda o, n: from_screen(o, n, 'desktop')),
           ('lock-screen.json', os.path.join(share, 'lock-screen.json'), lambda o, n: from_screen(o, n, 'lock')),
           ('bar.json', os.path.join(nim, 'bar.json'), lambda o, n: from_bar(o, n)),
           ('game-mode-ui.json', os.path.join(nim, 'game-mode-ui.json'), lambda o, n: from_gamemode(o, n))]
    apps = os.path.join(nim, 'apps')
    if os.path.isdir(apps):
        for f in sorted(os.listdir(apps)):
            if f.endswith('.json'):
                app = f[:-5]
                out.append(('apps/' + f, os.path.join(apps, f), lambda o, n, a=app: from_app(o, n, a)))
    return nim, out


def keep_copy(path):
    """FILE.pre-blocks.bak, made once (the old file itself is never touched)."""
    dest = path + '.pre-blocks.bak'
    if not os.path.exists(dest):
        tmp = dest + '.tmp'
        shutil.copy2(path, tmp)
        with open(tmp, 'rb') as f:
            os.fsync(f.fileno())
        os.replace(tmp, dest)
    return dest


def run(home=None, write=True):
    home = home or os.environ.get('HOME') or os.path.expanduser('~')
    nim, srcs = sources(home)
    target = os.path.join(nim, 'blocks.json')
    cur, state = read_strict(target)
    if state == 'unreadable':
        return {'moved': [], 'skipped': [], 'blocks': 0, 'error': "blocks.json couldn't be read, so nothing was moved or written"}
    cur = cur or {}
    moved = dict(cur.get('moved')) if isinstance(cur.get('moved'), dict) else {}
    changes, did, skipped, n = {}, [], [], 0
    for name, path, conv in srcs:
        if name in moved:
            continue
        o, st = read_strict(path)
        if st == 'missing':
            continue
        if st == 'unreadable':
            skipped.append({'file': name, 'why': "couldn't be read; left as it is, tried again next time"})
            continue
        entries = conv(o, name)
        for k, v in entries.items():
            if k in cur or k in changes:      # already there (made after an earlier move): yours wins
                continue
            changes[k] = v
            n += k.startswith('b:')
        if write:
            keep_copy(path)
        moved[name] = time.strftime('%Y-%m-%dT%H:%M:%S')
        did.append(name)
    if write and did:
        changes['moved'] = moved
        os.makedirs(nim, exist_ok=True)
        io.merge_json(target, changes)
    return {'moved': did, 'skipped': skipped, 'blocks': n}


def sync(name, obj, home=None, room='default'):
    """Write-through (item 22): an old file that still has its own writer (the lock screen's hearth-lockscreen keep /
    match / plain) was just written as OBJ; the same into blocks.json, so the lock screen (which reads blocks.json once
    the file moved) shows it. Only once NAME has moved, only when blocks.json can be read, only keys that differ; the
    surface's blocks that OBJ no longer has are taken out. A file with no screen in it changes only the surface's own
    record (on, match), never the blocks Mantel's editor made. Also when the surface is in blocks.json already though NAME
    never moved (there was no old file): it's what's read, so it has to follow. ROOM: a room's own lock screen, which is
    only in blocks.json, so it's written there whatever moved."""
    home = home or os.environ.get('HOME') or os.path.expanduser('~')
    nim, srcs = sources(home)
    conv = next((c for n, _p, c in srcs if n == name), None)
    target = os.path.join(nim, 'blocks.json')
    cur, state = read_strict(target)
    if conv is None or state == 'unreadable':
        return {'ok': False, 'changed': 0}
    cur = cur or {}
    new = conv(obj if isinstance(obj, dict) else {}, name)
    if room != 'default':
        new = {re.sub(r'^([bs]):default\|', lambda m: '%s:%s|' % (m.group(1), room), k): v for k, v in new.items()}
    else:
        moved = isinstance(cur.get('moved'), dict) and name in cur['moved']
        kept = [k[2:] for k in new if k.startswith('s:')]
        there = any(k == 's:' + sk or k.startswith('b:' + sk + '|') for k in cur for sk in kept)
        if not moved and not there:
            return {'ok': False, 'changed': 0}
    surfs = set()
    for k in new:
        sk = k[2:] if k.startswith('s:') else k[2:].rsplit('|', 1)[0]
        surfs.add(sk)
    has_blocks = any(k.startswith('b:') for k in new) or isinstance(obj.get('screen') if isinstance(obj, dict) else None, dict)
    changes = {k: v for k, v in new.items() if cur.get(k) != v}
    if has_blocks:
        for k in cur:
            if k.startswith('b:') and k[2:].rsplit('|', 1)[0] in surfs and k not in new:
                changes[k] = None
    if changes:
        io.merge_json(target, changes)
    return {'ok': True, 'changed': len(changes)}


def main(argv):
    if len(argv) < 2 or argv[1] not in ('run', 'plan'):
        print(__doc__)
        return 2
    print(json.dumps(run(write=argv[1] == 'run')))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))

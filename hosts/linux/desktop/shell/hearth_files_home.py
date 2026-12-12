"""Hearth Files' Home made of blocks (the Mantel overhaul, desk-10; docs/mockups/checklists/mantel-overhaul.md).

  hearth-files home-blocks     what Files' own blocks show, in one go: Quick access, the drive (free of total and what
                               uses it), Recent, New pictures (since you last looked), Tagged, Network places, Bin
  hearth-files pictures-seen   you looked at your new pictures: New pictures counts from now

Reads only, except pictures-seen, which writes one small file of its own (~/.local/state/hearth/pictures-seen, an
atomic write). Every part that can't be read says so (an "error" beside it) instead of failing the others (red flag 22).
"""
import json
import os
import time

COMMANDS = ('home-blocks', 'pictures-seen')
PICS = ('.png', '.jpg', '.jpeg', '.webp', '.gif', '.avif', '.heic', '.bmp')
WEEK = 7 * 24 * 3600


def _seen_file(hf):
    base = os.environ.get('XDG_STATE_HOME') or os.path.join(hf.home(), '.local', 'state')
    return os.path.join(base, 'hearth', 'pictures-seen')


def _seen_at(hf):
    try:
        with open(_seen_file(hf)) as fh:
            return float(fh.read().strip())
    except (OSError, ValueError):
        return time.time() - WEEK           # never looked: the last week's


def pictures_seen(hf, now=None):
    f = _seen_file(hf)
    os.makedirs(os.path.dirname(f), exist_ok=True)
    tmp = f + '.tmp'
    with open(tmp, 'w') as fh:
        fh.write('%.3f\n' % (now if now is not None else time.time()))
    os.replace(tmp, f)
    return {'ok': True}


def size_of(path, deadline):
    """A folder's size, walked until DEADLINE (time.monotonic()); None when it took too long or can't be read."""
    total = 0
    stack = [path]
    while stack:
        if time.monotonic() > deadline:
            return None
        d = stack.pop()
        try:
            with os.scandir(d) as it:
                for e in it:
                    try:
                        if e.is_symlink():
                            continue
                        if e.is_dir():
                            stack.append(e.path)
                        else:
                            total += e.stat().st_blocks * 512
                    except OSError:
                        pass
        except OSError:
            if d == path:
                return None
    return total


def new_pictures(folder, since, limit=6, deadline=None):
    found = []
    stack = [(folder, 0)]
    while stack:
        if deadline and time.monotonic() > deadline:
            break
        d, depth = stack.pop()
        try:
            with os.scandir(d) as it:
                for e in it:
                    if e.name.startswith('.'):
                        continue
                    try:
                        if e.is_dir(follow_symlinks=False):
                            if depth < 2:
                                stack.append((e.path, depth + 1))
                        elif e.name.lower().endswith(PICS):
                            m = e.stat().st_mtime
                            if m > since:
                                found.append((m, e.path))
                    except OSError:
                        pass
        except OSError:
            pass
    found.sort(reverse=True)
    return {'count': len(found), 'files': [p for _, p in found[:limit]], 'folder': folder}


def home_blocks(hf):
    out = {}
    places = []
    try:
        r = hf.places()
        places = r.get('places', []) if isinstance(r, dict) else list(r or [])
    except Exception as e:                  # noqa: BLE001 (a part that fails says so; the rest still comes)
        out['placesError'] = str(e)
    home = hf.home()
    out['quick'] = [{'label': p.get('label'), 'path': p.get('path'), 'kind': p.get('kind')} for p in places
                    if p.get('section') in ('places', 'games', 'bookmarks') and p.get('id') not in ('home', 'trash')
                    and not p.get('child') and p.get('path')][:8]
    free, total = hf.free_space(home)
    deadline = time.monotonic() + 1.5
    uses = []
    pics = next((p['path'] for p in places if p.get('kind') == 'pictures' and not p.get('child')), os.path.join(home, 'Pictures'))
    games = next((p['path'] for p in places if p.get('id') == 'games'), '')
    for name, path in (('Games', games), ('Pictures', pics), ('Downloads', os.path.join(home, 'Downloads'))):
        if path and os.path.isdir(path):
            n = size_of(path, deadline)
            if n is not None:
                uses.append({'name': name, 'size': n})
    uses.sort(key=lambda u: -u['size'])
    out['drive'] = {'label': 'Hearth (C:)', 'path': home, 'free': free, 'total': total, 'uses': uses[:3]}
    try:
        out['recent'] = hf.recent_files(limit=6).get('recent', [])
    except Exception as e:                  # noqa: BLE001
        out['recent'], out['recentError'] = [], str(e)
    since = _seen_at(hf)
    out['newPictures'] = new_pictures(pics, since, deadline=time.monotonic() + 1.0)
    out['newPictures']['since'] = since
    try:
        import hearth_files_extras as hx
        out['tags'] = hx.tag_list(hf).get('tags', [])[:6]
    except Exception as e:                  # noqa: BLE001
        out['tags'], out['tagsError'] = [], str(e)
    out['network'] = [{'label': p.get('label'), 'path': p.get('path')} for p in places if p.get('kind') == 'network'][:5]
    trash = next((p for p in places if p.get('id') == 'trash'), None)
    out['bin'] = {'path': trash.get('path') if trash else '', 'count': (trash or {}).get('count', 0) or 0}
    return out


def run(hf, c, rest):
    if c == 'home-blocks':
        return home_blocks(hf)
    if c == 'pictures-seen':
        return pictures_seen(hf)
    return {'error': 'unknown command'}


if __name__ == '__main__':
    print(json.dumps({'error': 'run through hearth-files'}))

#!/usr/bin/env python3
"""The Rust hearth-files gives the same answers as the Python one: each command run on the same folders by both,
the answers compared (::error lines for every difference). Run on GitHub (hearth-files-rs.yml).

  parity.py PYTHON_HEARTH_FILES RUST_HEARTH_FILES
"""
import json
import os
import shutil
import subprocess
import sys

BASE = '/tmp/hearth-files-parity'
HOME = BASE + '/home/tester'
# What may differ for reasons that aren't the program's: free space moves as files are written, times of now.
VOLATILE = {'free', 'total', 'deleted', 'since', 'seconds', 'opened'}


def fixture():
    shutil.rmtree(BASE, ignore_errors=True)
    for d in ('Desktop', 'Documents/Letters', 'Downloads', 'Music', 'Pictures/Screenshots/Hearth', 'Videos', 'Games',
              'Saved Games', '.config/gtk-3.0', '.local/share', 'Templates', 'Projects/old'):
        os.makedirs(os.path.join(HOME, d))
    os.makedirs(BASE + '/run', mode=0o700)
    files = {'Documents/notes.txt': 'hello', 'Documents/report.pdf': '%PDF', 'Documents/data.json': '{}',
             'Documents/Read me.md': '# hi', 'Documents/.secret': 'x', 'Pictures/cat.png': 'png', 'Pictures/dog.JPG': 'jpg',
             'Music/song.mp3': 'id3', 'Videos/clip.mkv': 'mkv', 'Downloads/setup.exe': 'MZ', 'Downloads/game.AppImage': 'x',
             'Downloads/archive.tar.gz': 'gz', 'Downloads/noext': 'x', 'Projects/run.sh': '#!/bin/sh\n',
             'Documents/Letters/to mum (2).txt': 'x'}
    for f, t in sorted(files.items()):
        with open(os.path.join(HOME, f), 'w') as fh:
            fh.write(t)
        os.utime(os.path.join(HOME, f), (1700000000, 1700000000))
    os.chmod(os.path.join(HOME, 'Projects/run.sh'), 0o755)
    os.symlink('Documents/notes.txt', os.path.join(HOME, 'link-to-notes'))
    os.symlink('nowhere', os.path.join(HOME, 'broken-link'))
    with open(os.path.join(HOME, '.config/gtk-3.0/bookmarks'), 'w') as f:
        f.write('file://%s/Projects Projects\nfile://%s/Documents\nfile://%s/Projects/old%%20one\n' % (HOME, HOME, HOME))
    with open(os.path.join(HOME, '.config/user-dirs.dirs'), 'w') as f:
        f.write('XDG_DESKTOP_DIR="$HOME/Desktop"\nXDG_DOCUMENTS_DIR="$HOME/Documents"\n')
    with open(os.path.join(HOME, '.local/share/recently-used.xbel'), 'w') as f:
        f.write('<xbel><bookmark href="file://%s/Documents/notes.txt" added="2026-01-01T00:00:00Z" visited="2026-02-01T00:00:00Z">'
                '</bookmark><bookmark href="file://%s/Music/song.mp3" modified="2026-03-01T00:00:00Z"></bookmark>'
                '<bookmark href="file:///nowhere/gone.txt" visited="2026-04-01T00:00:00Z"></bookmark></xbel>' % (HOME, HOME))


H = lambda p: os.path.join(HOME, p)
STEPS = [
    ['list', HOME], ['list', H('Documents')], ['list', H('Documents'), '--hidden'], ['list', H('Documents/notes.txt')],
    ['list', H('missing')], ['list', '/'], ['places'], ['this-pc'], ['cdrive'], ['bookmarks'], ['recent'], ['prefs'],
    ['prefs-set', '{"view": "details", "folders": {"/a": {"sort": "name"}}}'],
    ['prefs-set', '{"zoom": 2, "folders": {"/b": {"sort": "size"}}}'], ['prefs'], ['prefs-set', '[1]'],
    ['mkdir', H('Documents/New folder')], ['mkdir', H('Documents/New folder')], ['mkdir', '/usr/nope'], ['mkdir', HOME],
    ['new-file', H('Documents/empty.txt')], ['new-file', H('Documents/empty.txt')],
    ['rename', H('Documents/empty.txt'), 'blank.txt'], ['rename', H('Documents/blank.txt'), 'notes.txt'],
    ['rename', H('Documents/blank.txt'), 'a/b'], ['rename', H('Documents/blank.txt'), 'Blank.TXT'],
    ['copy', H('Documents/notes.txt'), H('Music')], ['copy', H('Documents/notes.txt'), H('Music')],
    ['conflicts', H('Documents/notes.txt'), H('Documents/data.json'), H('Music')],
    ['copy', H('Documents/notes.txt'), H('Music'), '--default', 'skip'],
    ['copy', H('Documents'), H('Videos')], ['copy', H('Documents'), H('Videos'), '--default', 'replace'],
    ['copy', H('Documents'), H('Videos'), '--decide', '{"Documents": "rename"}'], ['list', H('Videos')],
    ['move', H('Music/notes (2).txt'), H('Desktop')], ['move', H('Desktop/notes (2).txt'), H('Desktop')],
    ['copy', H('Projects'), H('Projects/old')], ['copy', H('Documents/notes.txt'), '/usr'],
    ['move', '/etc/hostname', H('Desktop')], ['copy', H('nothing-here'), H('Desktop')],
    ['link', H('Music/song.mp3'), H('Desktop')], ['link', H('Music/song.mp3'), H('Desktop')],
    ['list', H('Music')], ['list', H('Desktop')], ['list', H('Videos/Documents')],
    ['trash', H('Documents/Blank.TXT'), H('Documents/report.pdf')], ['list', H('.local/share/Trash/files')],
    ['trash', H('Documents/gone')], ['places'],
    ['restore', H('.local/share/Trash/files/report.pdf')], ['untrash', H('Documents/Blank.TXT')], ['untrash', H('Documents/Blank.TXT')],
    ['trash', H('Documents/data.json')], ['empty-trash'], ['list', H('.local/share/Trash/files')],
    ['delete', H('Documents/Letters'), H('link-to-notes'), H('Documents/not-there')], ['list', HOME],
    ['bookmark-add', H('Music'), 'My music'], ['bookmark-add', H('Documents/notes.txt')], ['bookmark-remove', H('Projects')],
    ['bookmarks'], ['places'],
    ['letter-set', 'uuid:1234-ABCD', 'G'], ['letter-set', 'uuid:5555-0000', 'g'], ['letter-set', 'system', 'D'],
    ['letter-set', 'uuid:9', 'Z'], ['this-pc'],
]


def settle():
    """Every folder and file the same time, so both programs see the same folders."""
    for root, dirs, files in os.walk(HOME, topdown=False):
        for n in dirs + files:
            p = os.path.join(root, n)
            if not os.path.islink(p):
                os.utime(p, (1700000000, 1700000000))
    os.utime(HOME, (1700000000, 1700000000))


def run(prog, steps):
    env = {'HOME': HOME, 'PATH': os.environ.get('PATH', '/usr/bin:/bin'), 'XDG_RUNTIME_DIR': BASE + '/run', 'LANG': 'C.UTF-8'}
    fixture()
    settle()
    out = []
    for s in steps:
        cmd = ([sys.executable, prog] if prog.endswith('hearth-files') and open(prog, 'rb').read(2) == b'#!' else [prog]) + s
        r = subprocess.run(cmd, capture_output=True, text=True, env=env, cwd=HOME, timeout=60)
        last = (r.stdout.strip().splitlines() or [''])[-1]
        try:
            v = json.loads(last)
        except ValueError:
            v = last
        v = clean(v)
        if s[0] == 'cdrive' and isinstance(v, dict) and not os.path.isdir('/usr/share/nimbus'):
            v.pop('hearth', None)          # not installed here: each falls back to its own source folder
        out.append((r.returncode, v))
    return out


def clean(v):
    if isinstance(v, dict):
        # outside the test's folders (listing /), and folders the commands just changed: times aren't the program's
        outside = isinstance(v.get('path'), str) and not v['path'].startswith(BASE)
        # and files the commands made while running (anything newer than the test folders' own time)
        made_now = isinstance(v.get('mtime'), int) and v['mtime'] > 1700000000
        return {k: clean(x) for k, x in v.items() if k not in VOLATILE and not (k == 'mtime' and (outside or made_now or v.get('dir')))}
    if isinstance(v, list):
        return [clean(x) for x in v]
    return v


def diff(a, b, where=''):
    if type(a) is not type(b):
        return ['%s: %r vs %r' % (where, a, b)]
    if isinstance(a, dict):
        d = []
        for k in sorted(set(a) | set(b)):
            if k not in a or k not in b:
                d.append('%s.%s: only in %s (%r)' % (where, k, 'Python' if k in a else 'Rust', a.get(k, b.get(k))))
            else:
                d += diff(a[k], b[k], where + '.' + k)
        return d
    if isinstance(a, list):
        # entries come in the folder's own order: compared by name/path when they have one
        key = lambda x: json.dumps(x.get('path') or x.get('name') or x, sort_keys=True) if isinstance(x, dict) else json.dumps(x)
        if all(isinstance(x, dict) and ('path' in x or 'name' in x) for x in a + b) and where.endswith(('entries', 'recent')):
            a, b = sorted(a, key=key), sorted(b, key=key)
        if len(a) != len(b):
            return ['%s: %d items vs %d (%s / %s)' % (where, len(a), len(b), [key(x)[:60] for x in a], [key(x)[:60] for x in b])]
        d = []
        for i, (x, y) in enumerate(zip(a, b)):
            d += diff(x, y, '%s[%d]' % (where, i))
        return d
    return [] if a == b else ['%s: Python %r, Rust %r' % (where, a, b)]


def main():
    py, rs = sys.argv[1], sys.argv[2]
    a, b = run(py, STEPS), run(rs, STEPS)
    bad = 0
    for s, (ca, va), (cb, vb) in zip(STEPS, a, b):
        d = ([] if ca == cb else ['exit code: Python %d, Rust %d' % (ca, cb)]) + diff(va, vb)
        name = ' '.join(x.replace(HOME, '~') for x in s)
        if d:
            bad += 1
            print('::error title=hearth-files differs: %s::%s' % (name[:80], '%0A'.join(x.replace(HOME, '~')[:300] for x in d[:12])))
        else:
            print('same: ' + name)
    print('::notice title=hearth-files parity::%d of %d commands give the same answer' % (len(STEPS) - bad, len(STEPS)))
    sys.exit(1 if bad else 0)


main()

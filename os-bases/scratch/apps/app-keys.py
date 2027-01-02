#!/usr/bin/env python3
"""What each of Hearth's apps is made from, as one short word a program: an app is built again only when its own source, a crate of
Hearth's it uses, or a file those put inside themselves changed (before: when anything in hosts/hearth-* did, all of them, an hour).

  app-keys.py [COMMIT]     "PROGRAM KEY" a line, for apps.list, as of COMMIT (none: as the files are here now)"""
import hashlib
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, '..', '..', '..'))
AT = sys.argv[1] if len(sys.argv) > 1 else 'HEAD'


def git(*a):
    return subprocess.run(['git', '-C', REPO, *a], capture_output=True, text=True, check=True).stdout


TREE = {}           # every file: its content's id
for line in git('ls-tree', '-r', AT).split('\n'):
    if line:
        about, path = line.split('\t', 1)
        TREE[path] = about.split()[2]
TEXT = {}
# What's built is what lies here now, not what was committed: brand.py has put the name Brackhorn in it. So an app is built again when a word in it changed
# there, and only then; and one built without those words doesn't count as this one.
if AT == 'HEAD':
    here = [f for f in git('diff', '--name-only', '--no-renames', 'HEAD').split('\n') if f in TREE and os.path.isfile(os.path.join(REPO, f))]
    if here:
        ids = subprocess.run(['git', '-C', REPO, 'hash-object', '--stdin-paths'], input='\n'.join(here) + '\n', capture_output=True, text=True, check=True).stdout.split()
        TREE.update(zip(here, ids, strict=True))


def read(path):
    if path not in TEXT:
        TEXT[path] = git('show', '%s:%s' % (AT, path)) if path in TREE else ''
    return TEXT[path]


INSIDE = {}         # what a crate's sources put inside themselves
for line in subprocess.run(['git', '-C', REPO, 'grep', '-E', r'include(_str|_bytes|_dir)?!|#\[path *=', AT, '--', 'hosts/hearth*/*.rs'], capture_output=True, text=True).stdout.split('\n'):
    if line:
        _, path, text = line.split(':', 2)
        for f in re.findall(r'(?:linux/desktop|linux/session|os/system_files|branding)/[A-Za-z0-9_/.-]+', text):
            INSIDE.setdefault(path, set()).add('hosts/' + f if f.startswith('linux/') else f)
        # (and a source file taken from another folder: `#[path = "../../hearth-apptheme/apptheme.rs"] mod …`. Without these an app stayed as it was
        # when one of the files all of them share was changed.)
        for f in re.findall(r'"((?:\.\./)*[^"]+)"', text):
            f = os.path.normpath(os.path.join(os.path.dirname(path), f))
            if f in TREE:
                INSIDE.setdefault(path, set()).add(f)


def inside(path, had):
    """All that's put inside this file, and inside that."""
    for f in INSIDE.get(path, ()):
        if f not in had:
            had.add(f)
            inside(f, had)
    return had


def crate(folder, seen):
    """This crate's folder and those it names by path, all the way down."""
    if folder in seen:
        return
    seen.add(folder)
    for p in re.findall(r'path *= *"(\.\.[^"]*)"', read(folder + '/Cargo.toml')):
        crate(os.path.normpath(os.path.join(folder, p)), seen)


UI = {}
for path in TREE:
    if m := re.match(r'(hosts/hearth-ui/apps/[^/]+)/Cargo\.toml$', path):
        if n := re.search(r'^name *= *"([^"]+)"', read(path), re.M):
            UI[n[1]] = m[1]
for line in open(os.path.join(HERE, 'apps.list'), encoding='utf-8'):
    w = line.split()
    if len(w) < 4 or w[0].startswith('#') or w[3] not in ('ui', 'rust', 'web'):
        continue
    seen = set()
    crate(UI.get(w[2], 'hosts/hearth-ui/apps/' + w[2]) if w[3] == 'ui' else 'hosts/' + w[1], seen)
    h = hashlib.sha1()
    # The pages a Tauri app puts inside itself from a folder that isn't its own (Hearth's app: ui/).
    if m := re.search(r'"frontendDist" *: *"(\.\.[^"]*)"', read('hosts/%s/tauri.conf.json' % w[1])):
        pages = os.path.normpath(os.path.join('hosts', w[1], m[1]))
        if not pages.startswith('hosts/' + w[1]):
            seen.add(pages)
    for path in sorted(TREE):
        d = next((d for d in seen if path.startswith(d + '/')), None)
        # (the shared crate's folder also holds every app)
        if d is None or (path.startswith('hosts/hearth-ui/apps/') and not any(x.startswith('hosts/hearth-ui/apps/') and path.startswith(x + '/') for x in seen)):
            continue
        h.update((path + TREE[path]).encode())
        for f in sorted(inside(path, set())):
            h.update((f + TREE.get(f, 'gone')).encode())
    print(w[0], h.hexdigest()[:16])

#!/usr/bin/env python3
"""Brackhorn's words and pictures for a copy the Store sends:  brand-part.py FOLDER

The Store has one file of each app for Hearth OS on Debian and for Brackhorn. A program in it looks where it runs (hosts/hearth-apptheme/words.rs); what
isn't a program (Mantel's QML, scripts, menu entries, pages) can't, so those files are put in a second time, as they're to be on Brackhorn, in FOLDER/brackhorn.
Brackhorn puts them in place of the others when it gets the copy (init/src/parts.rs own_words); the other system never looks in there."""
import hashlib
import os
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import brand  # noqa: E402


def sources(repo):
    """Every source file brand.py may change, by what's in it: so it doesn't matter where in a copy it's put."""
    out = {}
    for f in subprocess.run(['git', '-C', repo, 'ls-files', '-z'] + brand.WHERE, capture_output=True, text=True, check=True).stdout.split('\0'):
        p = os.path.join(repo, f)
        if f and os.path.isfile(p) and not os.path.islink(p):
            with open(p, 'rb') as h:
                out.setdefault(hashlib.sha256(h.read()).digest(), []).append(f)
    return out


def main(folder, repo):
    own, n, were = os.path.join(folder, 'brackhorn'), 0, None
    shutil.rmtree(own, ignore_errors=True)
    for d, dirs, names in os.walk(folder):
        dirs[:] = sorted(x for x in dirs if os.path.join(d, x) != own)
        for name in sorted(names):
            p = os.path.join(d, name)
            if os.path.islink(p) or os.path.getsize(p) > 4 << 20:
                continue
            with open(p, 'rb') as h:
                was = h.read()
            were = were or sources(repo)
            # (the one that's called the same, when two have the same in them)
            f = next(iter(sorted(were.get(hashlib.sha256(was).digest(), []), key=lambda f: (os.path.basename(f) != name, f))), None)
            if not f:
                continue
            if os.path.basename(f) in brand.PICTURES:
                with open(os.path.join(HERE, 'brand-pictures', brand.PICTURES[os.path.basename(f)]), 'rb') as h:
                    now = h.read()
            elif brand.NOT.search(f) or b'\0' in was:
                continue
            else:
                try:
                    now = brand.said_here(f, brand.branded(was.decode())).encode()
                except UnicodeDecodeError:
                    continue
            if now == was:
                continue
            to = os.path.join(own, os.path.relpath(p, folder))
            os.makedirs(os.path.dirname(to), exist_ok=True)
            with open(to, 'wb') as h:
                h.write(now)
            shutil.copymode(p, to)
            n += 1
    print('brand-part: %d files have Brackhorn\'s words beside them' % n, file=sys.stderr)


if __name__ == '__main__':
    main(os.path.abspath(sys.argv[1]), os.path.abspath(os.path.join(HERE, '../..')))

#!/usr/bin/env python3
"""What Hearth OS on Debian is made of, read from its own build: the packages, files, helpers' commands, Settings pages and Store items that
../PARITY.md has to have a line for.   parity.py [list | check]   (check: what has no line, and lines whose proof isn't there)"""
import json
import pathlib
import re
import sys

REPO = pathlib.Path(__file__).resolve().parents[3]
DEB = REPO / 'os-bases/peppermint'
WORD = re.compile(r'^[a-z0-9][a-z0-9+.-]+(:i386)?$')


def packages():
    """Every package build.sh asks apt for."""
    text = '\n'.join(l for l in (DEB / 'build.sh').read_text().splitlines() if not l.lstrip().startswith('#'))
    text = re.sub(r'\\\n', ' ', text)
    out = set()
    for m in re.finditer(r'(?:"\$\{APT\[@\]\}"|(?<![\w-])optional)\s+([^\n;&|]*)', text):
        words = m.group(1).split('#')[0].split()
        while words and words[0].startswith(('-', '"$BPO')):
            words.pop(0)
        out |= {w.split(':')[0] for w in words if WORD.match(w)}
    return out


def files():
    """Every file Hearth itself puts into Debian."""
    out = set()
    for top in (REPO / 'os/system_files', DEB / 'system_files'):
        out |= {'/' + str(p.relative_to(top)) for p in top.rglob('*') if p.is_file() or p.is_symlink()}
    return out


if __name__ == '__main__':
    print(len(packages()), 'packages', len(files()), 'files')
    print(*sorted(packages()))

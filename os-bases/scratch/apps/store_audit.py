#!/usr/bin/env python3
"""What every item in the Hearth Store's list needs that Hearth from scratch does or doesn't have (apps/STORE.md is written from
it): each download is fetched and checked as the Store does, opened, and every program and library in it is looked at: the libraries
it asks for that neither it nor the system has, and symbol versions newer than the system's own.

  store_audit.py CATALOG SYSTEM-ROOT WORK-FOLDER [ID...]     one line an item; exit 0
"""
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import urllib.request

LIBS = ('usr/lib', 'lib', 'usr/lib64', 'lib64')


def get(url, to=None):
    h = {'User-Agent': 'hearth-store-audit'}
    if 'api.github.com' in url and os.environ.get('GH_TOKEN'):
        h['Authorization'] = 'Bearer ' + os.environ['GH_TOKEN']
    with urllib.request.urlopen(urllib.request.Request(url, headers=h), timeout=300) as r:
        if to is None:
            return r.read()
        with open(to, 'wb') as f:
            shutil.copyfileobj(r, f, 1 << 20)


def elf(path):
    try:
        with open(path, 'rb') as f:
            return f.read(4) == b'\x7fELF' and f.read(1) == b'\x02'
    except OSError:
        return False


def needed(path):
    o = subprocess.run(['readelf', '-dV', '-W', path], capture_output=True, text=True, errors='replace').stdout
    return re.findall(r'\(NEEDED\).*\[(.+?)\]', o), set(re.findall(r'Name: ((?:GLIBC|GLIBCXX|CXXABI)_[0-9.]+)', o))


def have_versions(root):
    out = set()
    for n in ('libc.so.6', 'libm.so.6', 'libstdc++.so.6'):
        for d in LIBS:
            p = os.path.join(root, d, n)
            if os.path.exists(p):
                o = subprocess.run(['readelf', '-V', '-W', p], capture_output=True, text=True, errors='replace').stdout
                out |= set(re.findall(r'Name: ((?:GLIBC|GLIBCXX|CXXABI)_[0-9.]+)', o))
                break
    return out


def look(top, root, vers, skip=()):
    files, own = [], set()
    for base, _, names in os.walk(top):
        for n in names:
            own.add(n)
            p = os.path.join(base, n)
            if not os.path.islink(p) and elf(p):
                files.append(p)
    lacks, new = {}, {}
    for p in files:
        libs, v = needed(p)
        for l in libs:
            if l not in own and not any(os.path.exists(os.path.join(root, d, l)) for d in LIBS):
                lacks.setdefault(l, os.path.relpath(p, top))
        for x in v - vers:
            new.setdefault(x, os.path.relpath(p, top))
    return len(files), lacks, new


def unpack_appimage(f, to):
    # the squashfs begins where the runtime's ELF ends
    b = open(f, 'rb').read(64)
    shoff, shentsize, shnum = int.from_bytes(b[40:48], 'little'), int.from_bytes(b[58:60], 'little'), int.from_bytes(b[60:62], 'little')
    r = subprocess.run(['unsquashfs', '-q', '-n', '-no-xattrs', '-o', str(shoff + shentsize * shnum), '-d', to, f], capture_output=True, text=True)
    if not os.path.isdir(to):
        raise RuntimeError('unsquashfs: ' + r.stderr.strip()[-200:])


def main():
    cat, root, work = sys.argv[1:4]
    only = set(sys.argv[4:])
    c = json.load(open(cat, encoding='utf-8'))
    vers = have_versions(root)
    for e in c['apps'] + c.get('tests', []):
        if only and e['id'] not in only:
            continue
        p, top = e.get('part'), os.path.join(work, 'x')
        shutil.rmtree(top, ignore_errors=True)
        os.makedirs(work, exist_ok=True)
        f = os.path.join(work, 'f')
        try:
            if p:
                get(p['url'], f)
                if hashlib.sha256(open(f, 'rb').read()).hexdigest() != p['sha256']:
                    raise RuntimeError("doesn't match the list's SHA-256")
                with tarfile.open(f) as t:
                    t.extractall(top, filter='data')
                what = '%s %s' % (p['id'], p['version'])
            elif e.get('github'):
                rel = json.loads(get('https://api.github.com/repos/%s/releases/latest' % e['github']))
                a = next((a for a in rel['assets'] if a['name'].endswith(e.get('asset') or 'x86_64.AppImage')), None)
                if not a:
                    raise RuntimeError('no AppImage in ' + rel['tag_name'])
                sums = any(x['name'] == (e.get('sums') or 'SHA256SUMS.txt') for x in rel['assets'])
                get(a['browser_download_url'], f)
                unpack_appimage(f, top)
                what = 'AppImage %s %d MB%s' % (rel['tag_name'], a['size'] // 1000000, '' if sums else ' NO CHECKSUMS')
            else:
                print('%-28s -- nothing to download (%s %s)' % (e['id'], e.get('kind', ''), e.get('open') or e.get('with') or ''), flush=True)
                continue
            n, lacks, new = look(top, root, vers)
            said = []
            if lacks:
                said.append('lacks ' + ', '.join('%s (%s)' % x for x in sorted(lacks.items())[:14]))
            if new:
                said.append('newer than here ' + ', '.join('%s (%s)' % x for x in sorted(new.items())[:6]))
            print('%-28s %s %s: %d programs; %s' % (e['id'], 'NO' if said else 'ok', what, n, '; '.join(said) or 'everything it asks for is here'), flush=True)
        except Exception as x:  # noqa: BLE001 - said, and on to the next
            print('%-28s ?? %s' % (e['id'], str(x)[:300]), flush=True)


if __name__ == '__main__':
    main()

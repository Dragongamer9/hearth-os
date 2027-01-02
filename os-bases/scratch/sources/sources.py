#!/usr/bin/env python3
"""Where everything in Hearth from scratch comes from: each part's license, kept and listed, and its exact source.

  sources.py parts             every part fetched: name, version, where from, sha256 (read from the lists the build itself uses)
  sources.py wrong             what the lists here don't cover (hosts/linux/test/test_scratch_sources.py; nothing said: all right)
  sources.py stamp             a mark of all those lists: the licenses collected carry it, and the build stops when it isn't today's
  sources.py collect OUT       on the build machines: fetches each source, checks it, and keeps its license texts in
                               OUT/sysroot/usr/share/licenses/NAME, with LIST.txt to read. Stops for a part without one
  sources.py take FILE URL SHA256  the same, and when it hasn't, FILE is made from the tag's own source if that's the recorded one; cbase.sh asks
  sources.py same FILE SHA256  whether a download that isn't the recorded file has the recorded source in it (inside.list); cbase.sh asks
  sources.py bundle OUT TO     the sources themselves, as they were fetched, with this repo's patches and recipes, SOURCES.txt and SHA256SUMS:
                               what goes up beside an image. Needs collect with KEEP=1 before it
  sources.py check TO          whether a bundle is whole

licenses.list says each part's license by its SPDX name; more.list has what's fetched outside the other lists."""
import bz2
import concurrent.futures
import gzip
import hashlib
import json
import lzma
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import threading
import urllib.parse
import zipfile
from collections import namedtuple

HERE = os.path.dirname(os.path.abspath(__file__))
S = os.path.dirname(HERE)
REPO = os.path.dirname(os.path.dirname(S))
Part = namedtuple('Part', 'name version url sha')
ARCHIVE = re.compile(r'https?://[^\s"\')>]+\.(?:tar\.(?:gz|xz|bz2|zst)|tgz|zip|whl|gem|crate|run|deb|ttf|otf|ttc|pem|patch)(?![\w.])')
TEXT = re.compile(r'^(copying|licen[cs]e).*$|^(notice|copyright|copyrights|legal|unlicense|patents|ofl|[al]?gpl[-v]?[\d.]*)([-._].*)?$|licen[cs]e.*\.(txt|md|rst|html)$|^eula', re.I)


def read(*p):
    with open(os.path.join(S, *p), encoding='utf-8') as f:
        return f.read()


def rows(*p):
    return [l.split() for l in read(*p).splitlines() if l.strip() and not l.startswith('#')]


def conf(*p):
    return dict(re.findall(r'^([\w.]+)\s*=\s*(\S+)$', read(*p), re.M))


def parts():
    """Every part, once for each name, version and address."""
    out = []
    lists = ['recipes/list'] + sorted('recipes/list.d/' + f for f in os.listdir(os.path.join(S, 'recipes/list.d')) if f.endswith('.list')) + ['apps/webkit.list']
    for l in lists:
        out += [Part(*w[:4]) for w in rows(l) if len(w) > 4]
    out += [Part(*w[:4]) for w in rows('session/sources.list') + rows('parity/source.list')]
    for l in ('devices/handheld.list', 'parity/remap.list'):
        for f, sha, url in (w[:3] for w in rows(l)):
            n, v = re.match(r'(.+?)-(\d[\w.]*?)(?:-py|\.tar)', f).groups()
            out.append(Part(n.replace('_', '-'), v, url, sha))
    out += [Part('font-' + re.split(r'[-.]', f)[0], url.split('/')[5][:12], url, sha) for f, url, sha in (w[:3] for w in rows('qt/fonts.list'))]
    v = conf('games/versions.conf')
    out += [Part('nvidia', v['nvidia.version'], v['nvidia.url'], v['nvidia.sha256']), Part('nvidia-open-modules', v['nvidia.version'], v['nvidia.source'], v['nvidia.source.sha256']),
            Part('proton-ge', v['proton.version'], v['proton.url'], v['proton.sha256'])]
    fw = {w[0]: w[1:] for w in rows('firmware.list') if len(w) == 3}
    for name, key, url in (('linux-firmware', 'version', 'https://cdn.kernel.org/pub/linux/kernel/firmware/linux-firmware-%s.tar.xz'),
                           ('sof-bin', 'sof-bin', 'https://github.com/thesofproject/sof-bin/releases/download/v%s/sof-bin-%s.tar.gz'),
                           ('wireless-regdb', 'wireless-regdb', 'https://cdn.kernel.org/pub/software/network/wireless-regdb/wireless-regdb-%s.tar.xz'),
                           ('intel-ucode', 'intel-ucode', 'https://github.com/intel/Intel-Linux-Processor-Microcode-Data-Files/archive/refs/tags/microcode-%s.tar.gz'),
                           ('alsa-ucm-conf', 'alsa-ucm-conf', 'https://github.com/alsa-project/alsa-ucm-conf/archive/refs/tags/v%s.tar.gz'),
                           ('alsa-ucm-conf-cros', 'alsa-ucm-cros', 'https://github.com/WeirdTreeThing/alsa-ucm-conf-cros/archive/%s.tar.gz')):
        out.append(Part(name, fw[key][0], url.replace('%s', fw[key][0]), fw[key][1]))
    ff = dict(w for w in rows('apps/firefox') if len(w) == 2)   # (Mozilla's own build of it is what's in the system)
    out.append(Part('firefox', ff['version'], 'https://archive.mozilla.org/pub/firefox/releases/%s/source/firefox-%s.source.tar.xz' % (ff['version'], ff['version']), 'published'))
    k = {w[0]: w[1] for w in rows('kernel.config') if len(w) > 1 and w[0] in ('version', 'sha256')}
    out.append(Part('linux', k['version'], 'https://cdn.kernel.org/pub/linux/kernel/v%s.x/linux-%s.tar.xz' % (k['version'].split('.')[0], k['version']), k['sha256']))
    for url, sha, where in re.findall(r'^sub (https\S+) (\w{64}) (\S+)', read('recipes/build.d/gamescope.sh'), re.M):
        out.append(Part('gamescope-' + where.split('/')[-1].lower(), re.sub(r'\.tar.*|^v', '', url.split('/')[-1])[:40], url, sha))
    out += [Part(*w[:4]) for w in rows('sources/more.list')]
    seen, once = set(), []
    for p in out:
        if p[:3] not in seen:
            seen.add(p[:3])
            once.append(p)
    return once


class Licenses(dict):
    """A 32-bit copy is under what the 64-bit one is, and every font under the SIL Open Font License."""
    def __missing__(self, name):
        if name.endswith('-32') and name[:-3] in self:
            return self[name[:-3]]
        if name.startswith('font-'):
            return ('OFL-1.1', '')
        raise KeyError(name)

    def get(self, name, other=None):
        try:
            return self[name]
        except KeyError:
            return other


def licenses():
    """{part: (SPDX name, the file that says it, when it isn't an ordinary one; ** for those of everything inside it too)}"""
    return Licenses({w[0]: (' '.join(w[1:]).split(' | ')[0], (' '.join(w[1:]).split(' | ') + [''])[1]) for w in rows('sources/licenses.list')})


def tracked():
    return [f for f in subprocess.run(['git', '-C', REPO, 'ls-files', 'os-bases/scratch'], capture_output=True, text=True).stdout.splitlines()]


def wrong():
    out, have = [], parts()
    lic = licenses()
    for n in sorted({p.name for p in have}):
        if not lic.get(n):
            out.append("%s: its license isn't in sources/licenses.list" % n)
    for n in sorted(set(lic) - {p.name for p in have} - {w[0] for w in rows('sources/crates.list')}):
        out.append('%s: in sources/licenses.list, but nothing fetches it any more' % n)
    urls = {p.url for p in have} | {w[0] for w in rows('sources/not-in-it.list')}
    for f in tracked():
        if f.endswith(('.md', '.list', '.qml')) or '/test' in f or '/sources/' in f or '/target/' in f:
            continue
        try:
            with open(os.path.join(REPO, f), encoding='utf-8') as s:
                text = s.read()
        except (UnicodeDecodeError, OSError):
            continue
        for u in sorted({m.group(0) for m in ARCHIVE.finditer(text)}):
            if u not in urls and '$' not in u and '%s' not in u and '{' not in u:
                out.append("%s fetches %s, which no list here has (sources/more.list; not-in-it.list when nothing of it ends up in the system)" % (f, u))
    return out


def stamp():
    h = hashlib.sha256()
    for p in sorted(parts()):
        h.update(' '.join(p).encode() + b'\n')
    for f in ('licenses.list', 'crates.list', 'sources.py'):
        h.update(read('sources/' + f).encode())
    return h.hexdigest()[:16]


# ------------------------------------------------------------------ collecting, on the build machines
def tar_inside(f):
    """The checksum of the tar in a packed file, however it's packed."""
    with open(f, 'rb') as s:
        start = s.read(6)
    how = gzip if start[:2] == b'\x1f\x8b' else bz2 if start[:3] == b'BZh' else lzma if start == b'\xfd7zXZ\0' else None
    if not how:
        return ''
    h = hashlib.sha256()
    try:
        with how.open(f) as s:
            for b in iter(lambda: s.read(1 << 20), b''):
                h.update(b)
    except (OSError, EOFError, lzma.LZMAError):
        return ''
    return h.hexdigest()


def same_source(f, sha):
    """Isn't the recorded file, but what's in it is what was in that (inside.list)."""
    return tar_inside(f) in {w[1] for w in rows('sources/inside.list') if w[0] == sha}


def from_tag(url, f, sha):
    """GitLab's archive of a tag isn't the recorded source this time (another folder's name in it, packed twice: libvdpau and grim, Jan 1, 2027). The archive is made here
    from the tag itself, as inside.list was, and taken only when it's that to the byte."""
    m = re.fullmatch(r'(https://[^/]+/.+?)/-/archive/([^/]+)/([^/]+)\.tar\.(?:gz|bz2|xz)', url)
    want = {w[1] for w in rows('sources/inside.list') if w[0] == sha}
    if not m or not want:
        return False
    repo, tag, name = m.groups()
    with tempfile.TemporaryDirectory() as d:
        git = ['git', '-C', d, '-c', 'protocol.version=2']
        for c in (['init', '-q'], ['fetch', '-q', '--depth', '1', FROM.get(repo, repo + '.git'), tag if re.fullmatch(r'[0-9a-f]{40}', tag) else 'refs/tags/' + tag],
                  ['archive', '--format=tar', '--prefix=%s/' % name, '-o', os.path.join(d, 'made.tar'), 'FETCH_HEAD^{commit}']):
            if subprocess.run(git + c, capture_output=True).returncode:
                return False
        if sha256(os.path.join(d, 'made.tar')) not in want:
            return False
        with open(os.path.join(d, 'made.tar'), 'rb') as s, open(f + '.part', 'wb') as raw, gzip.GzipFile('', 'wb', 6, raw, 0) as t:
            shutil.copyfileobj(s, t)
    os.rename(f + '.part', f)
    return True


# (a test's own place for a repository)
FROM = {}


def unwrap(f, sha):
    """A server packed the recorded file once more on its way here (gzip round a .tar.bz2): it's taken out of that again."""
    with open(f, 'rb') as s:
        if s.read(2) != b'\x1f\x8b' or tar_inside(f) != sha:
            return False
    with gzip.open(f) as s, open(f + '.part', 'wb') as t:
        shutil.copyfileobj(s, t)
    os.rename(f + '.part', f)
    return True


def fetch(p, to):
    f = os.path.join(to, hashlib.sha1(p.url.encode()).hexdigest()[:8] + '-' + urllib.parse.unquote(p.url.split('/')[-1]))
    if not os.path.exists(f):
        # GNU's own server is away now and then: its mirrors have the same files. (what came is held against its recorded checksum below)
        for url in [p.url] + ([p.url.replace('https://ftp.gnu.org/gnu/', 'https://ftpmirror.gnu.org/gnu/')] if p.url.startswith('https://ftp.gnu.org/gnu/') else []):
            r = subprocess.run(['curl', '-fsSL', '--connect-timeout', '30', '--retry', '5', '--retry-all-errors', '-o', f + '.part', url], capture_output=True, text=True)
            if not r.returncode:
                break
        if r.returncode:
            raise OSError("%s %s didn't download: %s" % (p.name, p.version, r.stderr.strip()[-200:]))
        os.rename(f + '.part', f)
    unwrap(f, p.sha)
    h = hashlib.sha256()
    with open(f, 'rb') as s:
        for b in iter(lambda: s.read(1 << 20), b''):
            h.update(b)
    if re.fullmatch(r'[0-9a-f]{64}', p.sha) and h.hexdigest() != p.sha:
        if not same_source(f, p.sha) and not from_tag(p.url, f, p.sha):
            with open(f, 'rb') as s:
                raise OSError("%s %s isn't what was recorded (%s, %d bytes, starts with %r)" % (p.name, p.version, h.hexdigest(), os.path.getsize(f), s.read(8)))
        print('%s %s came packed another way: what is in it is the recorded source' % (p.name, p.version))
    return f, h.hexdigest()


def texts(f, also=()):
    """[(name, bytes)]: the license texts in an archive. The ones at its top; further in only when there are none there."""
    found, got = [], set()

    def want(path, size, data):
        w = path.strip('/').split('/')
        name = w[-1]
        if '/'.join(w[1:]) in also:
            got.add('/'.join(w[1:]))
            found.append((0, name + '.txt' if '.' not in name or re.search(r'\.(c|h)$', name) else name, data()))
        elif size < 600000 and size and (TEXT.search(name) or 'licenses' in [x.lower() for x in w[:-1]]) and not re.search(r'\.(c|h|py|rs|sh|png|svg|in|js|am|cc|cpp|po|xml|yml|yaml|json|toml)$', name):
            deep = 1 if [x.lower() for x in w[1:2]] == ['licenses'] else len(w) - 1
            if re.search(r'\.dist-info(/licenses)?/', '/'.join(w)):
                deep = 1
            if deep <= 4 or '**' in also:
                found.append((deep, name, data()))
    if f.endswith('.run'):   # (Nvidia's: it unpacks itself, without installing anything)
        d = f + '.d'
        subprocess.run(['sh', f, '--extract-only', '--target', d], check=True, stdout=subprocess.DEVNULL)
        found = [(1, 'LICENSE', open(os.path.join(d, 'LICENSE'), 'rb').read())]
        shutil.rmtree(d)
    elif tarfile.is_tarfile(f):
        with tarfile.open(f) as t:
            for m in t:
                if m.isfile():
                    want(m.name.removeprefix('./'), m.size, lambda: t.extractfile(m).read())
                elif m.issym() and TEXT.search(m.name.split('/')[-1]):
                    try:
                        d = t.extractfile(m)
                        if d:
                            want(m.name, 1, d.read)
                    except KeyError:
                        pass
    elif zipfile.is_zipfile(f):
        with zipfile.ZipFile(f) as z:
            for i in z.infolist():
                if not i.is_dir():
                    want(i.filename if '/' in i.filename else 'x/' + i.filename, i.file_size, lambda: z.read(i))
    lost = set(also) - got - {'**'}
    if lost:
        raise OSError("%s isn't in it any more" % ', '.join(sorted(lost)))
    top = min((d for d, _, _ in found if d), default=0)
    return [(n, b) for d, n, b in found if d == top or d <= 1 or '**' in also]


def put(folder, files):
    os.makedirs(folder, exist_ok=True)
    for n, b in files:
        path, i = os.path.join(folder, n), 1
        while os.path.exists(path) and open(path, 'rb').read() != b:
            i += 1
            path = os.path.join(folder, '%s-%d' % (n, i))
        with open(path, 'wb') as f:
            f.write(b)


def guess(files):
    """What the texts look like, beside what the list says (for whoever writes the list)."""
    t = re.sub(r'\s+', ' ', b' '.join(b for _, b in files).decode('utf-8', 'replace')).lower()
    g = []
    for n, w in (('GPL-3', 'gnu general public license version 3,'), ('GPL-2', 'gnu general public license version 2, june'), ('LGPL-3', 'gnu lesser general public license version 3,'),
                 ('LGPL-2.1', 'gnu lesser general public license version 2.1'), ('LGPL-2', 'gnu library general public license version 2'), ('AGPL-3', 'gnu affero general public license version 3'),
                 ('Apache-2', 'apache license version 2.0'), ('MPL-2', 'mozilla public license version 2.0'), ('MIT', 'permission is hereby granted, free of charge'),
                 ('BSD', 'redistribution and use in source and binary forms'), ('ISC', 'permission to use, copy, modify, and'), ('OFL', 'sil open font license'), ('Zlib', 'altered source versions must be plainly marked'),
                 ('PD', 'public domain'), ('BSL', 'boost software license'), ('Unlicense', 'this is free and unencumbered')):
        if w in t:
            g.append(n)
    return '+'.join(g) or '?'


def crates(to, work):
    """The Rust programs' parts, from Cargo's own word: (rows, wrong)."""
    out, bad, seen = [], [], set()
    for name, how in ((w[0], ' '.join(w[1:])) for w in rows('sources/crates.list')):
        kind, _, what = how.partition(' ')
        if kind in ('here', 'apps'):
            if kind == 'here':
                manifests = sorted(m for m in subprocess.run(['git', '-C', REPO, 'ls-files', what], capture_output=True, text=True).stdout.split() if m.endswith('Cargo.toml'))
            else:
                manifests = sorted({'hosts/%s/Cargo.toml' % w[1] for w in rows('apps/apps.list') if len(w) > 3 and w[3] in ('ui', 'rust', 'web')})
            manifests = [os.path.join(REPO, m) for m in manifests]
        else:   # crate NAME VERSION | source PART PATH
            d = os.path.join(work, name)
            os.makedirs(d, exist_ok=True)
            if kind == 'crate':
                c, v = what.split()
                f = fetch(Part(c, v, 'https://static.crates.io/crates/%s/%s-%s.crate' % (c, c, v), ''), work)[0]
                sub = ''
            else:
                c, _, sub = what.partition(' ')
                f = fetch(next(p for p in parts() if p.name == c), work)[0]
            subprocess.run(['tar', 'xf', f, '-C', d, '--strip-components=1'], check=True)
            manifests = [os.path.join(d, sub, 'Cargo.toml')]
        for m in manifests:
            r = subprocess.run(['cargo', 'metadata', '--format-version', '1', '--filter-platform', 'x86_64-unknown-linux-gnu', '--manifest-path', m], capture_output=True, text=True, cwd='/tmp')
            if r.returncode:
                bad.append('%s: cargo says %s' % (os.path.relpath(m, REPO), r.stderr.strip()[-300:]))
                continue
            data = json.loads(r.stdout)
            kinds = {}
            for n in data['resolve']['nodes']:
                for d in n['deps']:
                    kinds.setdefault(d['pkg'], set()).update(k['kind'] for k in d['dep_kinds'])
            for p in data['packages']:
                if not p['source'] or (p['name'], p['version']) in seen or kinds.get(p['id'], {None}) == {'dev'}:
                    continue
                seen.add((p['name'], p['version']))
                at = os.path.dirname(p['manifest_path'])
                if p['source'].startswith('git+'):   # not from crates.io: as cargo fetched it, for the bundle
                    with tarfile.open(os.path.join(work, '%s-%s.git.tar.gz' % (p['name'], p['version'])), 'w:gz') as t:
                        t.add(at, '%s-%s' % (p['name'], p['version']), filter=lambda i: None if '/.git' in i.name or '/target/' in i.name else i)
                files = [(n, open(os.path.join(at, n), 'rb').read()) for n in sorted(os.listdir(at)) if os.path.isfile(os.path.join(at, n)) and (TEXT.search(n) or n == p.get('license_file'))]
                if not files and not p['license']:
                    bad.append('the Rust crate %s %s says no license' % (p['name'], p['version']))
                if not files:
                    files = [('LICENSE.txt', ('%s %s is under %s. Its authors: %s. %s\nIts own package has no license text in it.\n' % (
                        p['name'], p['version'], p['license'], ', '.join(p['authors']) or 'not named', p['repository'] or '')).encode())]
                put(os.path.join(to, 'rust', p['name']), files)
                out.append((p['name'], p['version'], p['license'] or 'see its text', p['repository'] or '', p['source']))
    return out, bad


def collect(out):
    lic, have, out = licenses(), parts(), os.path.abspath(out)
    to, work = os.path.join(out, 'sysroot/usr/share/licenses'), os.path.join(out, 'sources')
    shutil.rmtree(to, ignore_errors=True)
    os.makedirs(to)
    os.makedirs(work, exist_ok=True)
    bad, done, room, guard = [], {}, [0], threading.Lock()

    def one(p):
        try:
            f, sha = fetch(p, work)
            spdx, also = lic.get(p.name, ('', ''))
            also = also.split(',') if also else []
            files = texts(f, [a for a in also if not a.startswith('https:')])
            for u in (a for a in also if a.startswith('https:')):   # (a wheel often comes without it)
                files.append((u.split('/')[-1], subprocess.run(['curl', '-fsSL', '--retry', '3', u], capture_output=True, check=True).stdout))
            if not files and p.name.startswith('font-') and 'tinos' not in p.url:   # one file, beside its license in the fonts' repository
                u = re.sub(r'(ofl/[^/]+|noto-cjk/[^/]+|noto-emoji/[^/]+)/.*', lambda m: m.group(1) + ('/OFL.txt' if 'ofl/' in m.group(1) else '/LICENSE'), p.url)
                r = subprocess.run(['curl', '-fsSL', '--retry', '3', u], capture_output=True)
                files = [('OFL.txt', r.stdout)] if r.returncode == 0 else []
            size = os.path.getsize(f)
            if not os.environ.get('KEEP') and p.name not in {w[2] for w in rows('sources/crates.list') if w[1] == 'source'}:
                os.remove(f)
            with guard:
                room[0] += size
                done[p[:3]] = (sha, size, guess(files))
                put(os.path.join(to, p.name), files)
                if not files:
                    bad.append('%s %s has no license text at its top (say which file in sources/licenses.list)' % p[:2])
                if not spdx:
                    bad.append("%s's license isn't in sources/licenses.list (its texts look like %s)" % (p.name, guess(files)))
        except Exception as e:
            with guard:
                bad.append('%s: %s' % (p.name, e))
    # One source for two parts (a 32-bit copy) is one after the other: both at once took the file from under each other.
    each = {p.url: threading.Lock() for p in have}

    def alone(p):
        with each[p.url]:
            one(p)
    with concurrent.futures.ThreadPoolExecutor(8) as x:
        list(x.map(alone, have))
    rust, more = crates(to, os.path.join(out, 'crates'))
    bad += more
    # What's in this repo itself and isn't Hearth's own.
    for f in subprocess.run(['git', '-C', REPO, 'ls-files', 'hosts', 'ui', 'os/system_files', 'LICENSE*'], capture_output=True, text=True).stdout.splitlines():
        if TEXT.search(os.path.basename(f)) and f.endswith(('LICENSE', 'COPYING', '.txt', '.md', 'NOTICE')) and '/archive/' not in f:
            put(os.path.join(to, 'hearth', os.path.dirname(f).replace('/', '-') or 'hearth'), [(os.path.basename(f), open(os.path.join(REPO, f), 'rb').read())])
    with open(os.path.join(to, 'LIST.txt'), 'w') as f:
        f.write("What Hearth from scratch is made of. Each part's license text is in the folder of its name, a Rust part's in rust/, and what's in\n"
                "Hearth's own programs in hearth/. Hearth's own work is under GPL-3.0-or-later.\n\n")
        for p in sorted(have, key=lambda p: p.name.lower()):
            f.write('%-28s %-16s %-44s %s\n' % (p.name, p.version, lic.get(p.name, ('?',))[0], p.url))
        f.write('\nRust parts\n\n')
        for r in sorted(rust):
            f.write('%-28s %-16s %-44s %s\n' % r[:4])
    with open(os.path.join(to, '.made-from'), 'w') as f:
        f.write(stamp() + '\n')
    with open(os.path.join(out, 'SOURCES.txt'), 'w') as f:
        for p in sorted(have):
            sha, size, looks = done.get(p[:3], ('', 0, ''))
            f.write('\t'.join([p.name, p.version, p.url, sha, str(size), lic.get(p.name, ('?',))[0], looks]) + '\n')
        for r in sorted(rust):
            f.write('\t'.join(('crate:' + r[0], r[1], r[4] if r[4].startswith('git+') else 'https://static.crates.io/crates/%s/%s-%s.crate' % (r[0], r[0], r[1]), '', '', r[2], '')) + '\n')
    print('::notice title=Sources::%d parts, %d MB of source as fetched; %d Rust parts; %d without all they need' % (len(have), room[0] >> 20, len(rust), len(bad)))
    return bad


README = """The source of this Hearth from scratch, everything it was built from.

SOURCES.txt    every part: its name, version, where it came from, sha256, size and license
SHA256SUMS     what each file here has to be
hearth-os-*    Hearth's own programs, and the recipes, patches and scripts everything here is built with (os-bases/scratch: build.sh first)
crates/        the parts of the Rust programs, as crates.io has them
the rest       each project's own release, unchanged; its name begins with 8 letters of its address, since two can share a name
"""


def link(f, to):
    if not os.path.exists(to):
        try:
            os.link(f, to)
        except OSError:
            shutil.copy2(f, to)


def bundle(out, to):
    """The sources as fetched, and what Hearth did to them."""
    os.makedirs(os.path.join(to, 'crates'), exist_ok=True)
    for folder in ('sources', 'crates'):   # (crates: the Rust programs that come from crates.io themselves)
        for f in sorted(os.listdir(os.path.join(out, folder))):
            if os.path.isfile(os.path.join(out, folder, f)):
                link(os.path.join(out, folder, f), os.path.join(to, f))
    kept = {}
    for d, _, files in os.walk(os.path.expanduser('~/.cargo/registry/cache')):
        kept.update({f: os.path.join(d, f) for f in files if f.endswith('.crate')})
    for w in listed(os.path.join(out, 'SOURCES.txt')):
        if w[0].startswith('crate:') and '%s-%s.crate' % (w[0][6:], w[1]) in kept:
            f = '%s-%s.crate' % (w[0][6:], w[1])
            link(kept[f], os.path.join(to, 'crates', f))
    head = subprocess.run(['git', '-C', REPO, 'rev-parse', 'HEAD'], capture_output=True, text=True, check=True).stdout.strip()
    subprocess.run(['git', '-C', REPO, 'archive', '--format=tar.gz', '--prefix=hearth-os-%s/' % head[:9], '-o', os.path.abspath(os.path.join(to, 'hearth-os-%s.tar.gz' % head[:9])), 'HEAD'], check=True)
    shutil.copy2(os.path.join(out, 'SOURCES.txt'), to)
    with open(os.path.join(to, 'README.txt'), 'w') as f:
        f.write(README)
    with open(os.path.join(to, 'SHA256SUMS'), 'w') as s:
        for f in inside(to):
            s.write('%s  %s\n' % (sha256(os.path.join(to, f)), f))


def sha256(f):
    h = hashlib.sha256()
    with open(f, 'rb') as s:
        for b in iter(lambda: s.read(1 << 20), b''):
            h.update(b)
    return h.hexdigest()


def inside(to):
    return sorted(os.path.relpath(os.path.join(d, f), to) for d, _, files in os.walk(to) for f in files if f != 'SHA256SUMS')


def listed(f):
    with open(f) as s:
        return [l.rstrip('\n').split('\t') for l in s if l.strip()]


def check(to, ours=None):
    """What a bundle lacks: every file is what it should be, every part of SOURCES.txt is there, and so is everything of OURS (this repo's
    files that build it; what git has when not said)."""
    bad, sums = [], {}
    with open(os.path.join(to, 'SHA256SUMS')) as s:
        for l in s:
            h, f = l.rstrip('\n').split('  ', 1)
            sums[f] = h
    here = inside(to)
    bad += ['%s is on the list and not here' % f for f in sorted(set(sums) - set(here))] + ["%s is here and not on the list" % f for f in sorted(set(here) - set(sums))]
    bad += ["%s isn't what the list says" % f for f in here if f in sums and sha256(os.path.join(to, f)) != sums[f]]
    have = set(sums.values())
    for w in listed(os.path.join(to, 'SOURCES.txt')):
        if w[0].startswith('crate:'):
            if ('%s-%s.git.tar.gz' if w[2].startswith('git+') else 'crates/%s-%s.crate') % (w[0][6:], w[1]) not in sums:
                bad.append('the Rust part %s %s is missing' % (w[0][6:], w[1]))
        elif w[3] not in have:
            bad.append('%s %s is missing (%s)' % (w[0], w[1], w[2]))
    ours = ours if ours is not None else subprocess.run(['git', '-C', REPO, 'ls-files', 'os-bases/scratch', 'hosts', 'os/system_files', 'ui'], capture_output=True, text=True).stdout.splitlines()
    own = [f for f in here if re.fullmatch(r'hearth-os-[0-9a-f]+\.tar\.gz', f)]
    if len(own) != 1:
        return bad + ["Hearth's own source isn't here once"]
    with tarfile.open(os.path.join(to, own[0])) as t:
        names = {n.split('/', 1)[1] for n in t.getnames() if '/' in n}
    lost = [f for f in ours if f not in names and not f.startswith('"')]
    return bad + ["Hearth's own source lacks %s" % f for f in lost[:20]]


if __name__ == '__main__':
    what, a = (sys.argv + [''])[1], sys.argv[2:]
    if what == 'parts':
        for p in parts():
            print(*p)
    elif what == 'stamp':
        print(stamp())
    elif what in ('wrong', 'collect'):
        bad = wrong() if what == 'wrong' else collect(a[0])
        print(*bad, sep='\n')
        sys.exit(1 if bad else 0)
    elif what == 'same':
        yes = same_source(*a)
        print('%s: %s' % (os.path.basename(a[0]), 'packed another way, what is in it is the recorded source' if yes else 'not the recorded source'))
        sys.exit(0 if yes else 1)
    elif what == 'take':
        f, url, sha = a
        yes = unwrap(f, sha) or same_source(f, sha) or from_tag(url, f, sha)
        print('%s: %s' % (os.path.basename(f), 'not as it was recorded, and its source is the recorded one' if yes else 'not the recorded source'))
        sys.exit(0 if yes else 1)
    elif what == 'bundle':
        bundle(*a)
    elif what == 'check':
        bad = check(a[0])
        print(*bad, sep='\n')
        n = inside(a[0])
        print('::notice title=The bundle::%d files, %d MB, %d of them Rust parts; %d wrong' % (len(n), sum(os.path.getsize(os.path.join(a[0], f)) for f in n) >> 20, sum(f.startswith('crates/') for f in n), len(bad)))
        sys.exit(1 if bad else 0)
    else:
        sys.exit(__doc__)

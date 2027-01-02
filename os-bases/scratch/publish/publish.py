#!/usr/bin/env python3
"""Makes an update for Hearth from scratch ready for the Hearth Store: its files, and what goes into the Store's signed list about them
(init/src/update.rs reads it). It publishes nothing and signs nothing: .github/workflows/scratch-publish.yml does the first, on the
owner's word, and the website's workflow the second, with the owner's key.

  publish.py system VERSION SYSTEM.sqfs LINUX.efi UCODE.img|- URL OUT [NOTE...]
      a whole new system. Its files in pieces (a release's files can't be over 2 GB) in OUT, and OUT/entry.json
  publish.py part ID VERSION FILE.sqfs URL OUT [NOTE...] [--name NAME] [--needs ID=VERSION]...
      one part: a squashfs with the part's files at their places (a kernel's: /boot/linux.efi and its drivers; the start
      program's, hearth-boot: /boot/hearth-boot.efi)
  publish.py add LIST.json ENTRY.json...
      puts entries into a list, in the place of an older one of the same, and raises its number (serial)

URL: where the files will be ("https://github.com/OWNER/REPO/releases/download/TAG")."""
import hashlib
import json
import os
import re
import shutil
import sys

PIECE = int(os.environ.get('PIECE_MB', '1900')) << 20
NAMES = {'kernel': 'Linux, the kernel', 'mesa': 'Graphics drivers (Mesa)', 'glibc': 'The C library', 'hearth-boot': "Brackhorn's start program", 'firmware': 'Firmware for this PC\'s parts', 'mantel': 'Mantel', 'firebox': 'Firebox'}


def stop(why):
    print('error: ' + why)
    sys.exit(1)


def safe(s):
    return bool(re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9._+-]{0,63}', s))


def pieces(path, name, url, out):
    """Copies a file into OUT in pieces; what the list says about it."""
    size, whole, v = os.path.getsize(path), hashlib.sha256(), []
    if not size:
        stop('%s is empty' % path)
    with open(path, 'rb') as f:
        while f.tell() < size:
            as_ = name if size <= PIECE else '%s.%d' % (name, len(v) + 1)
            one, left = hashlib.sha256(), PIECE
            with open(os.path.join(out, as_), 'wb') as to:
                while left and (b := f.read(min(left, 1 << 22))):
                    to.write(b), one.update(b), whole.update(b)
                    left -= len(b)
            v.append({'url': url + '/' + as_, 'size': PIECE - left, 'sha256': one.hexdigest()})
    return {'size': size, 'sha256': whole.hexdigest(), 'pieces': v}


def squashfs(path):
    with open(path, 'rb') as f:
        if f.read(4) != b'hsqs':
            stop('%s is not a squashfs' % path)


def system(version, image, kernel, ucode, url, out, *notes):
    squashfs(image)
    with open(kernel, 'rb') as f:
        if f.read(2) != b'MZ':
            stop('%s is not a kernel firmware can start' % kernel)
    files = {'system.sqfs': pieces(image, 'system.sqfs', url, out), 'linux.efi': pieces(kernel, 'linux.efi', url, out)}
    if ucode != '-':
        files['ucode.img'] = pieces(ucode, 'ucode.img', url, out)
    # (how a PC with Hearth OS gets this one without a USB stick: ../step)
    if os.environ.get('START_EFI'):
        files['start.efi'] = pieces(os.environ['START_EFI'], 'start.efi', url, out)
    return {'systems': [{'name': 'Brackhorn', 'version': version, 'os': 'scratch', 'notes': list(notes), 'files': files}]}


def part(id_, version, file, url, out, *notes, name=None, needs=()):
    squashfs(file)
    if os.path.getsize(file) > PIECE:
        stop('%s is too big for a part (%d MB)' % (id_, os.path.getsize(file) >> 20))
    as_ = '%s-%s.sqfs' % (id_, version)
    p = pieces(file, as_, url, out)
    e = {'id': id_, 'name': name or NAMES.get(id_, id_), 'version': version, 'os': 'scratch', 'url': url + '/' + as_, 'sha256': p['sha256'], 'size': p['size'], 'notes': list(notes)}
    if needs:
        e['needs'] = dict(n.split('=', 1) for n in needs)
    return {'layers': [e]}


def add(path, *entries):
    with open(path, encoding='utf-8') as f:
        lst = json.load(f)
    if not isinstance(lst.get('serial'), int):
        stop('%s has no serial: is it the Store\'s list?' % path)
    for e in entries:
        new = json.load(open(e, encoding='utf-8'))
        for kind, same in (('layers', ('id', 'os')), ('systems', ('os',))):
            for one in new.get(kind, []):
                lst[kind] = [x for x in lst.get(kind, []) if any(x.get(k) != one.get(k) for k in same)] + [one]
    lst['serial'] += 1
    with open(path + '.new', 'w', encoding='utf-8') as f:
        json.dump(lst, f, indent=2, ensure_ascii=False)
        f.write('\n')
    os.replace(path + '.new', path)
    print('serial %d' % lst['serial'])


def main(argv):
    names, needs, rest = [], [], []
    it = iter(argv)
    for a in it:
        if a in ('--name', '--needs'):
            (names if a == '--name' else needs).append(next(it, ''))
        else:
            rest.append(a)
    what, a = (rest[0], rest[1:]) if rest else ('', [])
    if what == 'add' and len(a) >= 2:
        return add(*a)
    if (what, len(a) >= 6) == ('system', True):
        version, url, out = a[0], a[4], a[5]
    elif (what, len(a) >= 5) == ('part', True):
        version, url, out = a[1], a[3], a[4]
        if not safe(a[0]) or a[0] == 'system':
            stop('"%s" can\'t be a part\'s name' % a[0])
    else:
        sys.exit(__doc__)
    if not safe(version):
        stop('"%s" can\'t be a version (the owner gives it)' % version)
    if not url.startswith('https://'):
        stop('the files have to be at an https address')
    shutil.rmtree(out, ignore_errors=True)
    os.makedirs(out)
    e = system(*a) if what == 'system' else part(*a, name=names[0] if names else None, needs=needs)
    with open(os.path.join(out, 'entry.json'), 'w', encoding='utf-8') as f:
        json.dump(e, f, indent=2, ensure_ascii=False)
    print('%s: %d files, %d MB' % (out, len(os.listdir(out)) - 1, sum(os.path.getsize(os.path.join(out, n)) for n in os.listdir(out)) >> 20))


if __name__ == '__main__':
    main(sys.argv[1:])

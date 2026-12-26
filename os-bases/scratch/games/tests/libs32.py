#!/usr/bin/env python3
"""The 32-bit libraries Steam and Proton want from the system, checked against what's in /usr/lib32 (tests.d/40-games.sh, in the virtual
PC, once Steam has set itself up).   libs32.py STEAM_FOLDER PROTON_FOLDER

Every 32-bit program and library of theirs is read: what each is linked to has to be beside it, in Steam's own runtime, or in
/usr/lib32. What they may open by name while running (dlopen) is read from their text too: a name that's nowhere is only said, because
programs try several (libudev.so.1, then .so.0)."""
import os
import re
import struct
import sys

SYSTEM = '/usr/lib32'
# Parts Proton brings for GStreamer plugins and speech that nothing of a game's own needs, whose libraries only Steam's box has (Steam
# starts Proton in it). Outside it (hearth-proton-run) that part isn't there for a 32-bit program, and Wine goes on without it.
ONLY_IN_STEAMS_BOX = {'libvosk.so': 'speech', 'libsoup-3.0.so': 'video streamed off the internet', 'libgraphene-1.0.so': "GStreamer's 3D effects"}
NAME = re.compile(rb'lib[A-Za-z0-9_+.-]{1,40}\.so(?:\.[0-9]+){0,3}(?=\x00)')


def needed(data):
    """The libraries a 32-bit ELF file is linked to; None when it isn't one."""
    if data[:5] != b'\x7fELF\x01':
        return None
    if struct.unpack_from('<H', data, 18)[0] != 3:      # not i386 (Proton has ARM's too)
        return None
    phoff, phsize, phnum = struct.unpack_from('<I', data, 28)[0], *struct.unpack_from('<HH', data, 42)
    loads, dynamic = [], None
    for i in range(phnum):
        kind, off, vaddr, _, filesz = struct.unpack_from('<IIIII', data, phoff + i * phsize)
        if kind == 1:
            loads.append((vaddr, off, filesz))
        elif kind == 2:
            dynamic = (off, filesz)
    if not dynamic:
        return []
    want, strings = [], 0
    for at in range(dynamic[0], dynamic[0] + dynamic[1] - 7, 8):
        tag, val = struct.unpack_from('<II', data, at)
        if tag == 0:
            break
        if tag == 1:
            want.append(val)
        elif tag == 5:
            strings = next((off + val - v for v, off, size in loads if v <= val < v + size), 0)
    return [data[strings + w:data.index(b'\0', strings + w)].decode() for w in want]


def walk(top, skip=()):
    for base, dirs, files in os.walk(top):
        dirs[:] = [d for d in dirs if d not in skip and not os.path.islink(os.path.join(base, d))]
        for f in files:
            p = os.path.join(base, f)
            if os.path.isfile(p) and not os.path.islink(p):
                yield p


def look(name, top, skip, runtime):
    there = {f for _, _, files in os.walk(top) for f in files}
    system = set(os.listdir(SYSTEM))
    read, bad, brought, opened, boxed = 0, {}, set(), {}, {}
    for p in walk(top, skip):
        with open(p, 'rb') as f:
            if f.read(5) != b'\x7fELF\x01':
                continue
            f.seek(0)
            data = f.read()
        libs = needed(data)
        if libs is None:
            continue
        read += 1
        for lib in libs:
            if lib in system or lib == 'ld-linux.so.2':
                continue
            if lib in there:
                brought.add(lib)
            elif lib in runtime:
                brought.add(lib)
            elif any(os.path.basename(p).startswith(x) for x in ONLY_IN_STEAMS_BOX):
                boxed.setdefault(os.path.basename(p), []).append(lib)
            else:
                bad.setdefault(lib, os.path.relpath(p, top))
        for m in NAME.findall(data):
            lib = m.decode()
            if lib not in system and lib not in there and lib not in runtime:
                opened.setdefault(lib, os.path.basename(p))
    print('%s: %d 32-bit files read; brought along: %s' % (name, read, ' '.join(sorted(brought)) or 'nothing'))
    print('%s: may be opened by name, and is nowhere here: %s' % (name, ' '.join('%s(%s)' % x for x in sorted(opened.items())) or 'nothing'))
    for who, libs in sorted(boxed.items()):
        print('%s: only in Steam\'s own box: %s (wants %s)' % (name, who, ' '.join(libs)))
    for lib, who in sorted(bad.items()):
        print('MISSING %s: %s wants %s' % (name, who, lib))
    return read, len(bad)


def main():
    steam, proton = sys.argv[1:3]
    runtime = set()
    for base, _, files in os.walk(os.path.join(steam, 'ubuntu12_32', 'steam-runtime')):
        if 'i386' in base or 'lib32' in base:
            runtime.update(files)
    a, x = look('Steam', steam, ('steam-runtime', 'steam-runtime-sniper', 'steam-runtime-steamrt', 'ubuntu12_64', 'steamrt64', 'userdata', 'steamapps'), runtime)
    b, y = look('Proton', proton, (), runtime)
    print('%d files of Steam and %d of Proton read, %d libraries missing' % (a, b, x + y))
    sys.exit(1 if x + y or not a else 0)


if __name__ == '__main__':
    main()

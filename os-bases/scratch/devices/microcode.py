#!/usr/bin/env python3
"""The processors' own fixes (ucode.img) read the way the kernel reads them before anything else: an uncompressed cpio image with
kernel/x86/microcode/GenuineIntel.bin and AuthenticAMD.bin, Intel's one update after another, AMD's containers one after another.
Says which processors they're for, and fails when it isn't whole or one of the owner's Intel processors isn't in it.

    microcode.py ucode.img
"""
import struct
import sys

# (family, model): the owner's PCs (devices/parts).
MUST = {(6, 0xb7): 'Intel Core i7-14700F (the RTX 5070 desktop)', (6, 0xbe): 'Intel Core i3-N305 (the IdeaPad laptop)'}
NICE = {(0x17, 0x90): 'AMD Ryzen Z2 A (ROG Xbox Ally)', (0x19, 0x74): 'AMD Ryzen Z1 (Legion Go S)', (0x19, 0x44): 'AMD Ryzen Z2 Go (Legion Go S)',
        (0x19, 0x21): 'AMD Ryzen 5000 (the AM4 desktop)'}


def cpio(data):
    """{name: bytes} of an uncompressed newc image."""
    out, at = {}, 0
    while data[at:at + 6] == b'070701':
        f = [int(data[at + 6 + 8 * i:at + 14 + 8 * i], 16) for i in range(13)]
        size, n = f[6], f[11]
        name = data[at + 110:at + 110 + n - 1].decode()
        at = (at + 110 + n + 3) & ~3
        if name == 'TRAILER!!!':
            return out
        out[name.lstrip('./')] = data[at:at + size]
        at = (at + size + 3) & ~3
    raise SystemExit('ucode.img is not a whole, uncompressed start-up image')


def cpu(sig):
    fam, model = sig >> 8 & 15, sig >> 4 & 15
    if fam in (6, 15):
        model |= sig >> 12 & 0xf0
    if fam == 15:
        fam += sig >> 20 & 0xff
    return fam, model


def intel(b):
    """{(family, model): newest revision}; each update's own sum is checked."""
    out, at = {}, 0
    while at < len(b):
        ver, rev, _date, sig, _sum, _loader, _pf, size, total = struct.unpack_from('<9I', b, at)
        size, total = size or 2000, total or 2048
        if ver != 1 or total % 4 or at + total > len(b) or sum(struct.unpack_from('<%dI' % ((size + 48) // 4), b, at)) & 0xffffffff:
            raise SystemExit("Intel's update at %d is damaged" % at)
        for s in [sig] + [struct.unpack_from('<I', b, at + size + 48 + 20 + 12 * i)[0] for i in range(struct.unpack_from('<I', b, at + size + 48)[0] if total > size + 48 else 0)]:
            out[cpu(s)] = max(out.get(cpu(s), 0), rev)
        at += total
    return out


def amd(b):
    """{(family, model): newest patch}"""
    out, at = {}, 0
    while at < len(b):
        magic, kind, size = struct.unpack_from('<3I', b, at)
        if magic != 0x414d44 or kind != 0:
            raise SystemExit("AMD's container at %d is damaged" % at)
        same = {}
        for i in range(size // 16):
            sig, _, _, eq, _ = struct.unpack_from('<IIIHH', b, at + 12 + 16 * i)
            if sig:
                same.setdefault(eq, []).append(sig)
        at += 12 + size
        while at < len(b) and struct.unpack_from('<I', b, at)[0] == 1:
            size = struct.unpack_from('<I', b, at + 4)[0]
            patch, eq = struct.unpack_from('<I', b, at + 12)[0], struct.unpack_from('<H', b, at + 32)[0]
            for s in same.get(eq, []):
                out[cpu(s)] = max(out.get(cpu(s), 0), patch)
            at += 8 + size
    return out


if __name__ == '__main__':
    files = cpio(open(sys.argv[1], 'rb').read())
    i, a = intel(files['kernel/x86/microcode/GenuineIntel.bin']), amd(files['kernel/x86/microcode/AuthenticAMD.bin'])
    print('microcode: %d kinds of Intel processor, %d of AMD' % (len(i), len(a)))
    for k, name in {**MUST, **NICE}.items():
        rev = (i if k[0] == 6 else a).get(k)
        print('  %s: %s' % (name, 'revision 0x%x' % rev if rev else "none in it: its fixes come with the PC's own firmware (BIOS)"))
    gone = [n for k, n in MUST.items() if k not in i]
    if gone:
        sys.exit('no microcode for ' + ', '.join(gone))

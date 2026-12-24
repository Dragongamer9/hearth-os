#!/usr/bin/env python3
"""Which parts of the PCs in parts/*.txt this kernel has a driver for.

  coverage.py MODULES_DIR PARTS_DIR      MODULES_DIR: lib/modules/<version> as modules_install makes it

Ends with 1 when a part that's surely in a PC has none. Drivers as files and drivers built in both count. A kind of device
that the kernel handles with no driver of its own is named in CORE.
"""
import fnmatch
import glob
import os
import sys

# Drivers built in that don't list their devices (ACPI's own parts, input the kernel reads itself).
CORE = {'acpi:PNP0C0A:': 'battery', 'acpi:PNP0C0D:': 'button'}


def patterns(folder):
    """(pattern, driver) for every driver, files and built in."""
    out = []
    with open(os.path.join(folder, 'modules.alias')) as f:
        for line in f:
            w = line.split()
            if len(w) >= 3 and w[0] == 'alias':
                out.append((w[1], w[2]))
    built_in = os.path.join(folder, 'modules.builtin.modinfo')
    if os.path.exists(built_in):
        with open(built_in, 'rb') as f:
            for item in f.read().split(b'\0'):
                name, _, rest = item.decode('utf-8', 'replace').partition('.')
                if rest.startswith('alias='):
                    out.append((rest[6:], name + ' (built in)'))
    return out


def drivers(alias, known):
    found = [d for p, d in known if fnmatch.fnmatchcase(alias, p)]
    if not found and alias in CORE:
        found = [CORE[alias] + ' (built in)']
    return sorted(set(found))


def parts(text):
    """(modalias, what, maybe) for each line."""
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith('#'):
            continue
        maybe = line.startswith('?')
        cells = [c.strip() for c in line.lstrip('? ').split(' | ')]
        yield cells[0], cells[1] if len(cells) > 1 else '', maybe


def main():
    known = patterns(sys.argv[1])
    missing = 0
    for path in sorted(glob.glob(os.path.join(sys.argv[2], '*.txt'))):
        with open(path) as f:
            rows = list(parts(f.read()))
        have = 0
        for alias, what, maybe in rows:
            d = drivers(alias, known)
            if d:
                have += 1
                print(f'  {what}: {", ".join(d)}')
            else:
                missing += not maybe
                print(f'  {"maybe there, no driver" if maybe else "NO DRIVER"}: {what} ({alias})')
        print(f'{os.path.basename(path)[:-4]}: {have} of {len(rows)} parts have a driver')
    print(f'{len(known)} kinds of device known; {missing} parts without a driver')
    return 1 if missing else 0


if __name__ == '__main__':
    sys.exit(main())

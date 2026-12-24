#!/usr/bin/env python3
"""Picks the firmware firmware.list names out of linux-firmware (firmware.sh runs it).

  firmware-pick.py LINUX_FIRMWARE FIRMWARE_LIST DEST ASKED

ASKED: the firmware names the kernel's iwlwifi drivers list (modinfo -F firmware). Intel's Wi-Fi has up to 20 versions of
each file, 310 MB: a driver takes the newest one it knows, so of each family only the two newest it can use are kept.
Nvidia's GSP comes in two series; the older one (535) is only a fallback for the newer (570) and is left out when that's there.
"""
import fnmatch
import glob
import os
import re
import shutil
import sys

SETTINGS = {'version', 'sof-bin', 'wireless-regdb', 'intel-ucode', 'alsa-ucm-conf', 'alsa-ucm-cros'}


def wanted(text):
    """The list's folders and files (its comments and versions left out)."""
    for line in text.splitlines():
        line = line.split('#')[0].strip()
        if line and line.split()[0] not in SETTINGS:
            yield line


def links(whence):
    """(link, what it points to) from linux-firmware's WHENCE."""
    for line in whence.splitlines():
        m = re.match(r'Link:\s+"?(.+?)"?\s+->\s+"?(.+?)"?\s*$', line)
        if m:
            yield m.group(1).replace('\\ ', ' '), m.group(2).replace('\\ ', ' ')


def old_iwlwifi(names, asked):
    """Of the iwlwifi files (paths), the ones no driver of this kernel would take."""
    newest = {}
    for a in asked:
        m = re.search(r'(iwlwifi-.+?)-(\d+)\.ucode$', a)
        if m:
            newest[m.group(1)] = max(int(m.group(2)), newest.get(m.group(1), 0))
    families = {}
    for n in names:
        m = re.search(r'(iwlwifi-.+?)-(\d+)\.ucode$', n)
        if m:
            families.setdefault(m.group(1), []).append((int(m.group(2)), n))
    drop = []
    for family, have in families.items():
        have.sort(reverse=True)
        top = newest.get(family)
        usable = [h for h in have if top is None or h[0] <= top] or have
        keep = {n for _, n in usable[:2]}
        drop += [n for _, n in have if n not in keep]
    return drop


def old_gsp(names):
    """Nvidia's older GSP series, where the newer one is there too."""
    by_dir = {}
    for n in names:
        m = re.search(r'^(.*/gsp)/.+-(\d+)\.[\d.]+\.bin$', n)
        if m:
            by_dir.setdefault(m.group(1), {}).setdefault(int(m.group(2)), []).append(n)
    return [n for series in by_dir.values() for v, files in series.items() if v < max(series) for n in files]


def files_under(root):
    return [os.path.relpath(os.path.join(d, f), root) for d, _, fs in os.walk(root) for f in fs]


def main():
    src, listfile, dest, asked = sys.argv[1:5]
    with open(listfile) as f:
        want = list(wanted(f.read()))
    os.makedirs(dest)
    link_names = {}
    with open(os.path.join(src, 'WHENCE'), errors='replace') as f:
        whence = f.read()
    for link, to in links(whence):
        link_names[link] = to
    for w in want:
        found = sorted(glob.glob(os.path.join(src, w)))
        # A name that's only a link in WHENCE counts as there.
        if not found and not any(fnmatch.fnmatch(link, w) for link in link_names):
            print(f"::warning title=Firmware::{w} isn't in this linux-firmware (firmware.list)")
        for p in found:
            to = os.path.join(dest, os.path.relpath(p, src))
            os.makedirs(os.path.dirname(to), exist_ok=True)
            if os.path.isdir(p) and not os.path.islink(p):
                shutil.copytree(p, to, symlinks=True, dirs_exist_ok=True)
            else:
                shutil.copy2(p, to, follow_symlinks=False)
    have = files_under(dest)
    with open(asked) as f:
        drop = old_iwlwifi(have, f.read().split())
    drop += old_gsp(have)
    for n in drop:
        os.remove(os.path.join(dest, n))
    # Links whose end was kept, again and again: a link can lead to another link.
    left = dict(link_names)
    while True:
        made = 0
        for link, to in list(left.items()):
            at = os.path.join(dest, link)
            if os.path.lexists(at):
                del left[link]
            elif os.path.exists(os.path.join(os.path.dirname(at), to)):
                os.makedirs(os.path.dirname(at), exist_ok=True)
                os.symlink(to, at)
                del left[link]
                made += 1
        if not made:
            break
    print(f'{len(files_under(dest))} files, {len(drop)} older versions left out')


if __name__ == '__main__':
    main()

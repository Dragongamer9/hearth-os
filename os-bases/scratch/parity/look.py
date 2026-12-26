#!/usr/bin/env python3
"""What Hearth OS on Debian has and a built Hearth from scratch doesn't, looked up in both:  look.py ROOT CONTENTS-amd64.gz [CONTENTS...]
Prints: Debian's packages and the programs each brings that aren't here; Hearth's own system files that aren't here; the lists of what is."""
import gzip, os, pathlib, re, sys

import parity

root = pathlib.Path(sys.argv[1])


def names(*dirs):
    out = set()
    for d in dirs:
        p = root / d
        if p.is_dir():
            out |= {f.name for f in p.iterdir()}
    return out


have = names('bin', 'usr/bin', 'sbin', 'usr/sbin')
lib = names('usr/libexec', 'usr/lib', 'lib')
want = parity.packages()
progs = {}
for c in sys.argv[2:]:
    with gzip.open(c, 'rt', errors='replace') as f:
        for line in f:
            m = re.match(r'(?:usr/)?(?:s?bin|games)/([^/\s]+)\s+(\S+)$', line)
            if m:
                for p in m.group(2).split(','):
                    p = p.rsplit('/', 1)[-1]
                    if p in want:
                        progs.setdefault(p, set()).add(m.group(1))


def show(title, lines):
    text = '%0A'.join(lines)
    for i in range(0, max(len(text), 1), 58000):
        print('::notice title=%s::%s' % (title, text[i:i + 58000]))


show('Packages and what is not here', ['%s: %d programs, missing: %s' % (p, len(progs.get(p, ())), ' '.join(sorted(progs.get(p, set()) - have)) or '-') for p in sorted(want)])
show('Hearth files not here', [f for f in sorted(parity.files()) if not any(os.path.lexists(root / q.lstrip('/')) for q in (f, f.replace('/usr/bin/', '/bin/', 1)))])
show('Programs here', [' '.join(sorted(have))])
for d in ('usr/libexec', 'usr/libexec/nimbus', 'usr/libexec/hearth', 'usr/libexec/hearth/apps', 'usr/lib/systemd/system', 'usr/lib/systemd/user', 'etc/hearth/services', 'etc/hearth/user-services', 'usr/lib/udev/rules.d',
          'usr/lib/sysctl.d', 'usr/lib/modprobe.d', 'usr/share/applications', 'usr/share/polkit-1/rules.d', 'usr/lib/python3.13/site-packages', 'usr/lib/qt6/qml', 'usr/lib/qt6/qml/QtQuick', 'usr/lib/qt6/plugins',
          'usr/share/dbus-1/services', 'usr/share/dbus-1/system-services', 'usr/share', 'usr/lib/gstreamer-1.0', 'usr/lib/dri', 'usr/share/vulkan/icd.d', 'usr/share/hearth', 'usr/share/wayland-sessions', 'etc', 'etc/xdg', 'etc/xdg/autostart'):
    show(d, [' '.join(sorted(names(d)))])

#!/usr/bin/env python3
"""Hearth's own services for Hearth from scratch, taken from where Hearth OS on Debian has them, so there's one of each: os/system_files, and
the ones os-bases/peppermint/build.sh writes while it builds. services.list says which.   units.py put ROOT | check"""
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(HERE.parent))
import brand  # noqa: E402

BUILD = REPO / 'os-bases/peppermint/build.sh'
TOPS = (REPO / 'os/system_files/usr/lib/systemd', REPO / 'os-bases/peppermint/system_files/usr/lib/systemd')
KINDS = ('.service', '.timer', '.path', '.socket')
# What a unit has to know about this system besides (a drop-in beside it).
MORE = {
    # After the packed memory every start makes for itself (zram-start), which stays when this one can't run.
    'hearth-memory.service': '[Unit]\nAfter=zram.service\n\n[Service]\n'
    # (After waits until that has begun, not until it's through: both at once, each took the other's half-made one away and none was left)
    'ExecStartPre=-/bin/sh -c "i=0; while [ ! -e /run/hearth/zram-through ] && [ $i -lt 100 ]; do sleep 0.1; i=$((i + 1)); done"\n',
    # The build machines' virtual PCs aren't players.
    'hearth-counter.service': '[Unit]\nConditionKernelCommandLine=!hearth.test\nConditionKernelCommandLine=!hearth.test.shell\n',
    # Only when you chose something: without these two a Python program would start at every start only to end again.
    'hearth-gamecores.service': '[Unit]\nConditionPathExists=/etc/hearth/hardware.json\n',
    'hearth-app-rules.service': '[Unit]\nConditionPathExists=/etc/hearth/hardware.json\n',
    # The graphics driver's own switch is in debugfs, which nothing else here opens.
    'hearth-screen-psr.service': '[Unit]\nConditionPathExists=/sys/module/i915\n\n[Service]\nExecStartPre=-/bin/sh -c "[ -d /sys/kernel/debug/dri ] || mount -t debugfs debugfs /sys/kernel/debug"\n',
    # A PC without a disc drive has nothing to wait for.
    'hearth-disc-notify.service': '[Unit]\nConditionPathExistsGlob=/dev/sr*\n',
}


# Not from the stick: hearth-init's own word for it (keep.rs), and what hearth-boot says on the start line. Any one of them is enough.
NOT_FROM_STICK = '[Unit]\nConditionPathExists=!/run/hearth/from-stick\nConditionKernelCommandLine=!hearth.stick\nConditionKernelCommandLine=!hearth.installer\n'


def written():
    """{(system|user, name): text} of the units build.sh writes: cat > FILE <<UNIT ... UNIT."""
    out = {}
    for m in re.finditer(r"^[ \t]*cat > /usr/lib/systemd/(system|user)/([a-z0-9@-]+\.(?:service|timer)) <<'?(\w+)'?\n(.*?)^\3$", BUILD.read_text(), re.S | re.M):
        out[m.group(1), m.group(2)] = m.group(4)
    return out


def debian():
    """{(system|user, name): text} of every one of Hearth's own on Debian."""
    out = written()
    for top in TOPS:
        for scope in ('system', 'user'):
            for f in (top / scope).iterdir():
                if f.name.endswith(KINDS) and not f.is_dir():
                    out[scope, f.name] = f.read_text()
    return out


def listed():
    """{name: (on|there|part|no, the rest of the line)}"""
    out = {}
    for line in (HERE / 'services.list').read_text().splitlines():
        w = line.split(None, 1)
        if not w or w[0].startswith('#'):
            continue
        if w[0] == 'stick':
            continue
        rest = w[1].split(None, 2 if w[0] == 'part' else 1)
        name = rest[1] if w[0] == 'part' else rest[0]
        if name in out:
            raise SystemExit('services.list has %s twice' % name)
        out[name] = (w[0], rest[0] if w[0] == 'part' else rest[1].strip() if len(rest) > 1 else '')
    return out


def not_from_stick():
    """{name: why} of the ones that stay off when Hearth runs from the USB stick."""
    out = {}
    for line in (HERE / 'services.list').read_text().splitlines():
        w = line.split(None, 2)
        if w and w[0] == 'stick':
            out[w[1]] = w[2] if len(w) > 2 else ''
    return out


def wrong():
    have, names, out = debian(), listed(), []
    for (_, n) in sorted(have):
        if n not in names:
            out.append('%s isn\'t on services.list' % n)
    for n, (what, why) in names.items():
        if n not in {k[1] for k in have}:
            out.append('%s: Debian doesn\'t have it (any more)' % n)
        if what not in ('on', 'there', 'part', 'no'):
            out.append('%s: "%s"?' % (n, what))
        if what == 'no' and not why:
            out.append('%s isn\'t here, and nobody says why' % n)
    for n, why in not_from_stick().items():
        if not why or not n.endswith('.service') or (n != 'fstrim.service' and names.get(n, ('',))[0] not in ('on', 'there', 'part') and not list(HERE.parent.glob('apps/*/' + n))):
            out.append('stick %s: why, and is it put in?' % n)
    return out


def put(root):
    have, n = debian(), 0
    for name, (what, _) in listed().items():
        if what not in ('on', 'there'):
            continue
        scope, text = next((k[0], t) for k, t in have.items() if k[1] == name)
        d = root / 'usr/lib/systemd' / scope
        d.mkdir(parents=True, exist_ok=True)
        (d / name).write_text(brand.branded(text))      # (what they're called is read in Startup apps and Logs; Debian's own files aren't changed by brand.py)
        if name in MORE:
            (d / (name + '.d')).mkdir(exist_ok=True)
            (d / (name + '.d') / '10-scratch.conf').write_text('# Hearth from scratch (os-bases/scratch/parity/units.py)\n' + MORE[name])
        if what == 'on':
            m = re.search(r'^WantedBy=(\S+)', text, re.M)
            if not m:
                raise SystemExit('%s says nothing about what starts it (WantedBy=)' % name)
            w = d / (m.group(1) + '.wants')
            w.mkdir(exist_ok=True)
            if not (w / name).is_symlink():
                (w / name).symlink_to('../' + name)
        n += 1
    for name in not_from_stick():
        d = root / 'usr/lib/systemd' / ('user' if (root / 'usr/lib/systemd/user' / name).exists() else 'system') / (name + '.d')
        d.mkdir(parents=True, exist_ok=True)
        (d / '20-not-from-the-stick.conf').write_text('# Hearth from scratch (os-bases/scratch/parity/services.list)\n' + NOT_FROM_STICK)
    print('::notice title=Hearth\'s own services::%d put in' % n)


if __name__ == '__main__':
    bad = wrong()
    if bad:
        print(*bad, sep='\n')
        sys.exit(1)
    if sys.argv[1:2] == ['put']:
        put(pathlib.Path(sys.argv[2]))

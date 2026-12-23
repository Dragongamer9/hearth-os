#!/usr/bin/python3
"""Hearth Store › Boot checks (the hearth-boot-checks part): put the fixed boot check in front of the image's own one,
check it first, take it off again.

  hearth-boot-checks-setup.py check      dry runs only (any user): a made-up system with a known answer, the fallback,
                                         and this PC's own /etc as it is now and as a start without your packages sees it
  hearth-boot-checks-setup.py install    (administrator) the same checks, then the two files in /etc; refuses and
                                         changes nothing when any check fails; takes itself off when the image already
                                         has the fix (the package's postinst runs this, again after every update)
  hearth-boot-checks-setup.py undo       (administrator) "Put back the built-in boot check": both files go; only ever
                                         removes files that are ours

What goes in /etc (nothing else is touched):
  /etc/systemd/system-generators/hearth-etc-guard   the POSIX sh wrapper (hearth-boot-checks-guard, with the logic's
                                                    SHA-256 and version written in); systemd runs it instead of the
                                                    image's /usr/lib/systemd/system-generators/hearth-etc-guard
  /etc/hearth/boot-checks/hearth-etc-guard          the fixed generator itself, run by the wrapper with a time limit
  /etc/systemd/system/hearth-boot-good-firebox.service, and its link in multi-user.target.wants
                                                    a start with Firebox counts as good for the automatic fallback, only
                                                    while the image's own hearth-boot-guard doesn't know Firebox
The wrapper hands over to the image's own check on any problem, so a broken or missing copy is the same as no copy.
Takes effect from the next restart; nothing here restarts anything. Status for the Store: /var/lib/hearth/boot-checks/
status.json (read only by the Store's page, never at boot).
"""
import datetime
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

WRAPPER = Path('etc/systemd/system-generators/hearth-etc-guard')
LOGIC = Path('etc/hearth/boot-checks/hearth-etc-guard')
GOOD = Path('etc/systemd/system/hearth-boot-good-firebox.service')
GOOD_WANTS = Path('etc/systemd/system/multi-user.target.wants/hearth-boot-good-firebox.service')
GOOD_MARK = b'# hearth-boot-checks: a start with Firebox counts as good'
GUARD = Path('usr/libexec/nimbus/hearth-boot-guard')
BUILTIN = Path('usr/lib/systemd/system-generators/hearth-etc-guard')
USR_UNITS = Path('usr/lib/systemd/system')
ETC_UNITS = Path('etc/systemd/system')
X11_DM = Path('etc/X11/default-display-manager')
IMAGE_USR = Path('run/hearth/usr-image')       # hearth-unlock binds the image's own /usr here before the layer
STATUS = Path('var/lib/hearth/boot-checks/status.json')
MARK = b"# hearth-boot-checks: the Store's boot check"
VERSION = re.compile(rb'^# hearth-etc-guard-version: ([0-9]+)$', re.M)
SDDM_DROPIN = 'sddm.service.d/50-hearth-etc-guard.conf'
SDDM_TEXT = '[Service]\nExecStartPre=\n'
LEFT_OUT = re.compile(r'^# hearth-etc-guard: (?P<etc>/\S+) is left out this start: (?P<miss>/\S+) is not there\n$')
JUDGED = ('/usr/', '/bin/', '/sbin/', '/lib/', '/lib64/')
RUN_SECONDS = 30
HERE = Path(__file__).resolve().parent


class Refused(Exception):
    """A check failed: nothing is installed (the message is for the person, in plain words)."""


def version_of(data):
    m = VERSION.search(data or b'')
    return int(m.group(1)) if m else None


def payload(folder=HERE):
    folder = Path(folder)
    try:
        return (folder / 'hearth-boot-checks-guard').read_bytes(), (folder / 'hearth-etc-guard').read_bytes()
    except OSError:
        raise Refused("The Boot checks download is incomplete. Get it again in the Store.")


def good_unit(folder=HERE):
    """The service for the automatic fallback, read as the shell and systemd will read it."""
    try:
        unit = (Path(folder) / GOOD.name).read_bytes()
    except OSError:
        raise Refused("The Boot checks download is incomplete. Get it again in the Store.")
    line = re.search(rb"^ExecStart=/bin/sh -c '([^']+)'$", unit, re.M)
    if not unit.startswith(GOOD_MARK) or not line or unit.count(b'ExecStart=') != 1:
        raise Refused("The start check for Firebox isn't the Store's.")
    if subprocess.run(['/bin/sh', '-n'], input=line.group(1).replace(b'$$', b'$'), capture_output=True).returncode:
        raise Refused("The start check for Firebox doesn't read as a shell script.")
    return unit


def good_needed(root='/'):
    """The image's automatic fallback is there and doesn't know Firebox. The image's own copy is what runs."""
    root = Path(root)
    image = root / IMAGE_USR / GUARD.relative_to('usr')
    try:
        return b'firebox' not in (image if image.is_file() else root / GUARD).read_bytes()
    except OSError:
        return False


def good_ours(root):
    p = Path(root) / GOOD
    try:
        return not p.is_symlink() and p.read_bytes().startswith(GOOD_MARK)
    except OSError:
        return False


def remove_good(root):
    root = Path(root)
    if good_ours(root) or not os.path.lexists(root / GOOD):
        if (root / GOOD_WANTS).is_symlink():
            (root / GOOD_WANTS).unlink()
        (root / GOOD).unlink(missing_ok=True)


def install_good(root, unit):
    root = Path(root)
    if os.path.lexists(root / GOOD) and not good_ours(root):
        return     # someone else's: left alone
    atomic_write(root / GOOD, unit, 0o644)
    link = root / GOOD_WANTS
    link.parent.mkdir(parents=True, exist_ok=True)
    if not link.is_symlink() or os.readlink(link) != '../' + GOOD.name:
        if os.path.lexists(link):
            link.unlink()
        os.symlink('../' + GOOD.name, link)


def start_good(root):
    """This start too, not only the next one: it waits for Firebox itself, so it's right to start it any time."""
    if str(root) != '/':
        return
    for cmd in (['systemctl', 'daemon-reload'], ['systemctl', 'start', '--no-block', GOOD.name]):
        try:
            subprocess.run(cmd, timeout=60, capture_output=True)
        except (OSError, subprocess.SubprocessError):
            return


def render(template, logic):
    """The wrapper as it goes in /etc: the logic's SHA-256 and version written in, exactly once each."""
    ver = version_of(logic)
    if ver is None:
        raise Refused("The fixed boot check has no version line.")
    if not template.startswith(b'#!/bin/sh\n') or MARK not in template:
        raise Refused("The boot check wrapper isn't the Store's.")
    if template.count(b'@SHA256@') != 1 or template.count(b'@VERSION@') != 1:
        raise Refused("The boot check wrapper can't be filled in.")
    sha = hashlib.sha256(logic).hexdigest().encode()
    return template.replace(b'@SHA256@', sha).replace(b'@VERSION@', str(ver).encode())


def code_lines(data):
    return [l for l in data.decode('utf-8', 'replace').splitlines() if l.strip() and not l.lstrip().startswith('#')]


def static_checks(wrapper, logic):
    for name, data in (('wrapper', wrapper), ('fixed boot check', logic)):
        if not data.startswith(b'#!/bin/sh\n'):
            raise Refused(f"The {name} isn't a plain shell script.")
        for shell in ('/bin/sh', 'dash'):
            exe = shutil.which(shell) if not shell.startswith('/') else shell
            if exe and os.path.exists(exe):
                r = subprocess.run([exe, '-n'], input=data, capture_output=True)
                if r.returncode:
                    raise Refused(f"The {name} doesn't read as a shell script ({shell}).")
        for line in code_lines(data):
            # Nothing this early may come from python, /var (or /usr/local, which is /var/usrlocal) or the home folder.
            if re.search(r'python|/var/|/usr/local/|/home/', line) and 'not judged' not in line and '/usr/local/*) ;;' not in line:
                raise Refused(f"The {name} uses something that isn't there at boot: {line.strip()}")


def run_wrapper(wrapper_file, logic_file, builtin_file, out, env_extra, limit=10):
    for d in ('normal', 'early', 'late'):
        (out / d).mkdir(parents=True, exist_ok=True)
    env = {'PATH': '/usr/sbin:/usr/bin:/sbin:/bin', 'HEARTH_BOOT_CHECKS_LOGIC': str(logic_file),
           'HEARTH_BOOT_CHECKS_BUILTIN': str(builtin_file), 'HEARTH_BOOT_CHECKS_KMSG': '/dev/null',
           'HEARTH_BOOT_CHECKS_TIMEOUT': str(limit), 'HEARTH_GUARD_KMSG': '/dev/null', 'HEARTH_BOOT_CHECKS_CMDLINE': '/dev/null'}
    env.update(env_extra)
    try:
        r = subprocess.run(['/bin/sh', str(wrapper_file), str(out / 'normal'), str(out / 'early'), str(out / 'late')],
                           env=env, capture_output=True, timeout=RUN_SECONDS)
    except subprocess.TimeoutExpired:
        raise Refused("The boot check took too long in its test run.")
    return r.returncode, r.stderr.decode('utf-8', 'replace')


def tree(folder):
    out = {}
    folder = Path(folder)
    for dirpath, dirnames, filenames in os.walk(folder):
        for n in sorted(dirnames + filenames):
            p = Path(dirpath) / n
            rel = str(p.relative_to(folder))
            if p.is_symlink():
                out[rel] = ('link', os.readlink(p))
            elif p.is_file():
                out[rel] = ('file', p.read_text(errors='replace'))
    return out


def stub_builtin(folder):
    """Stands in for the image's own check in dry runs: anything it writes means the wrapper fell back."""
    p = Path(folder) / 'builtin'
    p.write_text('#!/bin/sh\nmkdir -p "$2" && echo builtin > "$2/FELL-BACK"\n')
    p.chmod(0o755)
    return p


def fake_check(template, logic):
    """A made-up system with a known answer: the wrapper running the fixed check must give exactly this."""
    with tempfile.TemporaryDirectory(prefix='hearth-boot-checks-') as t:
        t = Path(t)
        root, etc, usr = t / 'root', t / 'etc', t / 'root/usr/lib/systemd/system'
        for f in ('sddm.service', 'graphical.target', 'foo.service', 'bar.service'):
            usr.mkdir(parents=True, exist_ok=True)
            (usr / f).write_text('[Service]\nExecStart=/usr/bin/present\n')
        (root / 'usr/bin').mkdir(parents=True)
        (root / 'usr/bin/present').write_text('')
        (etc / 'foo.service.d').mkdir(parents=True)
        os.symlink('/nowhere/gdm3.service', etc / 'display-manager.service')
        (etc / 'foo.service.d/a.conf').write_text('[Service]\nExecStart=\nExecStart=/usr/bin/missing --x\n')
        (etc / 'foo.service.d/b.conf').write_text('[Service]\nExecStart=\nExecStart=/var/lib/hearth/apps/x/run\n')
        (etc / 'foo.service.d/c.conf').write_text('[Service]\nExecStartPre=-/usr/bin/present\n')
        (etc / 'bar.service').write_text('[Service]\nExecStart=/usr/bin/missing2\n')
        x11 = t / 'default-display-manager'
        x11.write_text('/usr/sbin/gdm3\n')
        env = {'HEARTH_GUARD_ROOT': str(root), 'HEARTH_ETC_UNITS': str(etc), 'HEARTH_USR_UNITS': str(usr),
               'HEARTH_X11_DM': str(x11)}
        wrapper = render(template, logic)
        w, lg = t / 'wrapper', t / 'logic'
        w.write_bytes(wrapper)
        lg.write_bytes(logic)
        builtin = stub_builtin(t)
        code, err = run_wrapper(w, lg, builtin, t / 'out', env)
        if code:
            raise Refused(f"The boot check failed its test run ({err.strip()[-200:]}).")
        got = {'early': tree(t / 'out/early'), 'normal': tree(t / 'out/normal'), 'late': tree(t / 'out/late')}
        want = {'early': {
            'display-manager.service': ('link', f'{usr}/sddm.service'),
            'sddm.service.d': None, SDDM_DROPIN: ('file', SDDM_TEXT),
            'foo.service.d': None,
            'foo.service.d/a.conf': ('file', f'# hearth-etc-guard: {etc}/foo.service.d/a.conf is left out this start: /usr/bin/missing is not there\n'),
            'bar.service': ('link', f'{usr}/bar.service'),
        }, 'normal': {}, 'late': {}}
        want['early'] = {k: v for k, v in want['early'].items() if v is not None}
        if got != want:
            raise Refused("The boot check gave an unexpected answer on its test system, so nothing was installed.")
        # The fallback: a copy that isn't the one checked, one that fails and one that hangs each hand over to the
        # built-in check, leaving nothing of their own behind.
        ver = version_of(logic)
        cases = (('changed', wrapper, logic + b'\n# changed\n', 10),
                 ('failing', None, b'#!/bin/sh\n# hearth-etc-guard-version: %d\nmkdir -p "$2/x.service.d"\nexit 3\n' % ver, 10),
                 ('slow', None, b'#!/bin/sh\n# hearth-etc-guard-version: %d\nsleep 30\n' % ver, 1))
        for name, w_bytes, l_bytes, limit in cases:
            w2, lg2, out = t / ('wrapper-' + name), t / ('logic-' + name), t / ('fb-' + name)
            w2.write_bytes(w_bytes or render(template, l_bytes))
            lg2.write_bytes(l_bytes)
            code, err = run_wrapper(w2, lg2, builtin, out, env, limit)
            trees = {d: tree(out / d) for d in ('normal', 'early', 'late')}
            if code or trees != {'normal': {}, 'early': {'FELL-BACK': ('file', 'builtin\n')}, 'late': {}}:
                raise Refused(f"The boot check's fallback to the built-in one didn't work in its test run ({name}).")


def validate(trees, etc, usr, root_prefix):
    """This PC's answer: only the shapes the check makes, each one justified by what's really on disk."""
    if trees['normal'] or trees['late']:
        raise Refused("The boot check wrote something it never should.")
    for rel, (kind, val) in trees['early'].items():
        if kind == 'link' and '/' not in rel:
            to = {'display-manager.service': 'sddm.service', 'default.target': 'graphical.target'}.get(rel, rel)
            if val != f'{usr}/{to}' or not os.path.exists(val):
                raise Refused(f"The boot check would point {rel} somewhere unexpected.")
            continue
        if kind == 'file' and rel == SDDM_DROPIN:
            if val != SDDM_TEXT:
                raise Refused("The boot check's SDDM change isn't the expected one.")
            continue
        m = LEFT_OUT.match(val) if kind == 'file' else None
        if m and rel.count('/') == 1 and rel.split('/')[0].endswith('.d') and m.group('etc') == f'{etc}/{rel}':
            miss = m.group('miss')
            if miss.startswith('/usr/local/') or not miss.startswith(JUDGED) or os.path.lexists(root_prefix + miss):
                raise Refused(f"The boot check would leave out {rel} for a program that's there ({miss}).")
            try:
                text = Path(m.group('etc')).read_text(errors='replace')
            except OSError:
                raise Refused(f"The boot check named {rel}, which can't be read.")
            if not re.search(r'^Exec\w*=[-@:+!]*' + re.escape(miss) + r'(\s|$)', text, re.M):
                raise Refused(f"The boot check would leave out {rel} for a program it doesn't run.")
            continue
        raise Refused(f"The boot check would write something unexpected: {rel}")


def real_check(root, wrapper, logic):
    """This PC's own /etc, as the check sees it now and as a start without your packages (the image's own /usr)."""
    root = Path(root)
    etc, usr = root / ETC_UNITS, root / USR_UNITS
    with tempfile.TemporaryDirectory(prefix='hearth-boot-checks-') as t:
        t = Path(t)
        w, lg = t / 'wrapper', t / 'logic'
        w.write_bytes(wrapper)
        lg.write_bytes(logic)
        builtin = stub_builtin(t)
        views = [('now', '' if str(root) == '/' else str(root), usr)]
        image = root / IMAGE_USR
        if image.is_dir():
            emu = t / 'image-root'
            emu.mkdir()
            os.symlink(image, emu / 'usr')
            for d in ('bin', 'sbin', 'lib', 'lib64'):
                os.symlink(f'usr/{d}', emu / d)
            views.append(('without your packages', str(emu), emu / USR_UNITS))
        for name, prefix, units in views:
            env = {'HEARTH_GUARD_ROOT': prefix, 'HEARTH_ETC_UNITS': str(etc), 'HEARTH_USR_UNITS': str(units),
                   'HEARTH_X11_DM': str(root / X11_DM)}
            out = t / ('out-' + name.replace(' ', '-'))
            code, err = run_wrapper(w, lg, builtin, out, env)
            trees = {d: tree(out / d) for d in ('normal', 'early', 'late')}
            if code or 'FELL-BACK' in trees['early']:
                raise Refused(f"The boot check couldn't run on this PC's settings ({name}): {err.strip()[-200:]}")
            if '.hearth-boot-checks' in trees['normal']:
                raise Refused("The boot check left its work folder behind.")
            validate(trees, etc, units, prefix)


def check(root='/', folder=HERE):
    """Every dry run; returns what installing would do."""
    root = Path(root)
    template, logic = payload(folder)
    wrapper = render(template, logic)
    static_checks(wrapper, logic)
    builtin = root / BUILTIN
    try:
        have = version_of(builtin.read_bytes())
    except OSError:
        raise Refused("Hearth OS's own boot check isn't on this PC, so there would be nothing to fall back to.")
    if not os.access(builtin, os.X_OK):
        raise Refused("Hearth OS's own boot check can't run, so there would be nothing to fall back to.")
    good = good_needed(root)
    good_unit(folder)
    if have is not None and have >= version_of(logic):
        return {'ok': True, 'needed': good, 'generator': False, 'good': good, 'message':
                'Starts with Firebox will count as good.' if good else 'This Hearth OS already has the fixed boot check built in.'}
    current = root / WRAPPER
    if current.is_symlink() or (current.exists() and MARK not in current.read_bytes()):
        raise Refused(f"Something else is already at /{WRAPPER}, so Hearth leaves it alone.")
    fake_check(template, logic)
    real_check(root, wrapper, logic)
    return {'ok': True, 'needed': True, 'generator': True, 'good': good, 'message': 'The fixed boot check passed every test run. It is used from your next restart.'}


def atomic_write(path, data, mode):
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, name = tempfile.mkstemp(prefix='.' + path.name + '-', dir=path.parent)
    try:
        with os.fdopen(fd, 'wb') as handle:
            os.fchmod(handle.fileno(), mode)
            handle.write(data)
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(name, path)
        d = os.open(path.parent, os.O_RDONLY)
        try:
            os.fsync(d)
        finally:
            os.close(d)
    finally:
        Path(name).unlink(missing_ok=True)


def set_status(root, state, message):
    data = {'state': state, 'message': message, 'when': datetime.datetime.now().astimezone().isoformat(timespec='seconds')}
    try:
        atomic_write(Path(root) / STATUS, (json.dumps(data) + '\n').encode(), 0o644)
    except OSError:
        pass
    say(message)


def say(message):
    try:
        subprocess.run(['logger', '-t', 'hearth-boot-checks', message], timeout=5, capture_output=True)
    except (OSError, subprocess.SubprocessError):
        pass


def ours(root):
    p = Path(root) / WRAPPER
    try:
        return not p.is_symlink() and MARK in p.read_bytes()
    except OSError:
        return False


def remove_ours(root):
    """The wrapper first (from then on the image's own check runs), then the logic; never anyone else's file."""
    root = Path(root)
    if ours(root):
        (root / WRAPPER).unlink()
    (root / LOGIC).unlink(missing_ok=True)
    try:
        (root / LOGIC).parent.rmdir()
    except OSError:
        pass


def install(root='/', folder=HERE):
    root = Path(root)
    try:
        result = check(root, folder)
    except Refused as why:
        remove_ours(root)   # an older copy that no longer passes goes too: the image's own check is used
        set_status(root, 'refused', f'{why} The built-in boot check is used.')
        raise
    if not result['good']:
        remove_good(root)      # the image knows Firebox now
    if not result['needed']:
        if ours(root) or (root / LOGIC).exists():
            remove_ours(root)
            set_status(root, 'retired', "Hearth OS now has the fixed boot check built in, so the Store's copy was "
                                        "taken off. Nothing else changed.")
        return result
    try:
        if result['good']:
            install_good(root, good_unit(folder))
            start_good(root)
    except OSError as e:
        remove_good(root)
        set_status(root, 'refused', f"The start check for Firebox couldn't be written ({e}). Nothing else changed.")
        raise Refused("The start check for Firebox couldn't be written. Try again.")
    if not result['generator']:
        remove_ours(root)
        set_status(root, 'on', 'Starts with Firebox count as good now. Hearth OS has the fixed boot check built in.')
        return result
    template, logic = payload(folder)
    wrapper = render(template, logic)
    try:
        atomic_write(root / LOGIC, logic, 0o644)
        atomic_write(root / WRAPPER, wrapper, 0o755)
        if (root / LOGIC).read_bytes() != logic or (root / WRAPPER).read_bytes() != wrapper:
            raise OSError('the files read back differently')
        if subprocess.run(['/bin/sh', '-n', str(root / WRAPPER)], capture_output=True).returncode:
            raise OSError('the wrapper in /etc does not read')
    except OSError as e:
        remove_ours(root)
        set_status(root, 'refused', f"The boot check couldn't be written ({e}). The built-in boot check is used.")
        raise Refused("The boot check couldn't be written. The built-in boot check is used.")
    set_status(root, 'on', 'The fixed boot check is set up. It is used from your next restart.')
    return result


def undo(root='/'):
    remove_ours(root)
    remove_good(root)
    set_status(root, 'off', 'The built-in boot check is used from your next restart.')
    return {'ok': True, 'message': 'The built-in boot check is used from your next restart.'}


def main(argv):
    args = argv[1:]
    root, folder = '/', HERE
    while len(args) >= 2 and args[-2] in ('--root', '--payload'):
        if args[-2] == '--root':
            root = args[-1]
        else:
            folder = Path(args[-1])
        args = args[:-2]
    if len(args) != 1 or args[0] not in ('check', 'install', 'undo'):
        raise Refused('Choose check, install or undo.')
    action = args[0]
    if action == 'check':
        return check(root, folder)
    if root == '/' and os.geteuid() != 0:
        raise Refused('Run this as an administrator.')
    lock = Path(root) / 'etc/hearth/.boot-checks.lock'
    lock.parent.mkdir(parents=True, exist_ok=True)
    with lock.open('a') as handle:
        fcntl.flock(handle, fcntl.LOCK_EX)
        return install(root, folder) if action == 'install' else undo(root)


if __name__ == '__main__':
    try:
        print(json.dumps(main(sys.argv)))
    except (Refused, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))

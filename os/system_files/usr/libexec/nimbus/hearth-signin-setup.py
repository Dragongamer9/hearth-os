#!/usr/bin/python3
"""Install or undo the opt-in SDDM session switch. Run only as administrator."""
import datetime
import fcntl
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

STARTER = Path('usr/local/libexec/hearth/hearth-signin-start')
UNDO_TOOL = STARTER.with_name('hearth-signin-setup.py')
SESSIONS = Path('usr/local/share/wayland-sessions')
BUILTIN_ENTRY = Path('usr/share/wayland-sessions/nimbus.desktop')
# The built-in session as a choice of its own on the login screen ("Hearth (built-in)").
BUILTIN_CHOICE = SESSIONS / 'hearth-builtin.desktop'
DROP_IN = Path('etc/sddm.conf.d/zzzzz-hearth-signin.conf')
# Set up sign-in makes EVERY "Hearth" sign-in go through the starter (hearth-signin.desktop, picked by DROP_IN, and the
# image's own nimbus.desktop, which zzz-nimbus-autologin.conf, Hearth's login screen and a person picking "Hearth"
# use), so the Store's Session is used whichever entry the login screen ends up starting (the owner's NVIDIA PC, Dec 20,
# 2026: sign-ins kept the built-in session after Set up sign-in). The starter falls back to the built-in session by
# itself, and "Hearth (built-in)" is still there to pick (red flag 2). Order: the selection is written last and taken
# away first.
FILES = (STARTER, UNDO_TOOL, SESSIONS / 'hearth-signin.desktop', BUILTIN_CHOICE, BUILTIN_ENTRY, DROP_IN)
OWNER_OFF = Path('etc/hearth/signin-owner-off')
BACKUP = Path('etc/hearth/signin.bak')
BUILTIN = Path('usr/bin/nimbus-session')
SELECTION = b'[Autologin]\nSession=hearth-signin.desktop\n'
# What the last install or undo did, for the Store's Set up sign-in card (never read at sign-in). The package's scripts
# never fail (hearth-signin-deb.sh: a failed postinst leaves dpkg half-configured, and hearth-unlock then starts
# without your packages), so a refusal is told here instead.
STATUS = Path('var/lib/hearth/signin/status.json')


def desktop(name, command):
    return (
        f'[Desktop Entry]\nName={name}\nType=Application\nDesktopNames=Nimbus\n'
        f'Exec=/{command}\nTryExec=/{command.split()[0]}\n'
    ).encode()


def atomic_write(path, data, mode, owner=None):
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, name = tempfile.mkstemp(prefix='.' + path.name + '-', dir=path.parent)
    try:
        with os.fdopen(fd, 'wb') as handle:
            if owner is not None:
                os.fchown(handle.fileno(), *owner)
            os.fchmod(handle.fileno(), mode)
            handle.write(data)
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(name, path)
    finally:
        Path(name).unlink(missing_ok=True)


def settings(path):
    selected = {}
    section = ''
    for line in path.read_text().splitlines():
        line = line.strip()
        if line.startswith('[') and line.endswith(']'):
            section = line[1:-1]
        elif not line.startswith(('#', ';')) and '=' in line:
            key, value = line.split('=', 1)
            selected[section, key.strip()] = value.strip()
    return selected


def check_sddm(root):
    later = [p.name for p in (root / DROP_IN.parent).glob('*.conf') if p.name > DROP_IN.name]
    if later:
        raise ValueError('A later SDDM drop-in takes priority: ' + ', '.join(sorted(later)))
    local = root / 'etc/sddm.conf'
    if local.exists() and ('Autologin', 'Session') in settings(local):
        raise ValueError('/etc/sddm.conf already selects the sign-in session and takes priority.')
    effective = {}
    for folder in ('usr/lib/sddm/sddm.conf.d', 'etc/sddm.conf.d'):
        for path in sorted((root / folder).glob('*.conf')):
            effective.update(settings(path))
    if local.exists():
        effective.update(settings(local))
    dirs = effective.get(('Wayland', 'SessionDir'), '/' + str(SESSIONS))
    if '/' + str(SESSIONS) not in re.split(r'\s*,\s*', dirs):
        raise ValueError('SDDM does not look for login entries in /usr/local/share/wayland-sessions.')
    if not (root / BUILTIN_ENTRY).is_file():
        raise ValueError('The built-in SDDM login entry is missing.')
    if not os.access(root / BUILTIN, os.X_OK) or not (root / BUILTIN).is_file():
        raise ValueError('The built-in Hearth session is missing or cannot run.')


def restore_files(root):
    backup = root / BACKUP
    if not (backup / 'ready').is_file():
        return
    # Remove or restore the SDDM selection before touching any login entries.
    for relative in reversed(FILES):
        path, saved = root / relative, backup / relative
        if saved.is_file():
            st = saved.stat()
            atomic_write(path, saved.read_bytes(), st.st_mode & 0o7777, (st.st_uid, st.st_gid))
        else:
            path.unlink(missing_ok=True)
    shutil.rmtree(backup)


def restore(root):
    restore_files(root)
    atomic_write(root / OWNER_OFF, b'turned off by owner\n', 0o644)


def install(root, starter, *, explicit=False):
    if (root / OWNER_OFF).exists() and not explicit:
        return
    check_sddm(root)
    data = starter.read_bytes()
    undo_tool = Path(__file__).read_bytes()
    subprocess.run(['/bin/sh', '-n'], input=data, check=True)
    if not data.startswith(b'#!/bin/sh\n'):
        raise ValueError('The Hearth starter is missing its shell header.')
    backup = root / BACKUP
    payloads = dict(zip(FILES, (
        data,
        undo_tool,
        desktop('Hearth', STARTER.as_posix()),
        desktop('Hearth (built-in)', 'usr/bin/env HEARTH_SESSION_BUILTIN_FLAG=/dev/null /' + BUILTIN.as_posix()),
        desktop('Hearth', STARTER.as_posix()),
        SELECTION,
    )))
    if (backup / 'ready').exists():
        # Already set up: the newest starter and entries (an older setup made only some of them; the backup already
        # holds what was there before the first one, and a file it doesn't hold is simply removed by Undo).
        if ((root / DROP_IN).is_file() and (root / DROP_IN).read_bytes() == SELECTION
                and (root / STARTER).is_file() and (root / BUILTIN_ENTRY).is_file()):
            for path in FILES:
                if path != DROP_IN:
                    atomic_write(root / path, payloads[path], 0o755 if path == STARTER else 0o644)
            if explicit:
                (root / OWNER_OFF).unlink(missing_ok=True)
            return
        raise ValueError('An earlier switch-over was interrupted. Undo it and try again.')
    # A backup without the ready marker means no destination writes began.
    if backup.exists():
        raise ValueError('An incomplete sign-in backup exists: ' + str(backup))
    backup.mkdir(mode=0o700, parents=True)
    try:
        for relative in FILES:
            path = root / relative
            if path.is_symlink() or (path.exists() and not path.is_file()):
                raise ValueError('Expected a regular file at ' + str(path))
            if path.exists():
                saved = backup / relative
                saved.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(path, saved)
                st = path.stat()
                os.chown(saved, st.st_uid, st.st_gid)
        atomic_write(backup / 'ready', b'', 0o600)
    except Exception:
        shutil.rmtree(backup)
        raise
    try:
        for path in FILES:
            content = payloads[path]
            atomic_write(root / path, content, 0o755 if path == STARTER else 0o644)
        if explicit:
            (root / OWNER_OFF).unlink(missing_ok=True)
    except Exception:
        restore_files(root)
        raise


def set_status(root, state, message):
    data = {'state': state, 'message': message,
            'when': datetime.datetime.now().astimezone().isoformat(timespec='seconds')}
    try:
        atomic_write(Path(root) / STATUS, (json.dumps(data) + '\n').encode(), 0o644)
    except OSError:
        pass


def act(root, action, starter):
    """install / enable / undo, with what happened written for the Store; raises (after recording) on a refusal."""
    root = Path(root)
    try:
        if action in ('install', 'enable'):
            was_on = (root / DROP_IN).is_file() and (root / DROP_IN).read_bytes() == SELECTION
            install(root, starter, explicit=action == 'enable')
            if (root / DROP_IN).is_file() and (root / DROP_IN).read_bytes() == SELECTION:
                if not was_on or action == 'enable':
                    set_status(root, 'on', 'Sign-in is set up to use Session updates from your next sign-in.')
        elif action == 'undo':
            restore(root)
            set_status(root, 'off', 'Your previous sign-in setup is used the next time you sign in.')
        else:
            raise ValueError('Choose install or undo.')
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        what = 'set up' if action != 'undo' else 'undone'
        set_status(root, 'refused', f"Sign-in wasn't {what}: {error} Your sign-in setup wasn't changed.")
        raise


def main(action):
    if os.geteuid() != 0:
        raise ValueError('Run this command as an administrator.')
    lock = Path('/etc/hearth/.signin.lock')
    lock.parent.mkdir(parents=True, exist_ok=True)
    with lock.open('a') as handle:
        fcntl.flock(handle, fcntl.LOCK_EX)
        act(Path('/'), action, Path(__file__).with_name('hearth-signin-start'))
    return {'ok': True, 'message': 'Sign out and back in to apply the sign-in change.'}


if __name__ == '__main__':
    try:
        if len(sys.argv) != 2:
            raise ValueError('Choose install or undo.')
        print(main(sys.argv[1])['message'])
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))

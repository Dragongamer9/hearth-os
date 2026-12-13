#!/usr/bin/python3
"""Install or undo the opt-in SDDM session switch. Run only as administrator."""
import fcntl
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
DROP_IN = Path('etc/sddm.conf.d/zzzzz-hearth-signin.conf')
FILES = (STARTER, UNDO_TOOL, SESSIONS / 'hearth-signin.desktop', BUILTIN_ENTRY, DROP_IN)
OWNER_OFF = Path('etc/hearth/signin-owner-off')
BACKUP = Path('etc/hearth/signin.bak')
BUILTIN = Path('usr/bin/nimbus-session')
SELECTION = b'[Autologin]\nSession=hearth-signin.desktop\n'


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
    if (backup / 'ready').exists():
        if ((root / DROP_IN).is_file() and (root / DROP_IN).read_bytes() == SELECTION
                and all((root / path).is_file() for path in FILES)):
            atomic_write(root / STARTER, data, 0o755)
            atomic_write(root / UNDO_TOOL, undo_tool, 0o644)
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
    payloads = (
        data,
        undo_tool,
        desktop('Hearth', STARTER.as_posix()),
        desktop('Hearth (built-in)', 'usr/bin/env HEARTH_SESSION_BUILTIN_FLAG=/dev/null /' + BUILTIN.as_posix()),
        SELECTION,
    )
    try:
        for path, content in zip(FILES, payloads):
            atomic_write(root / path, content, 0o755 if path == STARTER else 0o644)
        if explicit:
            (root / OWNER_OFF).unlink(missing_ok=True)
    except Exception:
        restore_files(root)
        raise


def main(action):
    if os.geteuid() != 0:
        raise ValueError('Run this command as an administrator.')
    lock = Path('/etc/hearth/.signin.lock')
    lock.parent.mkdir(parents=True, exist_ok=True)
    with lock.open('a') as handle:
        fcntl.flock(handle, fcntl.LOCK_EX)
        if action in ('install', 'enable'):
            install(Path('/'), Path(__file__).with_name('hearth-signin-start'), explicit=action == 'enable')
        elif action == 'undo':
            restore(Path('/'))
        else:
            raise ValueError('Choose install or undo.')
    return {'ok': True, 'message': 'Sign out and back in to apply the sign-in change.'}


if __name__ == '__main__':
    try:
        if len(sys.argv) != 2:
            raise ValueError('Choose install or undo.')
        print(main(sys.argv[1])['message'])
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))

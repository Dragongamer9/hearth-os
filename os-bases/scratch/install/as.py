#!/usr/bin/env python3
"""Runs something as a person, with a session bus and their password keyring open, the way a desktop has it (for tests; works on both the
Debian edition and this one).   as.py NAME PASSWORD COMMAND..."""
import os
import pwd
import sys

p = pwd.getpwnam(sys.argv[1])
run = '/run/user/%d' % p.pw_uid
os.makedirs(run, exist_ok=True)
os.chown(run, p.pw_uid, p.pw_gid)
os.chmod(run, 0o700)
os.initgroups(p.pw_name, p.pw_gid)
os.setgid(p.pw_gid)
os.setuid(p.pw_uid)
os.chdir(p.pw_dir)
env = {'HOME': p.pw_dir, 'USER': p.pw_name, 'LOGNAME': p.pw_name, 'XDG_RUNTIME_DIR': run, 'PATH': '/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin', 'LANG': 'C.UTF-8', 'PW': sys.argv[2],
       'XDG_DATA_DIRS': '/var/lib/flatpak/exports/share:/usr/local/share:/usr/share'}
os.execvpe('dbus-run-session', ['dbus-run-session', '--', 'sh', '-c', 'printf %s "$PW" | gnome-keyring-daemon --unlock --components=secrets >/dev/null 2>&1; sleep 1; "$@"', 'sh'] + sys.argv[3:], env)

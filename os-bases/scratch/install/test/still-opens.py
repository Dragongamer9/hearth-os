#!/usr/bin/env python3
"""On Debian, after the new system was used: does every file it changed in somebody's folder still open here, with nothing lost?
still-opens.py CHANGED HOME WAS   CHANGED: hearth-move's list, a line each ("*sam/.config/x"); WAS: a copy of the folder's small files from before.
What a file says to start (launchers, services' add-ons) has to be here too, and a choice of theirs (settings, default apps) stays theirs.
A line for each file: AFTER KIND ok|LOST|BROKEN|look PATH WHY.  Ends with 1 when one is lost or broken."""
import json
import os
import re
import shutil
import sqlite3
import sys

changed, home, was = sys.argv[1:4]
bad = 0


def lost(a, b, at=''):
    """What A has and B doesn't: keys of settings, however deep."""
    if isinstance(a, dict) and isinstance(b, dict):
        return [x for k in a for x in ([at + str(k)] if k not in b else lost(a[k], b[k], at + str(k) + '.'))]
    return []


def ini(path):
    """{section: {key: value}} of an ini file (.desktop, mimeapps.list, GLib's keyfile, *rc)."""
    got, at = {}, ''
    for x in open(path, encoding='utf-8'):
        x = x.strip()
        if x.startswith('[') and x.endswith(']'):
            at = x[1:-1]
            got.setdefault(at, {})
        elif '=' in x and x[:1] not in '#;':
            k, v = x.split('=', 1)
            got.setdefault(at, {})[k.strip()] = v.strip()
    return got


def not_here(rel, got):
    """What a launcher or a service's add-on starts that isn't on this system."""
    lines = [v for s in got.values() for k, v in s.items() if v and k in ('Exec', 'TryExec', 'ExecStart', 'ExecCondition')]
    if not (rel.endswith('.desktop') or '/systemd/' in rel):
        return []
    names = {x for v in lines for x in re.findall(r"(?<![\w$}])/(?!dev/)[\w.+/-]+", v)}
    first = {re.split(r'\s', v.strip('"'))[0].strip('"') for v in lines}
    return sorted(x for x in names | first if not (os.path.exists(x) or shutil.which(x)))


def apps_not_here(got):
    """The default apps a list names that aren't on this system (it's passed over then, and Debian's own is used)."""
    dirs = [home + '/.local/share/applications', '/usr/share/applications', '/usr/local/share/applications', '/var/lib/flatpak/exports/share/applications']
    apps = {a for s in got.values() for v in s.values() for a in v.split(';') if a.endswith('.desktop')}
    return sorted(a for a in apps if not any(os.path.exists(os.path.join(d, a)) for d in dirs))


for line in open(changed):
    how, rel = line.strip()[:1], line.strip()[1:].split('/', 1)[-1]
    f, old = os.path.join(home, rel), os.path.join(was, rel)
    if how == '-':
        kind, res, why = 'gone', 'look', 'it was there before'
    elif not os.path.isfile(f):
        continue
    else:
        head = open(f, 'rb').read(16)
        kind, res, why = 'file', 'look', '%d bytes, %s' % (os.path.getsize(f), 'new' if how == '+' else 'changed')
        try:
            if head.startswith(b'SQLite format 3'):
                kind = 'database'
                d = sqlite3.connect(f)
                got = d.execute('pragma integrity_check').fetchone()[0]
                tables = {r[0] for r in d.execute("select name from sqlite_master where type='table'")}
                gone = {r[0] for r in sqlite3.connect(old).execute("select name from sqlite_master where type='table'")} - tables if os.path.isfile(old) else set()
                res, why = ('ok', got) if got == 'ok' and not gone else ('BROKEN', '%s, tables gone: %s' % (got, gone))
            elif f.endswith('.json') or head[:1] == b'{':
                kind = 'settings'
                new = json.load(open(f, encoding='utf-8'))
                gone = lost(json.load(open(old, encoding='utf-8')), new) if os.path.isfile(old) and os.path.getsize(old) else []
                res, why = ('ok', 'read, nothing gone') if not gone else ('LOST', 'gone: ' + ', '.join(gone[:8]))
            elif head[:1] == b'[' or f.endswith(('.desktop', 'mimeapps.list')) or '/systemd/' in rel:
                kind, new = 'ini', ini(f)
                was_ = ini(old) if os.path.isfile(old) else {}
                gone = lost(was_, new)
                other = ['%s=%s, was %s' % (k, new[s_][k], v) for s_ in was_ for k, v in was_[s_].items() if s_ in new and new[s_].get(k, v) != v]
                missing = not_here(rel, new)
                res, why = ('LOST', 'gone: ' + ', '.join(gone[:8])) if gone else ('BROKEN', 'not on Debian: ' + ', '.join(missing)) if missing else ('ok', 'read')
                why += ''.join('; now ' + x for x in other[:6])
                if f.endswith('mimeapps.list'):
                    why += '; apps not on Debian: %s' % (', '.join(apps_not_here(new)) or 'none')
            elif f.endswith(('.conf', '.ini', '.desktop', '.dirs', '.list', '.txt', '.log', '.service', '.lua', '.xml', '.css')):
                open(f, encoding='utf-8').read()
                kind, res = 'text', 'ok'
        except (ValueError, OSError, sqlite3.Error) as e:
            res, why = 'BROKEN', str(e)
    bad += res in ('LOST', 'BROKEN')
    print('AFTER %s %s %s (%s)' % (kind, res, rel, why))
print('AFTER-ALL %d lost or broken' % bad)
sys.exit(1 if bad else 0)

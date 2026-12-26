#!/usr/bin/env python3
"""On Debian, after the new system was used: does every file it changed in somebody's folder still open here, with nothing lost?
still-opens.py CHANGED HOME WAS   CHANGED: hearth-move's list, a line each ("*sam/.config/x"); WAS: a copy of the folder's small files from before.
No file stays unjudged: one of a kind that isn't known here counts as broken, so a person looks at it.
What a file says to start (launchers, services' add-ons) has to be here too, and a choice of theirs (settings, default apps) stays theirs.
A line for each file: AFTER KIND ok|LOST|BROKEN PATH WHY.  Ends with 1 when one is lost or broken."""
import json
import os
import re
import shutil
import sqlite3
import stat
import subprocess
import sys
import xml.etree.ElementTree

changed, home, was = sys.argv[1:4]
bad = 0


def lost(a, b, at=''):
    """What A has and B doesn't: keys of settings, however deep."""
    if isinstance(a, dict) and isinstance(b, dict):
        return [x for k in a for x in ([at + str(k)] if k not in b else lost(a[k], b[k], at + str(k) + '.'))]
    if isinstance(a, list) and isinstance(b, list):     # (lists of things with a name of their own: paired devices)
        ids = {x.get('id') for x in b if isinstance(x, dict)}
        return [at + str(x['id']) for x in a if isinstance(x, dict) and x.get('id') and x['id'] not in ids]
    return []


def size_of(path):
    return os.path.getsize(path)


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
    # (hearth-store-units' lines: the helper they start, in Mantel's folder)
    if any('/usr/share/nimbus/desktop/shell' in v for v in lines):
        names |= {'/usr/share/nimbus/desktop/shell/' + x for v in lines for x in re.findall(r'exec /usr/bin/python3 "\$\$d/([\w-]+)"', v)}
    return sorted(x for x in names | first if not (os.path.exists(x) or shutil.which(x)))


def judged(rel, f):
    """(kind, what it is and why Debian takes it) of a file that's none of the usual kinds; None: nobody has thought about this one."""
    b, name, size = open(f, 'rb').read(1 << 20), os.path.basename(rel), os.path.getsize(f)
    st = os.stat(f)
    if name.endswith('.lock') and not size:
        return 'lock', "empty: held only while a settings file is written, by the same code on Debian"
    if rel == '.config/nimbus/.flatpak-gtk-theme' and not size:
        return 'mark', "Mantel's theme (theme/apply.sh): Flatpak apps may see the theme's files. The permission itself is in the shared folder too"
    if name.endswith('.colors') or name in ('kdeglobals', 'kdeglobals.bak'):
        # (with nothing but Mantel's own mark in it, it's the file it began with)
        text = b.decode()
        only = all(x[:1] == '#' or not x.strip() for x in text.splitlines()) and 'Hearth' in text
        return ('colours', "Mantel's theme: %d sections read" % len(ini(f))) if ini(f) or only else None
    if name == 'themerc-override':
        lines = [x for x in b.decode().splitlines() if x.strip() and x[0] != '#']
        return ('colours', "Mantel's theme for the windows: %d lines read" % len(lines)) if lines and all(':' in x for x in lines) else None
    if name.endswith('.svg'):
        return ('picture', "Mantel's theme") if xml.etree.ElementTree.fromstring(b).tag.endswith('svg') else None
    if rel == '.config/pulse/cookie':
        return ('sound', 'the 256 bytes every sound program makes when they are missing') if size == 256 else None
    if name == 'salt' and '/io.github.dragongamer9.hearth.' in rel:
        return ('web view', "WebKit's own; Debian's app is opened with it below") if size == 8 else None
    if name == 'origin' and '/storage/' in rel:
        return ('web view', "WebKit's own; Debian's app is opened with it below") if b'tauri' in b or b'localhost' in b or b'hearth' in b else None
    if rel.startswith('.local/share/keyrings/login.keyring'):
        return ('keyring', "whole; both passwords are read from it below") if b.startswith(b'GnomeKeyring\n\r\0\n') else None
    if rel in ('.local/share/nimbus/link/identity.key', '.local/share/nimbus/link/identity.key.bak'):
        other = f[:-4] if f.endswith('.bak') else f + '.bak'
        same = not os.path.exists(other) or open(other, 'rb').read() == b
        return ('key', "Hearth Link's name for this PC, the same for both systems; only its owner reads it") if size == 32 and same and not stat.S_IMODE(st.st_mode) & 0o77 else None
    if rel == '.local/share/nimbus/hearth-search-run':
        gone = [x for x in set(re.findall(r'(?<![\w$"}])/[\w.+/-]+', '\n'.join(x for x in b.decode().splitlines() if x[:1] != '#'))) - {'/dev/null'} if not os.path.exists(x)]
        ok = subprocess.run(['sh', '-n', f]).returncode == 0
        return ('launcher', "the file search's (hearth-search makes it on Debian too); all it names is here") if ok and not gone else None
    if rel == '.local/share/nimbus/welcome-done' or (rel.startswith('.local/state/hearth/timers/') and name.endswith('.timer')):
        what = "Welcome was shown: Debian doesn't show it again" if name == 'welcome-done' else "when this Hearth's own timer last ran: Debian's systemd doesn't read it"
        return ('mark', what) if b.decode().isprintable() or b.decode().strip().isprintable() else None
    return None


def apps_not_here(got):
    """The default apps a list names that aren't on this system (it's passed over then, and Debian's own is used)."""
    dirs = [home + '/.local/share/applications', '/usr/share/applications', '/usr/local/share/applications', '/var/lib/flatpak/exports/share/applications']
    apps = {a for s in got.values() for v in s.values() for a in v.split(';') if a.endswith('.desktop')}
    return sorted(a for a in apps if not any(os.path.exists(os.path.join(d, a)) for d in dirs))


for line in open(changed):
    how, rel = line.strip()[:1], line.strip()[1:].split('/', 1)[-1]
    f, old = os.path.join(home, rel), os.path.join(was, rel)
    if how == '-':
        kind, res, why = 'gone', 'LOST', 'it was there before'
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
                unit = re.search(r'systemd/user/([^/]+\.service)\.d/', rel)
                if unit and not any(os.path.exists(os.path.join(d, unit[1])) for d in ('/usr/lib/systemd/user', '/etc/systemd/user', home + '/.config/systemd/user')):
                    missing, note = [], "for a service this Debian doesn't have, so nothing reads it"
                else:
                    note = 'read'
                res, why = ('LOST', 'gone: ' + ', '.join(gone[:8])) if gone else ('BROKEN', 'not on Debian: ' + ', '.join(missing)) if missing else ('ok', note)
                why += ''.join('; now ' + x for x in other[:6])
                if f.endswith('mimeapps.list'):
                    why += '; apps not on Debian: %s' % (', '.join(apps_not_here(new)) or 'none')
            elif f.endswith(('.conf', '.ini', '.desktop', '.dirs', '.list', '.txt', '.log', '.service', '.lua', '.xml', '.css')):
                open(f, encoding='utf-8').read()
                kind, res = 'text', 'ok'
            else:
                got = judged(rel, f)
                kind, res, why = (got[0], 'ok', got[1] + ', ' + why) if got else ('file', 'BROKEN', 'nobody has said what this is and whether Debian minds: ' + why + ('' if size_of(f) > 300 else ', it says %r' % open(f, 'rb').read()) if 'key' not in rel else 'not as it should be: ' + why)
        except (ValueError, OSError, sqlite3.Error, xml.etree.ElementTree.ParseError) as e:
            res, why = 'BROKEN', str(e)
    bad += res in ('LOST', 'BROKEN')
    print('AFTER %s %s %s (%s)' % (kind, res, rel, why))
print('AFTER-ALL %d lost or broken' % bad)
sys.exit(1 if bad else 0)

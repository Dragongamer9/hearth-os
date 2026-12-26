#!/usr/bin/env python3
"""On Debian, after the new system was used: does every file it changed in somebody's folder still open here, with nothing lost?
still-opens.py CHANGED HOME WAS   CHANGED: hearth-move's list, a line each ("*sam/.config/x"); WAS: a copy of the folder's small files from before.
A line for each file: AFTER KIND ok|LOST|BROKEN|look PATH WHY.  Ends with 1 when one is lost or broken."""
import json
import os
import sqlite3
import sys

changed, home, was = sys.argv[1:4]
bad = 0


def lost(a, b, at=''):
    """What A has and B doesn't: keys of settings, however deep."""
    if isinstance(a, dict) and isinstance(b, dict):
        return [x for k in a for x in ([at + str(k)] if k not in b else lost(a[k], b[k], at + str(k) + '.'))]
    return []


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
            elif f.endswith('.json') or (head[:1] in b'{[' and head):
                kind = 'settings'
                new = json.load(open(f, encoding='utf-8'))
                gone = lost(json.load(open(old, encoding='utf-8')), new) if os.path.isfile(old) and os.path.getsize(old) else []
                res, why = ('ok', 'read, nothing gone') if not gone else ('LOST', 'gone: ' + ', '.join(gone[:8]))
            elif f.endswith(('.conf', '.ini', '.desktop', '.dirs', '.list', '.txt', '.log', '.service', '.lua', '.xml', '.css')):
                open(f, encoding='utf-8').read()
                kind, res = 'text', 'ok'
        except (ValueError, OSError, sqlite3.Error) as e:
            res, why = 'BROKEN', str(e)
    bad += res in ('LOST', 'BROKEN')
    print('AFTER %s %s %s (%s)' % (kind, res, rel, why))
print('AFTER-ALL %d lost or broken' % bad)
sys.exit(1 if bad else 0)

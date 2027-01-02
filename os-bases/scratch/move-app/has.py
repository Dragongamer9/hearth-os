#!/usr/bin/env python3
"""What Brackhorn has, by name, for the look on Hearth OS before Brackhorn is there (init/src/moving.rs, `brackhorns`): made from the system itself.
has.py ROOT OUT.json"""
import json, os, sys
root, out = sys.argv[1:]
files = set()
for d in ('bin', 'usr/bin', 'usr/libexec/hearth/apps'):
    at = os.path.join(root, d)
    if os.path.isdir(at): files |= {f'{d}/{n}' for n in os.listdir(at)}
files |= {p for p in ('usr/lib/hearth-decky/PluginLoader', 'usr/libexec/fprintd', 'usr/sbin/upsd') if os.path.lexists(os.path.join(root, p))}
text = {}
for p in ('usr/share/hearth/store/extras.json', 'etc/passwd', 'etc/group'):
    try: text[p] = open(os.path.join(root, p), encoding='utf-8').read()
    except OSError: pass
files -= set(text); assert len(files) > 100, 'that is no Brackhorn'
json.dump({'files': sorted(files), 'text': text}, open(out, 'w'))
print(len(files), 'programs')

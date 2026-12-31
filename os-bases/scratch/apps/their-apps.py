#!/usr/bin/env python3
"""On Brackhorn Desktop its own apps are the ones people get (the owner, Dec 30, 2026: "we are using the DEs built in apps and not our own that
we made"). ROOT's app entries: ours that do the same stay out of that desktop's menu (they're still there for the desktop from before), and what
the desktop's apps can open, they open.   their-apps.py ROOT"""
import os
import re
import sys

# Ours: the desktop's own that does the same. An app of ours that isn't here has none (the Store, Forge, Clock...).
SAME = {'hearth-files': 'files', 'hearth-terminal': 'terminal', 'hearth-text': 'notepad', 'hearth-photos': 'viewer', 'hearth-player': 'videos', 'hearth-calculator': 'calculator',
        'hearth-recorder': 'recorder', 'hearth-capture': 'screenshot', 'hearth-tasks': 'monitor', 'hearth-resmon': 'monitor', 'hearth-settings': 'settings'}


def entry(path):
    with open(path, encoding='utf-8') as f:
        return f.read()


def main(root):
    apps = os.path.join(root, 'usr/share/applications')
    there = sorted(n for n in os.listdir(apps) if n.startswith('brackhorn-') and n.endswith('.desktop'))
    hidden, missing = [], []
    for ours, theirs in SAME.items():
        p = os.path.join(apps, ours + '.desktop')
        if not os.path.exists(p):
            continue
        if 'brackhorn-%s.desktop' % theirs not in there:
            missing.append('%s (for %s)' % (theirs, ours))       # nothing takes its place: it stays
            continue
        t = entry(p)
        only = re.search(r'^OnlyShowIn=(.*)$', t, re.M)
        if only:
            # for the desktop from before only: that's out of this one already, and an entry may only have one of the two
            t = t.replace(only.group(0), 'OnlyShowIn=' + ''.join(d + ';' for d in only.group(1).split(';') if d and d != 'Brackhorn'), 1)
            with open(p, 'w', encoding='utf-8') as f:
                f.write(t)
            hidden.append(ours)
            continue
        t = re.sub(r'^NotShowIn=.*\n', '', t, flags=re.M)
        with open(p, 'w', encoding='utf-8') as f:
            f.write(t.replace('[Desktop Entry]\n', '[Desktop Entry]\nNotShowIn=Brackhorn;\n', 1))
        hidden.append(ours)
    opens = {}
    for n in there:
        m = re.search(r'^MimeType=(.*)$', entry(os.path.join(apps, n)), re.M)
        for kind in filter(None, (m.group(1) if m else '').split(';')):
            opens.setdefault(kind.strip(), n)
    xdg = os.path.join(root, 'etc/xdg')
    os.makedirs(xdg, exist_ok=True)
    with open(os.path.join(xdg, 'brackhorn-mimeapps.list'), 'w', encoding='utf-8') as f:
        f.write('# On Brackhorn Desktop its own apps open what they can (apps/their-apps.py). Your own choices come first, and what is not here is in\n# mimeapps.list as before.\n[Default Applications]\n'
                + ''.join('%s=%s;\n' % kv for kv in sorted(opens.items())))
    print('%d of ours give way: %s; %d kinds of files open in the desktop\'s own' % (len(hidden), ' '.join(hidden), len(opens)))
    for m in missing:
        print('error: the desktop came without %s' % m)
    return bool(missing)


if __name__ == '__main__':
    sys.exit(main(sys.argv[1]))

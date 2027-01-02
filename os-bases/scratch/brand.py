#!/usr/bin/env python3
"""Puts the name Brackhorn where people read it, in a checkout that's about to be built or tested:  brand.py [ROOT] [--list]

The same sources still make Hearth OS on Debian, so the name isn't changed in them but here, right after the checkout, in every job of
scratch-base.yml: what's built and what its tests look for change together. Only words that are read change ("Welcome to Hearth OS"). Names
programs go by (hearth-files, HEARTH_SOUND, /usr/share/hearth, HearthMark, "X-Hearth-Version", "Hearth" alone in quotes: folders, window
titles, a list's keys) stay, and so does "Hearth OS on Debian", which is what the system from before is called."""
import os
import re
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
WHERE = ['hosts', 'os/branding', 'os/system_files', 'os/recovery', 'ui', 'os-bases/scratch']
# other systems' own; what isn't ours; and what's kept from an earlier build by its very words (recipes, cbase.sh), or signed
NOT = re.compile(r'(^|/)(archive|vendor|recipes|sources|devices(?!/sendlogs/)|android[a-z-]*|windows|node_modules|publish)/|^os-bases/scratch/(cbase\.sh|toolchain\.sh|kernel\.config|brand\.py|BUILT|init/src/moving\.rs|init/src/moving/.*|init/src/bin/hearth-move\.rs|step/.*|move-app/.*|session/drive_step\.py|tests\.d/9[89]-.*|install/app/src/(look|pages|main)\.rs|install/debian-disk\.sh|session/drive_move\.py)$'
                 r'|catalog[^/]*\.json|\.(png|jpe?g|svg|webp|webm|woff2?|ttf|otf|ogg|wav|mp3|lock|md|sig|pub|patch|diff|csproj|cs)$')
KEEP = ['Hearth OS on Debian', "Hearth OS on Debian's", 'Hearth OS (Debian)', 'Hearth OS from before', 'Hearth from before', 'Hearth-Organization',
        'Hearth logs']     # (the service that takes logs only takes text that starts so)
WORD = re.compile(r'''(?<![\w/\\.\-@#$])Hearth( OS)?(?![\w/]|\\(?!')|-\w|\.\w)''')     # (Hearth\'s is a word too)
BIG = re.compile(r'(?<![\w/\\.\-@#$])HEARTH OS(?![\w\-/])')
ALONE = re.compile(r'''(["'`])Hearth\1''')
# alone in quotes and read all the same
READ = [(re.compile(r'''(["']-a["'], ?["'])Hearth(["'])'''), r'\1Brackhorn\2'), (re.compile(r'''(\btext: ["'])Hearth(["'])'''), r'\1Brackhorn\2')]


# Said to people, in files where the same words are a name somewhere else: (file, as it is there, as it's read). One that's no longer there is told.
THERE = [
    ('os/system_files/usr/share/hearth/greeter/greeter-info', "'name': 'Hearth', 'sub'", "'name': 'Brackhorn', 'sub'"),
    ('os/system_files/usr/share/hearth/greeter/Login.qml', 'root.session.name : "Hearth"', 'root.session.name : "Brackhorn"'),
    ('os/system_files/usr/libexec/nimbus/hearth-home-server-helper', "socket.gethostname() or 'Hearth'", "socket.gethostname() or 'Brackhorn'"),
    ('os/system_files/usr/libexec/nimbus/hearth-home-server-helper', "        host = 'Hearth'", "        host = 'Brackhorn'"),
    ('hosts/linux/session/nimbus-session', '--who="Hearth"', '--who="Brackhorn"'),
    ('hosts/linux/desktop/labwc/autostart', 'notify-send -u critical "Hearth"', 'notify-send -u critical "Brackhorn"'),
    ('hosts/linux/desktop/labwc/menu.xml', 'label="Hearth"', 'label="Brackhorn"'),
]
# The commands people type have their new names beside the old ones (names.list, parts.d/99-names.sh): how to use one is told with the new name.
TYPED = re.compile(r'^(os/system_files/usr/bin/|os-bases/scratch/(init/src/bin|services/hearth-sys/src|programs/handy/src|games|keyring/src)/)')
USAGE = re.compile(r'(?<=usage: )(?:hearth|nimbus)-[a-z][a-z-]*')
HELP = re.compile(r'\A(#![^\n]*python[^\n]*\n""")(.*?)(""")', re.S)      # (what these print as their help)
OURS = re.compile(r'(?m)^( {2,}|)((?:hearth|nimbus)-[a-z][a-z-]*)(?=[ :\n])')


def new_name(old):
    with open(os.path.join(HERE, 'names.list'), encoding='utf-8') as f:
        words = [x.split() for x in f if x.strip() and x[0] != '#']
    what = old.split('-', 1)[1]
    if ['theirs', what] in words:
        return old
    return next((w[2] for w in words if w[0] == 'name' and w[1] == old), 'brackhorn-' + what)


def said_here(file, text):
    """What's only read in this one file."""
    for f, was, now in THERE:
        if f == file:
            if was not in text:
                print('brand: %s no longer says %s' % (f, was), file=sys.stderr)
            text = text.replace(was, now)
    if TYPED.search(file):
        text = USAGE.sub(lambda m: new_name(m.group(0)), text)
        if file.startswith('os/system_files/usr/bin/'):
            text = HELP.sub(lambda m: m.group(1) + OURS.sub(lambda c: c.group(1) + new_name(c.group(2)), m.group(2)) + m.group(3), text)
    return text


def branded(text):
    held = []

    def hold(m):
        held.append(m.group(0))
        return '\0%d\0' % (len(held) - 1)
    for how, to in READ:
        text = how.sub(to, text)
    for k in KEEP:
        text = re.sub(re.escape(k), hold, text)
    text = ALONE.sub(hold, text)
    text = BIG.sub('BRACKHORN', WORD.sub('Brackhorn', text))
    text = re.sub(r'\b([Aa])n Brackhorn', r'\1 Brackhorn', text)
    while '\0' in text:
        text = re.sub('\0(\\d+)\0', lambda m: held[int(m.group(1))], text)
    return text


# the marks, by their file's name (the sources' own are Hearth's fireplace)
PICTURES = {'hearth-logo.png': 'logo-96.png', 'hearth-logo-light.png': 'logo-96.png', 'hearth-logo.svg': 'logo.svg', 'hearth-mark.svg': 'logo.svg', 'mark.svg': 'logo.svg'}


def main():
    root = os.path.abspath(next((a for a in sys.argv[1:] if not a.startswith('-')), os.path.join(HERE, '../..')))
    n = 0
    files = subprocess.run(['git', '-C', root, 'ls-files', '-z'] + WHERE, capture_output=True, text=True, check=True).stdout.split('\0')
    for f in files:
        p = os.path.join(root, f)
        new = PICTURES.get(os.path.basename(f))
        if new and '--list' not in sys.argv and not re.search(r'(^|/)(android[a-z-]*|windows|vendor)/', f):
            shutil.copyfile(os.path.join(HERE, 'brand-pictures', new), p)
            continue
        if not f or NOT.search(f) or os.path.islink(p) or not os.path.isfile(p):
            continue
        try:
            with open(p, encoding='utf-8', newline='') as h:
                was = h.read()
        except UnicodeDecodeError:
            continue
        if '\0' in was or 'earth' not in was and 'HEARTH' not in was and 'nimbus-' not in was:
            continue
        now = said_here(f, branded(was))
        if now != was:
            n += 1
            if '--list' in sys.argv:
                print(f)
                continue
            with open(p, 'w', encoding='utf-8', newline='') as h:
                h.write(now)
    print('brand: %d files say Brackhorn' % n, file=sys.stderr)


if __name__ == '__main__':
    main()

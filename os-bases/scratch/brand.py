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
WORD = re.compile(r'(?<![\w/\\.\-@#$])Hearth( OS)?(?![\w\\/]|-\w|\.\w)')
BIG = re.compile(r'(?<![\w/\\.\-@#$])HEARTH OS(?![\w\-/])')
ALONE = re.compile(r'''(["'`])Hearth\1''')
# alone in quotes and read all the same
READ = [(re.compile(r'''(["']-a["'], ?["'])Hearth(["'])'''), r'\1Brackhorn\2'), (re.compile(r'''(\btext: ["'])Hearth(["'])'''), r'\1Brackhorn\2')]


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
        if '\0' in was or 'earth' not in was and 'HEARTH' not in was:
            continue
        now = branded(was)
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

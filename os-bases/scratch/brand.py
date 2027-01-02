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
NOT = re.compile(r'^hosts/hearth-(apptheme/words|ui/src/words|ui/build)\.rs$|(^|/)(archive|vendor|recipes|sources|devices(?!/sendlogs/)|android[a-z-]*|windows|node_modules|publish)/|^os-bases/scratch/(cbase\.sh|toolchain\.sh|kernel\.config|brand\.py|test_words\.py|apps/test_app_keys\.py|test_kept_words\.py|brand-part\.py|test_brand_part\.py|install/todays-words\.sh|BUILT|init/src/moving\.rs|init/src/moving/.*|init/src/bin/hearth-move\.rs|step/.*|move-app/.*|session/drive_step\.py|tests\.d/9[89]-.*|install/app/src/(look|pages|main)\.rs|install/debian-disk\.sh|session/drive_move\.py)$'
                 r'|catalog[^/]*\.json|\.(png|jpe?g|svg|webp|webm|woff2?|ttf|otf|ogg|wav|mp3|lock|md|sig|pub|patch|diff|csproj|cs)$')
KEEP = ['Hearth OS on Debian', "Hearth OS on Debian's", 'Hearth OS (Debian)', 'Hearth OS from before', 'Hearth from before', 'Hearth-Organization',
        'Hearth logs']     # (the service that takes logs only takes text that starts so)
WORD = re.compile(r'''(?<![\w/\\.\-@#$])Hearth( OS)?(?![\w/]|\\(?!')|-\w|\.\w)''')     # (Hearth\'s is a word too)
BIG = re.compile(r'(?<![\w/\\.\-@#$])HEARTH OS(?![\w\-/])')
CODE = re.compile(r'\btarget: Hearth(?=[;\s])')     # (Mantel's own object of that name, Hearth.qml)
ALONE = re.compile(r'''(["'`])Hearth\1''')
# alone in quotes and read all the same
READ = [(re.compile(r'''(["']-a["'], ?["'])Hearth(["'])'''), r'\1Brackhorn\2'), (re.compile(r'''(\btext: ["'])Hearth(["'])'''), r'\1Brackhorn\2')]


# Files where "Hearth" alone in quotes is only read: a label, a name that stands in for a missing one, a row's title. What's saved and compared there is
# the small word ("hearth"), which stays.
SHOWN = re.compile(r"""(^|/)osk/hearth-osk\.js$|^ui/(index\.html|installer-looks\.js|installer\.html|mantel\.html)$|^hosts/hearthfetch/src/
 |^hosts/hearth-(connect/src/(daemon|lib)|nearby/src/lib|photos/src/system|link/src/(discovery|family|pair|remote_settings|state))\.rs$
 |^hosts/hearth-(disks/ui/index\.html|gaming/ui/mods\.js|tools/ui/logs\.html)$
 |^hosts/hearth-ui/src/(app|studio|studio_model)\.rs$
 |^hosts/hearth-ui/apps/(files/src/(drive|view)|g15/src/(app/view|service)|resmon/src/view|server/src/view|store/src/view|task-manager/src/(apps|devset|pages)|settings/src/(frame|registry|cats/.*))\.rs$
 |^hosts/linux/desktop/(layouts|shell/lock-screens)/hearth\.json$|^hosts/linux/desktop/theme/palettes\.json$
 |^hosts/linux/desktop/shell/(AppBlocksEditor|AppMenuPicker|BarDockEdit|Clipboard|DeskState|DesktopMenu|DeviceSettings|FileManager|Notifications|RadialMenu|ServerDash|SetAppearance|SetDesktopLayout|SetHotspot|SetSounds|SetUpdates|SigninSplash|TaskManagerView)\.qml$
 |^hosts/linux/desktop/shell/(app-blocks|blocks|drive-paths|firehold|polkit-actions|quick|settings-pages)\.js$
 |^hosts/linux/desktop/shell/hearth(-resmon|-settings-values|-stale-launchers|-tasks|_reliability|_tasks_base)(\.py)?$
 |^hosts/decky-hearth-eras/src/model\.ts$|^hosts/linux/session/nimbus-session$
 |^os/system_files/usr/share/hearth/greeter/(greeter-info|Login\.qml)$|^os/system_files/usr/libexec/nimbus/hearth-(admin|signin-setup\.py|home-server-helper)$""", re.X)

# The same in files where those words are a name somewhere else, and words the rules above can't see: (file, as it is there, as it's read). One that's no
# longer there is told.
THERE = [
    ('hosts/linux/desktop/labwc/autostart', 'notify-send -u critical "Hearth"', 'notify-send -u critical "Brackhorn"'),
    ('ui/index.html', 'Screenshots › ${APP}', 'Screenshots › Hearth'),     # (the folder is called that)
    ('hosts/linux/desktop/labwc/menu.xml', 'label="Hearth"', 'label="Brackhorn"'),
    ('hosts/hearth-core/src/desktop_icons.rs', 'with Hearth\\nIcon', 'with Brackhorn\\nIcon'),
    ('hosts/linux/desktop/shell/hearth-winapps', 'through Hearth\\n', 'through Brackhorn\\n'),
    ('hosts/hearth-files-rs/src/files.rs', '"key": "system", "name": "Hearth"', '"key": "system", "name": "Brackhorn"'),
    ('hosts/linux/desktop/shell/hearth-files', "'key': 'system', 'name': 'Hearth'", "'key': 'system', 'name': 'Brackhorn'"),
    ('hosts/hearth-ui/apps/store/src/w11.rs', '"Hearth\\nparts"', '"Brackhorn\\nparts"'),
    ('hosts/hearth-tools/ui/logs.html', 'No Hearth logs yet', 'No Brackhorn logs yet'),
    ('hosts/hearth-core/src/bridge.rs', '"title": "Hearth", "app": "hearth"', '"title": "Brackhorn", "app": "hearth"'),
    ('hosts/hearth-rs/src/gamemode.rs', '{ "Hearth".to_string() }', '{ "Brackhorn".to_string() }'),
    ('hosts/linux/session/install-session.sh', '\\"Hearth\\"', '\\"Brackhorn\\"'),
    ('hosts/decky-hearth-look/defaults/hearth-classic.css', 'content:"Hearth"', 'content:"Brackhorn"'),
]
# The commands people type have their new names beside the old ones (names.list, parts.d/99-names.sh): how to use one is told with the new name.
TYPED = re.compile(r'^(os/system_files/usr/bin/|hosts/(hearth-[a-z-]+|hearthfetch)/(apps/[a-z0-9-]+/)?src/|os-bases/scratch/(init/src/bin|services/hearth-sys/src|programs/handy/src|games|keyring/src)/)')
USAGE = re.compile(r'(?<=usage: )(?:hearth|nimbus)-[a-z][a-z-]*(?![\w.])')
HELP = re.compile(r'\A(#![^\n]*python[^\n]*\n""")(.*?)(""")', re.S)      # (what these print as their help)
OURS = re.compile(r'(?m)^( {2,}|)((?:hearth|nimbus)-[a-z][a-z-]*)(?=[ :\n])')

# (a Rust program's: its help text, and the name it says with its version)
TELLS = re.compile(r'(const (?:USAGE|HELP): &str = ")((?:[^"\\]|\\.)*)(")')
CALLS = re.compile(r'(?<![\w/.@-])(hearth-[a-z][a-z0-9-]*|hearthfetch)(?![\w/]|-|\.\w)')
ABOUT = re.compile(r'(handle_cli\(\s*"[a-z0-9-]+",\s*(?:&format!\(\s*)?")((?:[^"\\]|\\.)*)(")')
VERSION = re.compile(r'(println!\("|handle_cli\(\s*")(hearth-[a-z][a-z0-9-]*|hearthfetch)(?= \{\}", env!\("CARGO_PKG_VERSION|",)')


# The name a program puts before what it says went wrong: the one it's known by. Only what goes to the error output, which no program reads.
PRINTS = re.compile(r'^(hosts/(hearth[a-z-]*|pc-remote-play)/.*\.rs|os-bases/scratch/(init/src|services|programs|games|keyring|log)/.*\.rs|os/system_files/usr/(bin|libexec/(nimbus|hearth))/[^.]*|hosts/linux/(desktop/(shell|theme)|session)/[^/]*)$')
ERRORS = re.compile(r'''(eprintln!\(\s*"|stderr\.write\(f?["']|print\(f?["'](?=[^\n]*file=sys\.stderr)|\becho ["'](?=[^\n]*>&2))((?:hearth|nimbus)-[a-z][a-z0-9-]*|hearthfetch)(?=(?: [a-z]+)?: )''')


def new_name(old):
    with open(os.path.join(HERE, 'names.list'), encoding='utf-8') as f:
        words = [x.split() for x in f if x.strip() and x[0] != '#']
    what = old.split('-', 1)[-1]
    if ['theirs', what] in words:
        return old
    return next((w[2] for w in words if w[0] == 'name' and w[1] == old), 'brackhorn-' + what)


def said_here(file, text):
    """What's only read in this one file."""
    for f, was, now in THERE:
        if f == file:
            # (a name that has to stay, and that the rules above took for a word: put right, in a file that's been through here before too)
            text = text.replace(branded(now), now)
            if was not in text and now not in text:
                print('brand: %s no longer says %s' % (f, was), file=sys.stderr)
            text = text.replace(was, now)
    if PRINTS.search(file):
        text = ERRORS.sub(lambda m: m.group(0)[:-len(m.group(2))] + new_name(m.group(2)), text)
    if SHOWN.search(file):
        text = ALONE.sub(r'\1Brackhorn\1', text)
    if TYPED.search(file):
        text = USAGE.sub(lambda m: new_name(m.group(0)), text)
        if file.endswith('.rs'):
            text = TELLS.sub(lambda m: m.group(1) + CALLS.sub(lambda c: new_name(c.group(1)), m.group(2)) + m.group(3), text)
            text = ABOUT.sub(lambda m: m.group(1) + re.sub(r'(?<![\w/.@-])(hearth-[a-z][a-z0-9-]*)(?= \[| -|\\n|$)', lambda c: new_name(c.group(1)), m.group(2)) + m.group(3), text)
            text = VERSION.sub(lambda m: m.group(1) + new_name(m.group(2)), text)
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
    text = CODE.sub(hold, ALONE.sub(hold, text))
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

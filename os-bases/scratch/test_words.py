#!/usr/bin/env python3
"""Nothing a person reads says Hearth, but for what's in SAYS below, each with why.

  test_words.py            the sources, with the words brand.py puts in them (it's run in a copy in memory: nothing is changed here)
  test_words.py ROOT       and the built system in ROOT: its menu, its services' names, its scripts and pages

It knows a name people read from one programs go by only by its look: "Hearth" with a capital is read, hearth-files and /usr/share/hearth aren't.
Comments don't count. When it finds something: a word that's read belongs in brand.py (SHOWN, or THERE when the same word is a name there too); one that has
to stay belongs in SAYS, with the reason."""
import os
import re
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, '../..'))
sys.path.insert(0, HERE)
import brand  # noqa: E402

# (which file, which words, why)
SAYS = [
    ('', r'Hearth OS on Debian|Hearth OS \(Debian\)|Hearth (OS )?from before', 'the system from before is called that'),
    (r'(^|/)(init/src/(moving|finish|home|recovery)[/.]|init/src/moving/|hearth-move|step/|install/app/|move-app/|drive_(move|step))', '', 'about moving from Hearth OS, by its own name'),
    ('', r'Hearth logs', 'the service that takes sent logs takes only text that starts so'),
    ('', r'''(User-Agent\W+|"-A", "|calling-app-name\W+|Application-Name\W+|server_version\W+|OrganizationName\W+)Hearth''', "what we call ourselves to other people's servers"),
    (r'(^|/)(build\.sh|os-release|hearth_only\.py|hearth-decky)$', r'NAME|OLD_PLUGIN|plugin', 'NAME="Hearth": plugins go by it (people read PRETTY_NAME)'),
    (r'(^|/)decky-hearth-sync/main\.py$', r'OLD_PLUGIN', 'the folder a plugin had before'),
    (r'(^|/)(hearth-rs/(src/main\.rs|src/gamemode\.rs|tauri\.conf\.json)|hearth-core/src/bridge\.rs)$', r'MAIN_TITLE|\.title\(|productName|window_named', "Game Mode's window is found by this title"),
    (r'(^|/)(sortdl\.rs|hearth_files_sortdl\.py|FilesSortDownloads\.qml|hearth-files|hearth_model_store\.py|hearth_printers\.py|hearth-files-rs/src/files\.rs|hearth-link/src/storage\.rs)$', '', "folders people have, and backups' names for them"),
    (r'(^|/)ui/index\.html$', r'Screenshots › Hearth', "the screenshots' folder"),
    (r'(^|/)(init/src/(install|main)\.rs|hearth-takeover)$', r'EFI|APPDATA|AppData|type=', "the start partition's folder, saved in the PC's firmware; a partition's own name; a test's folder"),
    (r'(^|/)hearth-server-apps$', r"'default': 'Hearth'|# Settings", "a game server's world is saved under its name: another default would open an empty one"),
    (r'(^|/)hearth-gaming/src/organizer/', r'installedBy', "written in mods' own files"),
    (r'(^|/)(hearth-controller|hearth-ptt|hearth-discord|hearth-kwin-cast\.c|hearth-seats)$', '', 'names other programs know us by'),
    (r'(^|/)(hearth-theme|nimbus-session)$', r'ColorScheme=|Hearth\.colors|display-name=', "a color scheme's file, and a keyring only Debian makes"),
    (r'(^|/)hearth_panel_pages\.py$', r'replace\(', 'it takes the word out'),
    (r'(^|/)shell/Firehold\.qml$', r'target: Hearth;', "Mantel's own object of that name (Hearth.qml), not a word: changed, the couch's screen is lost"),
    (r'(^|/)log/src/clean\.rs$', r'contains', 'it knows both'),
    (r'(^|/)(hearth-apptheme/words|hearth-ui/src/words|hearth-ui/build)\.rs$', '', 'the rule itself: what an app from the Store changes while it runs'),
    (r'(^|/)(catalog[^/]*|extras)\.json$', '', "the Store's list: the apps' own names, and it's signed"),
    (r'(^|/)hearth-oem-account$|(^|/)os/recovery/', r"'Hearth'|\"Hearth\"", "only on Debian's ready-made PCs"),
]
# What isn't in this system: other desktops' parts, other systems' own, tests.
OUT = re.compile(r'(^|/)(tests?|docs|examples|benches|vendor|archive|windows|node_modules|publish|android[a-z-]*|cosmic|gnome|gnome-shell|kwin|kwin-lock|plasma|plasma-hearth|firehold-plasma|labwc-fedora|blur-demo|for-debian|recipes|sources|parity|tests\.d|checks\.d|checks)(/|$)'
                 r'|(^|/)test_[^/]*$|^hosts/(electron|linux/src|linux/test|pc-remote-play|firehold-comp|hearth-kde|hearth-qml)/|^os/(live|branding)/|^os-bases/scratch/(brand\.py|cbase\.sh|toolchain\.sh|kernel\.config|BUILT|[a-z-]*/?[a-z_]*\.sh|devices/[a-z-]*\.(py|sh)|(session|qt|games|install|programs|keyring|exe|apps)/.*\.(py|sh))$'
                 r'|share/(sddm|licenses|doc|hearth-plasma|wallpapers|kio|gnome-shell|hearth/checks\.d)/|\.(png|jpe?g|svg|webp|webm|woff2?|ttf|otf|ogg|wav|mp3|lock|md|sig|pub|patch|diff|csproj|cs|map|pyc|colors)$')
WORD = re.compile(r'(?<![\w/.@$-])Hearth\b(?![\w/]|-\w|\.\w)|HEARTH OS')
# The apps that are in (apps.list): another's source isn't built here.
APPS, CRATES = set(), {'hearth-core', 'hearth-apptheme', 'hearth-quiet', 'hearth-ui'}
for l in open(os.path.join(HERE, 'apps/apps.list'), encoding='utf-8'):
    w = l.split()
    if len(w) > 3 and w[0][0] != '#':
        CRATES.add(w[1])
        APPS.update({w[0], w[2]})


def here(f):
    """Whether this source is in the system."""
    if OUT.search(f):
        return False
    if m := re.match(r'hosts/hearth-ui/apps/([^/]+)/', f):
        t = open(os.path.join(REPO, 'hosts/hearth-ui/apps', m[1], 'Cargo.toml'), encoding='utf-8').read() if os.path.isfile(os.path.join(REPO, 'hosts/hearth-ui/apps', m[1], 'Cargo.toml')) else ''
        return any(n in APPS for n in re.findall(r'^name *= *"([^"]+)"', t, re.M))
    m = re.match(r'hosts/(hearth[^/]*)/', f)
    return not m or m[1] in CRATES


def read_words(f, text):
    """(line, words) that are read: without comments, a Python file's notes on itself, and a Rust file's tests."""
    if f.endswith('.rs') and (m := re.search(r'#\[cfg\(test\)\]\s*\n(pub )?mod ', text)):
        text = text[:m.start()]
    if (f.endswith('.py') or re.match(r'#![^\n]*python', text)) and '/bin/' not in f:
        text = re.sub(r'(?m)^[ \t]*r?"""[\s\S]*?"""', lambda m: '\n' * m.group(0).count('\n'), text)
    if f.endswith(('.qml', '.js', '.ts', '.css', '.html', '.rs', '.c')):
        text = re.sub(r'(?m)(^|[ \t;{}])/\*[\s\S]*?\*/', lambda m: '\n' * m.group(0).count('\n'), text)
    text = re.sub(r'<!--[\s\S]*?-->', lambda m: '\n' * m.group(0).count('\n'), text)
    for n, l in enumerate(text.split('\n'), 1):
        if 'earth' not in l and 'HEARTH OS' not in l or '"_comment"' in l:
            continue
        said = re.sub(r'(^|\s)(//|#(?![!\[0-9a-fA-F{])|--\s).*', '', l) if not f.endswith(('.json', '.desktop', '.html')) else re.sub(r'^\s*(//|#).*', '', l)
        if WORD.search(said):
            yield n, l.strip()


def allowed(f, l):
    """What's left of the line once every exception is taken out of it says nothing of ours."""
    for where, what, _ in SAYS:
        if re.search(where, f):
            if not what or re.search(what, l) and (where or not WORD.search(re.sub(what, '', l))):
                return True
    return False


def sources():
    files = subprocess.run(['git', '-C', REPO, 'ls-files', '-z'] + brand.WHERE, capture_output=True, text=True, check=True).stdout.split('\0')
    for f in files:
        p = os.path.join(REPO, f)
        if not f or os.path.islink(p) or not os.path.isfile(p) or not here(f):
            continue
        try:
            t = open(p, encoding='utf-8').read()
        except UnicodeDecodeError:
            continue
        yield f, t if brand.NOT.search(f) else brand.said_here(f, brand.branded(t))


def system(root):
    for top in ('bin', 'etc', 'usr/share/applications', 'usr/share/wayland-sessions', 'usr/share/polkit-1', 'usr/share/nimbus', 'usr/share/hearth', 'usr/share/brackhorn', 'usr/libexec/nimbus', 'usr/libexec/hearth', 'usr/lib/systemd'):
        for d, _, names in os.walk(os.path.join(root, top)):
            for n in names:
                p = os.path.join(d, n)
                f = os.path.relpath(p, root)
                if os.path.islink(p) or not os.path.isfile(p) or OUT.search(f) or os.path.getsize(p) > 4 << 20:
                    continue
                try:
                    yield f, open(p, encoding='utf-8').read()
                except (UnicodeDecodeError, PermissionError):
                    continue


def main():
    bad = {}
    used = set()
    for kind in [sources()] + ([system(sys.argv[1])] if len(sys.argv) > 1 else []):
        for f, t in kind:
            for n, l in read_words(f, t):
                if not allowed(f, l):
                    bad.setdefault('%s:%d: %s' % (f, n, l[:170]), 1)
                else:
                    used.update(i for i, (w, x, _) in enumerate(SAYS) if re.search(w, f) and re.search(x, l))
    for b in bad:
        print('WRONG: says Hearth: ' + b)
    for i, s in enumerate(SAYS):
        if i not in used:
            print('WRONG: an exception nothing needs any more: %s (%s)' % (s[2], s[0] or s[1]))
    print('the words: %s' % ('nothing read says Hearth but what has to (%d reasons)' % len(SAYS) if not bad and len(used) == len(SAYS) else '%d wrong' % (len(bad) + len(SAYS) - len(used))))
    sys.exit(bool(bad) or len(used) != len(SAYS))


if __name__ == '__main__':
    main()

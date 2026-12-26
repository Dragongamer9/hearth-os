#!/usr/bin/env python3
"""What Hearth OS on Debian is made of, read from its own build: the packages, files, helpers' commands, Settings pages and Store items that
../PARITY.md has to have a line for.   parity.py [list | check]   (check: what has no line, and what's named there that Debian hasn't, a proof that isn't there; then how many work)"""
import fnmatch
import json
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parents[2]
PARITY = HERE.parent / 'PARITY.md'
DEB = REPO / 'os-bases/peppermint'
WORD = re.compile(r'^[a-z0-9][a-z0-9+.-]+(:i386)?$')


def packages():
    """Every package build.sh asks apt for."""
    text = '\n'.join(l for l in (DEB / 'build.sh').read_text().splitlines() if not l.lstrip().startswith('#'))
    text = re.sub(r'\\\n', ' ', text)
    out = set()
    for m in re.finditer(r'(?:"\$\{APT\[@\]\}"|(?<![\w-])optional)\s+([^\n;&|]*)', text):
        words = m.group(1).split('#')[0].split()
        while words and words[0].startswith(('-', '"$BPO')):
            words.pop(0)
        out |= {w.split(':')[0] for w in words if WORD.match(w)}
    return out


def files():
    """Every file Hearth itself puts into Debian."""
    out = set()
    for top in (REPO / 'os/system_files', DEB / 'system_files'):
        out |= {'/' + str(p.relative_to(top)) for p in top.rglob('*') if p.is_file() or p.is_symlink()}
    return out


STATES = ('works', 'differently', 'not tried', 'missing', 'not needed')
LINE = re.compile(r'^- (works|differently|not tried|missing|not needed) · (.+?) · (.+)$')


def section(title):
    text = PARITY.read_text()
    part = re.search(r'^## %s$(.*?)(?=^## |\Z)' % re.escape(title), text, re.S | re.M)
    if not part:
        raise SystemExit('PARITY.md has no "%s"' % title)
    return part.group(1)


def groups(title):
    """[(state, why, [names])] of a section's lines."""
    out = []
    for line in section(title).splitlines():
        m = LINE.match(line)
        if m:
            out.append((m.group(1), m.group(2), m.group(3).split()))
        elif line.startswith('- '):
            raise SystemExit('PARITY.md: not "- state · why · names": %s' % line[:100])
    return out


def rows():
    """[(what, state, how)] of the first table."""
    out = []
    for line in section('What a person does').splitlines():
        w = [c.strip() for c in line.strip('|').split(' | ')]
        if line.startswith('| ') and len(w) == 3 and w[0] != 'What' and not w[0].startswith('---'):
            out.append(tuple(w))
    return out


def admin_commands():
    """What pkexec hearth-admin does."""
    text = (REPO / 'os/system_files/usr/libexec/nimbus/hearth-admin').read_text()
    text = text[text.index('\ndef system_tools('):]
    out = set()
    for m in re.finditer(r"cmd (?:==|in) (\([^)]*\)|'[^']+')", text):
        out |= set(re.findall(r"'([a-z][a-z-]+)'", m.group(1)))
    return out


def settings_pages():
    """Settings' pages: Mantel's (SetX.qml, the ones that are a page)."""
    out = set()
    for f in (REPO / 'hosts/linux/desktop/shell').glob('Set*.qml'):
        if re.search(r'^SetPage \{', f.read_text(), re.M):
            out.add(f.stem)
    return out


def store_items():
    return {a['id'] for a in json.loads((REPO / 'os/system_files/usr/share/hearth/store/catalog.json').read_text())['apps']}


def releases():
    """ROADMAP.md's sections with something done in them."""
    out, now = set(), None
    for line in (REPO / 'docs/ROADMAP.md').read_text().splitlines():
        if line.startswith('## '):
            now = line[3:].split(' (')[0].strip()
        elif re.match(r'\s*- \[x\]', line) and now:
            out.add(now)
    return out


def services():
    sys.path.insert(0, str(HERE))
    import units
    return {n for _, n in units.debian()}


COVERED = (('Every package', packages), ('Every file of Hearth\'s own', files), ('What hearth-admin does as root', admin_commands),
           ('Every Settings page', settings_pages), ('Every item in the Store\'s list', store_items), ('What the roadmap says is done', releases))


def wrong():
    out = []
    for title, have in COVERED:
        have, seen = have(), {}
        for state, why, names in groups(title):
            for n in (w.replace('_', ' ') for w in names):
                hits = {h for h in have if fnmatch.fnmatchcase(h, n)} if '*' in n else {n} & have
                if not hits:
                    out.append('%s: %s isn\'t on Debian (any more)' % (title, n))
                for h in hits:
                    # (of two patterns it fits, the longer one says it; the same name on two lines doesn't)
                    if seen.get(h) == n:
                        out.append('%s: %s is there twice' % (title, h))
                    if len(n) > len(seen.get(h, '')):
                        seen[h] = n
        out += ['%s: nobody says what becomes of %s' % (title, h) for h in sorted(have - set(seen))]
    for what, state, how in rows():
        if state not in STATES:
            out.append('%s: "%s"?' % (what, state))
        if state == 'works' and not re.search(r'`(?:tests|checks)\.d/|(?:Mantel|program)', how):
            out.append('%s: works, but nothing proves it' % what)
    for proof in set(re.findall(r'`((?:tests|checks)\.d/[\w.-]+)`', PARITY.read_text())):
        if not (HERE.parent / proof).is_file():
            out.append('%s isn\'t there' % proof)
    return out


def count():
    """{state: how many} of the first table."""
    return {s: sum(1 for r in rows() if r[1] == s) for s in STATES}


if __name__ == '__main__':
    if sys.argv[1:] == ['list']:
        for title, have in COVERED:
            print('\n%s\n%s' % (title, ' '.join(sorted(have()))))
    else:
        bad = wrong()
        print(*bad, sep='\n')
        print(', '.join('%d %s' % (n, s) for s, n in count().items()))
        sys.exit(1 if bad else 0)

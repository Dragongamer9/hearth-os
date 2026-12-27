#!/usr/bin/env python3
"""What people read says "Hearth OS", with its number when it has one. The system made from scratch has none yet: its version file says
"scratch", which only tells the Store's lists apart. "Hearth OS scratch" stood in the Store, the tour, About and Settings' home (Dec 2026).

Looked through: the words of every app, page and helper (their strings, not their comments), and every sentence that puts something after
"Hearth OS": it has to be a number for sure, by one of the ways below."""
import ast
import os
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
WHERE = ('hosts/linux/desktop', 'hosts/linux/session', 'hosts/linux/src', 'hosts/hearth-ui', 'hosts/hearth-tools', 'hosts/hearth-gaming', 'hosts/hearthfetch', 'hosts/hearth-link',
         'hosts/hearth-layout', 'hosts/hearth-core', 'hosts/decky-hearth-link', 'hosts/decky-hearth-sync', 'hosts/decky-hearth-music', 'os/system_files', 'os-bases/scratch/install/app/src', 'os-bases/scratch/session',
         'os-bases/scratch/splash', 'os-bases/scratch/boot', 'ui')
SKIP = re.compile(r'/(test|tests|fixtures|node_modules|target|dist|archive)/|/test_|\.(md|svg|png|jpg|ttf|otf|woff2?|lock|po|patch|conf|list|xml|ogg|opus|wav|mp3|webp|ico|gz|bin)$|/tests\.rs$')

# Sentences with something after "Hearth OS" that is a number for sure: the file, words of the line, and why.
NUMBERS = (
    ('SetAbout.qml', 'page.hearthVersion ?', 'hearthVersion is "" without a number'),
    ('SetHome.qml', '/^\\d/.test(page.info.hver', 'asked first'),
    ('SetUpdates.qml', 'page.ver(page.status', 'shown() is "" without a number'),
    ('SetQuick.qml', '/^\\d/.test(updates.current', 'asked first'),
    ('Welcome.qml', 'wl.shortVer', "os-release's VERSION_ID, which from scratch hasn't; it never opens without one"),
    ('hearth-settings-values', "% short, hearth_short", 'after ver[:1].isdigit()'),
    ('hearth-settings-values', '% prev', "bootc's, a Debian edition's"), ('hearth-settings-values', '(os_ready,', "an update's"),
    ('hearth-decky', "entry['min_hearth_os']", "the plugin list's"),
    ('hearth-admin', 'is out', "a release's"),
    ('welcome.html', 'S.info.version ?', 'version() is "" without a number'), ('system-info.html', 'os.hearth ?', 'none without a number'),
    ('proton-manager/src/main.rs', '', "bootc's, a Debian edition's"),
    ('appchannel.rs', 'min_image_version', "the bundle's"), ('logs.rs', 'or Hearth OS', "the part's own, in a log"),
    ('notes/src/main.rs', '{ver}', 'after starts_with a digit'),
    ('settings/src/data.rs', 'shown_version(v)', 'shown_version is "" without a number'),
    ('cats/updates.rs', 'ver(at(u, "booted"))', 'ver() is shown_version'), ('settings/src/frame.rs', '{ver}', 'shown_version'), ('system_about.rs', '{version}', 'shown_version'),
    ('store/src/lib.rs', '', 'os_words itself'), ('store/src/view.rs', 'pt.os', "the part's"),
    ('store/src/w11.rs', 'short_version(&v.version)', "bootc's, a Debian edition's"), ('store/src/w11.rs', 'info.next', "the next one's"),
    ('ideas/src/main.rs', '{os}', "the owner's own app: the number it's planned for"), ('hearth-layout/src/idea.rs', '', "os-release's, which from scratch hasn't"),
    ('ui/index.html', 'v(st.', "bootc's, a Debian edition's (from scratch has no bootc, and no such list)"), ('ui/index.html', 'sysVer?', "bootc's"), ('ui/index.html', 'rollbackQueued', "bootc's"),
    ('hearth-gaming/ui/mods.js', 'S.info.version', "the app's own number"),
    ('decky-hearth-link', 'd.version || ""', "the other device's, which only has one with an update"), ('decky-hearth-link', 'cached[0].version', "a kept update's"),
)


def files():
    for w in WHERE:
        for d, dirs, names in os.walk(ROOT / w):
            dirs[:] = [x for x in dirs if x not in ('node_modules', 'target', 'dist', 'test', 'tests', 'fixtures', '__pycache__', 'gen')]
            for n in names:
                p = pathlib.Path(d, n)
                if not SKIP.search('/' + str(p.relative_to(ROOT))) and p.is_file() and p.stat().st_size < 3_000_000:
                    try:
                        t = p.read_text()
                    except UnicodeDecodeError:
                        continue
                    yield p.relative_to(ROOT), t


def words(path, text):
    """The strings of a file: what it can put on a screen. Comments and Python's docstrings aren't."""
    s = path.suffix
    if s == '.py' or text.startswith(('#!/usr/bin/python3', '#!/usr/bin/env python3')):
        try:
            tree = ast.parse(text)
        except SyntaxError:
            return
        docs = {id(n.body[0].value) for n in ast.walk(tree) if isinstance(n, (ast.Module, ast.FunctionDef, ast.ClassDef, ast.AsyncFunctionDef)) and n.body and isinstance(n.body[0], ast.Expr)}
        for n in ast.walk(tree):
            if isinstance(n, ast.Constant) and isinstance(n.value, str) and id(n) not in docs:
                yield n.lineno, n.value
        return
    if s == '.rs':
        text = text.split('#[cfg(test)]')[0]
    if s in ('.html', '.htm'):
        text = re.sub(r'<!--.*?-->', '', text, flags=re.S)
        for i, l in enumerate(text.split('\n'), 1):
            yield i, l if not l.strip().startswith(('//', '*', '/*')) else ''
        return
    slashes = s in ('.rs', '.qml', '.js', '.ts', '.tsx', '.c', '.h', '.css')
    for i, l in enumerate(text.split('\n'), 1):
        if l.strip().startswith(('//', '/*', '*') if slashes else ('#',)):
            continue
        for m in re.finditer(r'"((?:[^"\\]|\\.)*)"|\'((?:[^\'\\]|\\.)*)\'|`([^`]*)`', l):
            # (what comes after a // that isn't in a string is a comment)
            before = re.sub(r'"(?:[^"\\]|\\.)*"|\'(?:[^\'\\]|\\.)*\'|`[^`]*`', '', l[:m.start()])
            if (slashes and '//' in before) or (not slashes and re.search(r'(^|\s)#', before)):
                break
            yield i, next(g for g in m.groups() if g is not None)


class HearthOsWords(unittest.TestCase):
    def test_nobody_reads_scratch(self):
        bad = []
        for p, t in files():
            if 'scratch' not in t.lower():
                continue
            for n, w in words(p, t):
                # a sentence (a name of a file, a folder or an id isn't one); starting something from scratch is ordinary English
                if re.search(r'\bscratch\b', w, re.I) and re.search(r'[A-Za-z,.] +[A-Za-z]', w) and re.search(r'hearth[^.]{0,30}\bscratch|scratch[^.]{0,12}hearth', w, re.I) and not re.search(r'https?://|/usr/|refs/|\$\(', w):
                    bad.append('%s:%d %s' % (p, n, w[:160]))
        self.assertEqual(bad, [], 'people read these: it\'s "Hearth OS"')

    def test_after_hearth_os_comes_a_number(self):
        bad = []
        after = re.compile(r'Hearth OS (\{[^}]*\}|" ?\+|\' ?\+|%s|\$\{)|HEARTH OS \{')
        for p, t in files():
            if p.suffix == '.rs':
                t = t.split('#[cfg(test)]')[0]
            for n, l in enumerate(t.split('\n'), 1):
                if after.search(l) and not l.strip().startswith(('//', '#', '*')) and not any(f in str(p) and k in l for f, k, _ in NUMBERS):
                    bad.append('%s:%d %s' % (p, n, l.strip()[:170]))
        self.assertEqual(bad, [], 'say why this is always a number (NUMBERS), or use os_words / hearth_os / shown_version')

    def test_the_ways_themselves(self):
        read = lambda p: (ROOT / p).read_text()
        self.assertIn('/^\\d/.test(info.hver', read('hosts/linux/desktop/shell/SetAbout.qml'))
        self.assertIn('/^\\d/.test(v || "") ? v : ""', read('hosts/linux/desktop/shell/SetUpdates.qml'))
        self.assertIn('ver[:1].isdigit()', read('hosts/linux/desktop/shell/hearth-settings-values'))
        self.assertIn('is_ascii_digit()', read('hosts/hearth-core/src/version.rs').split('pub fn image()')[1][:400])
        build = ROOT / 'os-bases/scratch/build.sh'
        if build.exists():
            self.assertIn('PRETTY_NAME="Hearth OS"', build.read_text())


if __name__ == '__main__':
    unittest.main()

#!/usr/bin/env python3
"""No QML object sets the same property twice. Qt refuses the whole file ("Property value set multiple times"), and
for FileManager.qml that took Mantel's shell down in the Glass pictures (Dec 11: a Files tab set border.width in two
places). A small scanner, not a QML parser: it strips strings and comments and counts "name:" at the start of each
statement inside each { } block."""
import pathlib
import unittest

SHELL = pathlib.Path(__file__).resolve().parents[1] / 'desktop' / 'shell'

import re


def check(path):
    src = open(path).read()
    # strip strings and comments
    out=[];i=0;n=len(src)
    while i<n:
        c=src[i]
        if src.startswith('//',i):
            j=src.find('\n',i); i=n if j<0 else j; continue
        if src.startswith('/*',i):
            j=src.find('*/',i); i=n if j<0 else j+2; continue
        if c in '"\'`':
            q=c; i+=1
            while i<n and src[i]!=q:
                if src[i]=='\\': i+=1
                i+=1
            i+=1; out.append('""'); continue
        out.append(c); i+=1
    s=''.join(out)
    stack=[{}]; line=1; probs=[]
    tok=re.compile(r'([{}\n;])|(?:(?<=[\s{;])|^)([A-Za-z_][\w.]*)\s*:(?!:)')
    pos=0
    # statement-start detection: only count "name:" occurring at start of a statement
    stmt_start=True
    i=0
    while i<len(s):
        c=s[i]
        if c=='\n': line+=1; stmt_start=True; i+=1; continue
        if c==';': stmt_start=True; i+=1; continue
        if c=='{': stack.append({}); stmt_start=True; i+=1; continue
        if c=='}':
            if len(stack)>1: stack.pop()
            stmt_start=True; i+=1; continue
        if c in ' \t': i+=1; continue
        if stmt_start:
            m=re.match(r'([A-Za-z_][\w.]*)\s*:(?!:)', s[i:])
            if m and not re.match(r'(case|default)$', m.group(1)):
                k=m.group(1)
                d=stack[-1]
                if k in d: probs.append((path,line,k,d[k]))
                else: d[k]=line
            stmt_start=False
        i+=1
    return probs


class FilesHomePage(unittest.TestCase):
    def test_home_page_quick_access_and_watch(self):
        fm = (SHELL / 'FileManager.qml').read_text()
        self.assertIn('readonly property bool atHome: path === homePage', fm)
        # Quick access from the helper's list (the left menu files those folders under another heading)
        self.assertIn('readonly property var quickAccess: sortPlaces(rawPlaces).filter(', fm)
        # only real folders are watched; a late "gone" from a finished watch is ignored
        self.assertIn('(String(listing.path).startsWith("/") || String(listing.path).startsWith("hearth://"))) ? listing.path : ""', fm)
        ev = fm[fm.index('function folderEvent(word)'):]
        self.assertLess(ev.index('if (watchPath === "") return;'), ev.index('if (word === "gone")'))
        self.assertIn('implicitWidth: Math.min(1180, (screen ? screen.width : 1920) - 60)', fm)


class NoDoubleProperties(unittest.TestCase):
    def test_no_property_named_like_a_change_handler(self):
        # A property "onHome" next to a property "home" is read by Qt as the handler of home's change, so it never
        # held its value: Hearth Files' Home page showed "This folder is empty" with no Quick access (Qt 6.8 and 6.12;
        # found in the Glass pictures, Dec 11). Every on<Name> property needs a name that isn't another one's.
        found = []
        for f in sorted(SHELL.rglob('*.qml')):
            text = f.read_text()
            props = set(re.findall(r'property\s+[\w<>.]+\s+(\w+)', text))
            for p in props:
                m = re.match(r'on([A-Z]\w*)$', p)
                if m and m.group(1)[0].lower() + m.group(1)[1:] in props:
                    found.append('%s: %s' % (f.name, p))
        self.assertEqual(found, [])

    def test_every_shell_file(self):
        found = []
        for f in sorted(SHELL.rglob('*.qml')):
            found += ['%s:%d %s (first at line %d)' % (pathlib.Path(p).name, ln, k, first) for p, ln, k, first in check(str(f))]
        self.assertEqual(found, [])

    def test_it_finds_one(self):
        import tempfile
        with tempfile.NamedTemporaryFile('w', suffix='.qml', delete=False) as f:
            f.write('Rectangle {\n    border.width: 1\n    Text { text: "a: b" }\n    border.width: 2\n}\n')
        self.assertEqual([(ln, k) for _, ln, k, _ in check(f.name)], [(4, 'border.width')])


if __name__ == '__main__':
    unittest.main()

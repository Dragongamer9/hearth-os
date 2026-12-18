#!/usr/bin/env python3
"""No QML id in Mantel's shell is named like a JavaScript global (gc, print, escape, Math, JSON…): Qt refuses the whole
file ("ID illegally masks global JavaScript property"), and with it everything that uses it. In the Mantel overhaul a
card named gc took the notification sheet, its blocks and so Mantel down in pictures runs 18 and 19 (red flag 23)."""
import pathlib
import re
import unittest

SHELL = pathlib.Path(__file__).resolve().parents[3] / 'hosts/linux/desktop/shell'
GLOBALS = {'gc', 'print', 'escape', 'unescape', 'eval', 'isNaN', 'isFinite', 'parseInt', 'parseFloat', 'Math', 'JSON',
           'Date', 'Array', 'Object', 'String', 'Number', 'Boolean', 'Map', 'Set', 'Symbol', 'Promise', 'Reflect', 'Proxy',
           'Error', 'undefined', 'NaN', 'Infinity', 'console', 'Qt', 'qsTr', 'encodeURI', 'decodeURI', 'encodeURIComponent',
           'decodeURIComponent', 'RegExp', 'Function', 'globalThis', 'XMLHttpRequest', 'Intl', 'WeakMap', 'WeakSet'}


class Ids(unittest.TestCase):
    def test_no_id_masks_a_javascript_global(self):
        bad = []
        for f in sorted(SHELL.glob('*.qml')):
            for m in re.finditer(r'\bid:\s*([A-Za-z_]\w*)\s*(?=$|[;}])', f.read_text(errors='replace'), re.M):
                if m.group(1) in GLOBALS:
                    bad.append('%s: id %s' % (f.name, m.group(1)))
        self.assertEqual(bad, [])


    def test_no_property_overrides_an_anchor_line(self):
        # Item's left, right, top, bottom… are FINAL: "Cannot override FINAL property" refuses the file (run 20's
        # BlockFaceFiles.qml had a `property string right`)
        bad = []
        for f in sorted(SHELL.glob('*.qml')):
            text = f.read_text(errors='replace')
            for m in re.finditer(r'\bproperty\s+\w+\s+(left|right|top|bottom|horizontalCenter|verticalCenter|baseline)\b', text):
                owners = re.findall(r'^\s*(?:component\s+\w+:\s*)?([A-Z]\w*)\s*\{', text[:m.start()], re.M)
                if owners and owners[-1] in ('Process', 'Scope', 'QtObject', 'Timer', 'Singleton', 'Connections'):
                    continue            # not an Item: no anchor lines to clash with
                bad.append('%s: property %s' % (f.name, m.group(1)))
        self.assertEqual(bad, [])


    def test_faces_are_handed_their_block_face_by_a_name_they_dont_have(self):
        # `BlockFaceFiles { face: face }` bound the new face's own `face` property to itself (null), so Files' blocks
        # drew nothing in pictures run 21: the inner faces take `host`, and never declare a `face` of their own
        b = (SHELL / 'BlockFace.qml').read_text()
        self.assertIn('BlockFaceFiles { host: face;', b)
        self.assertIn('BlockFacePlay { host: face }', b)
        for n in ('BlockFaceFiles.qml', 'BlockFacePlay.qml'):
            self.assertNotRegex((SHELL / n).read_text(), r'property\s+var\s+face\b')


if __name__ == '__main__':
    unittest.main()

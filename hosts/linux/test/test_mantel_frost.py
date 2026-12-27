"""Mantel's Glass look must not crash Mantel (Dec 12, 2026, issue 510: the owner's Intel laptop restarted Mantel again
and again with Glass picked: "Segmentation fault" in the shell log).

The cause: Frost.qml (Glass's frosted islands) cut its frost to round corners with `layer.effect: <MultiEffect>`. An
item with a layer.effect in one of Mantel's windows is left pointing at its window after Quickshell closes that window
(a scale change, the screen going off and on, the lid closing), and the next change to it crashed Mantel in
QQuickItemPrivate::addToDirtyList. CI reproduces it (.github/workflows/mantel-glass-crash.yml: OpenGL on llvmpipe,
under gdb, crashed in round 2 every time; without the layer.effect, 12 rounds and no crash).
"""
import pathlib
import re
import unittest

SHELL = pathlib.Path(__file__).resolve().parent.parent / 'desktop' / 'shell'


def code(text):
    """The QML without its comments."""
    text = re.sub(r'/\*.*?\*/', '', text, flags=re.S)
    return '\n'.join(re.sub(r'(^|\s)//.*$', '', line) for line in text.split('\n'))


class NoLayerEffect(unittest.TestCase):
    def test_no_layer_effect_in_mantel(self):
        bad = [p.name for p in sorted(SHELL.rglob('*.qml')) if re.search(r'\blayer\.effect\s*:', code(p.read_text(errors='replace')))]
        self.assertEqual(bad, [], 'layer.effect in Mantel crashes it when a window closes (a scale change, the lid); '
                                  'put the effect beside the item and give it the item as its source (Frost.qml)')

    def test_frost_shows_its_corners_beside_it(self):
        frost = code((SHELL / 'Frost.qml').read_text())
        self.assertIn('source: "FrostBlur.qml"', frost)
        self.assertIn('item.source = body', frost)
        self.assertRegex(frost, r'id: body\s+anchors\.fill: parent\s+layer\.enabled: fr\.cornersOn\s+visible: !fr\.cornersOn')
        self.assertNotIn('Qt.createComponent("FrostBlur.qml")', frost)

    def test_the_lock_screens_soft_wallpaper_is_beside_it(self):
        t = code((SHELL / 'LockBlocks.qml').read_text())
        self.assertIn('source: "LockSoft.qml"', t)
        self.assertIn('item.source = wallBody', t)
        self.assertIn('GraphicsInfo.api !== GraphicsInfo.Software', t)
        self.assertNotIn('QtQuick.Effects', t, 'without it the lock screen still comes, sharp')

    def test_square_frost_when_effects_are_missing(self):
        # No graphics card (the software renderer) or no QtQuick.Effects: the frost is drawn itself, square
        frost = code((SHELL / 'Frost.qml').read_text())
        self.assertIn('active: fr.gpu', frost)
        self.assertIn('property bool cornersOn: false', frost)


if __name__ == '__main__':
    unittest.main()

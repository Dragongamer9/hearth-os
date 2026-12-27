"""The menus' search results are a binding (MenuSearch.qml's result, Launcher.qml's hearthAnswers) that calls
Launcher.qml's answersFor. Anything there that starts a timer or process and reads its state made the binding watch it:
on the owner's dad's PC (Nov 21, 2026) the results were rebuilt 20 times a second and Quickshell crashed. SearchSources'
lookup() must only ever be called after the binding (Qt.callLater), never inside it."""
import os
import re
import unittest

SHELL = os.path.join(os.path.dirname(__file__), '..', 'desktop', 'shell')


class MenuSearchLoop(unittest.TestCase):
    def test_lookup_is_deferred(self):
        src = open(os.path.join(SHELL, 'Launcher.qml'), encoding='utf-8').read()
        body = src[src.index('function answersFor('):]
        body = body[:body.index('\n    }\n')]
        self.assertIn('Qt.callLater(sources.lookup', body)
        self.assertIsNone(re.search(r'(?<!callLater\()sources\.lookup\(', body), 'sources.lookup() called inside the binding')


if __name__ == '__main__':
    unittest.main()


class NoItemParticles(unittest.TestCase):
    """Mantel's wallpapers draw particles as one image layer: ItemParticle (an item per particle, made and thrown away
    all the time) crashed Quickshell on Fedora's Qt (the owner's dad's PC, Nov 21, 2026)."""
    def test_no_item_particle(self):
        for name in os.listdir(SHELL):
            if name.endswith('.qml'):
                text = open(os.path.join(SHELL, name), encoding='utf-8').read()
                code = '\n'.join(l for l in text.splitlines() if not l.strip().startswith('//'))
                self.assertNotIn('ItemParticle {', code, name)


class MenuWindowLingers(unittest.TestCase):
    """The app menu's window stays up (empty, click-through) for a while after the menu closes: hiding it at once
    while its icons were still loading crashed Quickshell (the owner's dad's PC, Nov 21, 2026)."""
    def test_lingers_click_through(self):
        src = open(os.path.join(SHELL, 'Launcher.qml'), encoding='utf-8').read()
        self.assertIn('visible: ScreenBack.here && (shown || linger.running)', src)
        self.assertIn('mask: Region { item: root.shown ? hitAll : null }', src)
        self.assertIn('contentItem.visible: root.shown', src)
        self.assertIn('linger.restart()', src)


class MenuUnloadsWhenClosed(unittest.TestCase):
    """The menu's own parts are loaded only while it's open, so none is left in the window when it goes away (a
    Loader resizing its item in a window that was gone crashed Quickshell: the owner's dad's PC, Nov 21, 2026)."""
    def test_loaders_follow_shown(self):
        src = open(os.path.join(SHELL, 'Launcher.qml'), encoding='utf-8').read()
        self.assertIn('active: root.shown && root.styleFiles[root.style] !== undefined', src)
        self.assertIn('Loader { id: frame; anchors.fill: parent; active: root.shown;', src)

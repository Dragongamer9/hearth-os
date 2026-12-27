"""The screen goes and comes back (a TV switched off and on). Dec 26, 2026: the menu key did nothing afterwards, on Firebox and on
labwc: a window the window manager picks the screen for is thrown away with that screen, and Mantel took it for shown.
ScreenBack.qml lets go of such a window; every one of them has to ask it (red flag 23). The real thing, in a virtual PC:
os-bases/scratch/tests.d/79-screen-back.sh."""
import pathlib
import re
import unittest

SHELL = pathlib.Path(__file__).resolve().parents[1] / 'desktop/shell'
# Given their screen by whoever makes them (one for each screen), so made anew with it; or not in use (archived Firehold, demos,
# Server mode's own page, programs of their own that end with what they ask).
OWN = {'Bar', 'BlockWindow', 'Desktop', 'Dock', 'FhpCouch', 'FireholdCouch', 'GlassMotionDemo', 'HintStrip', 'Islands', 'LayerPanel', 'RiseBar', 'Screen',
       'ServerDash', 'Wallpaper', 'WidgetWindow', 'access-prompt', 'cast-picker'}


def windows():
    """Each layer window: its file, its `screen:` and its `visible:`."""
    for f in sorted(SHELL.glob('*.qml')):
        lines = f.read_text().split('\n')
        for i, line in enumerate(lines):
            m = re.match(r'( *)(?:component \w+: |delegate: )?PanelWindow \{', line)
            if not m:
                continue
            own = {}
            for x in lines[i + 1:]:
                if x.startswith(m[1] + '}'):
                    break
                k = re.match(m[1] + r'    (screen|visible): *(.*)', x)
                if k:
                    own[k[1]] = k[2]
            yield f.stem, own


class ScreenBack(unittest.TestCase):
    def test_every_window_without_a_screen_of_its_own_asks(self):
        seen = 0
        for name, own in windows():
            if 'screen' in own or name in OWN:
                continue
            seen += 1
            self.assertTrue(own.get('visible', '').startswith('ScreenBack.here && '), '%s.qml: a window the window manager picks the screen for needs visible: ScreenBack.here && …' % name)
        self.assertGreater(seen, 20)

    def test_password_prompts_come_back(self):
        for name in ('AskPass', 'PolkitPrompt'):
            t = (SHELL / (name + '.qml')).read_text()
            self.assertIn('visible: ScreenBack.here ', t)
            self.assertIn('onVisibleChanged: if (visible) focusLater.restart()', t)

    def test_the_menu_still_waits_before_its_window_goes(self):
        t = (SHELL / 'Launcher.qml').read_text()      # his dad's PC: hiding it at once crashed Mantel
        self.assertIn('interval: 20000', t)
        self.assertIn('linger.restart()', t)


if __name__ == '__main__':
    unittest.main()

"""Hearth's own window frames on Firebox, and the glass showing the real wallpaper (the owner, Dec 12, 2026).

"need to remove the ugly border and have the maximise, minimise and exit the same height as the file tab": on Firebox,
Mantel's app windows (app id org.quickshell) get no title bar or border from Firebox, only when Mantel says so
(firebox.conf own_frames=org.quickshell, FireboxLink.qml), and each brings its own Minimize, Maximize and Close in its
top row, moves by it and resizes from its edges. On stock labwc (the fallback) labwc's title bar stays.

The glass showed a picture that wasn't his wallpaper: every glass surface reads the same picture the desktop shows on
its screen (WallShow.forScreen, as Wallpaper.qml), never Theme.wall alone.
"""
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
FIREBOX = ROOT / 'hosts/firebox'


def read(p):
    return pathlib.Path(p).read_text(encoding='utf-8')


class GlassShowsTheRealWallpaper(unittest.TestCase):
    def test_glass_reads_the_desktops_own_picture(self):
        wp = read(SHELL / 'Wallpaper.qml')
        self.assertIn('WallShow.forScreen(', wp)
        for f in ('GlassPane.qml', 'Frost.qml'):
            s = read(SHELL / f)
            self.assertIn('readonly property string wall: WallShow.forScreen(screenName)', s, f)
            self.assertNotIn('property string wall: Theme.wall', s, f + ': a stored picture, not what the desktop shows')

    def test_no_bundled_picture_unless_chosen(self):
        # the glass's picture comes only from the wallpaper in use: a bundled one only when it is that wallpaper
        for f in ('GlassPane.qml', 'Frost.qml'):
            s = read(SHELL / f)
            self.assertNotIn('hearth-dusk', s, f)
            self.assertNotRegex(s, r'images/wallpapers/[a-z-]+\.jpg', f)

    def test_files_sees_through_on_firebox(self):
        s = read(SHELL / 'FileManager.qml')
        self.assertIn('item.firebox = Qt.binding(() => DeskState.firebox)', s)
        self.assertRegex(s, r'source: "FireboxBlur.qml"; onLoaded: \{ item.window = win; item.glass = winGlass')


class OwnFrames(unittest.TestCase):
    WINDOWS = ['SettingsApp.qml', 'TaskManager.qml', 'Capture.qml', 'DebInstaller.qml', 'FileProperties.qml',
               'Reliability.qml', 'ResourceMonitor.qml', 'Restore.qml', 'WinTools.qml']

    def test_every_mantel_window_has_its_own_frame(self):
        for f in self.WINDOWS:
            s = read(SHELL / f)
            n = len(re.findall(r'^\s*FloatingWindow \{', s, re.M))
            self.assertGreater(n, 0, f)
            self.assertEqual(s.count('WindowChrome {'), n, f + ': each window its buttons and edges')
            self.assertEqual(s.count('WindowMove {'), n, f + ': each window moved by its top row')
        files = read(SHELL / 'FileManager.qml')
        # Files: the buttons in the tab row, as tall as a tab (38)
        tabs = files[files.index('id: tabsBar'):files.index('id: tabRow')]
        self.assertIn('WindowMove {}', tabs)
        self.assertIn('WindowButtons {', tabs)
        self.assertIn('size: 38', tabs)
        self.assertRegex(files, r'height: 38\n\s*radius: Theme.r\(9\)')
        self.assertIn('WindowEdges { z: 10000 }', files)

    def test_frame_only_on_firebox_and_it_works(self):
        for f in ('WindowButtons.qml', 'WindowMove.qml', 'WindowEdges.qml'):
            self.assertIn('DeskState.firebox', read(SHELL / f), f + ': on labwc its title bar does it')
        mv = read(SHELL / 'WindowMove.qml')
        self.assertIn('startSystemMove()', mv)
        self.assertIn('onDoubleClicked: WinAct.toggleMax(', mv)
        self.assertIn('startSystemResize(edges)', read(SHELL / 'WindowEdges.qml'))
        wb = read(SHELL / 'WindowButtons.qml')
        for w in ('showMinimized()', 'WinAct.toggleMax(w)', 'w.close()'):
            self.assertIn(w, wb)

    def test_mantel_asks_firebox_and_firebox_listens(self):
        self.assertIn('own_frames=org.quickshell', read(SHELL / 'FireboxLink.qml'))
        be = read(FIREBOX / 'src/background-effect.c')
        self.assertIn('" own_frames = %63[a-zA-Z0-9._-]"', be)
        self.assertIn("own_frames[0] = '\\0';", be, 'read again from nothing on each reload: never a stale one')
        self.assertIn('static char own_frames[64] = "";', be, 'off unless Mantel says so')
        view = read(FIREBOX / 'src/view.c')
        body = view[view.index('view_wants_decorations(struct view *view)'):]
        body = body[:body.index('\n}\n')]
        self.assertLess(body.index('background_effect_own_frame(view->app_id)'), body.index('view->ssd_preference'))
        self.assertIn('bool background_effect_own_frame(const char *app_id);', read(FIREBOX / 'include/background-effect.h'))


class DockFollowsGlass(unittest.TestCase):
    def test_an_attached_dock_is_glass_when_glass_is_on(self):
        # the Steam look (an attached dock) with Glass on: the dock turned glass with the bar, not left solid
        d = read(SHELL / 'Dock.qml')
        self.assertIn('visible: !dock.shelf && (!dock.attached || Theme.glassy)', d)
        self.assertIn('visible: dock.attached && !Theme.glassy', d)
        self.assertIn('readonly property bool glassy: frame === "frost"', read(SHELL / 'Theme.qml'))
        self.assertIn('readonly property string frame: glassOn ? "frost"', read(SHELL / 'Theme.qml'))


if __name__ == '__main__':
    unittest.main()

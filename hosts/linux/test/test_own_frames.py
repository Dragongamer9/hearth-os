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
            self.assertIn('OwnFrames.on', read(SHELL / f), f + ': only once the desktop draws no title bar')
        of = read(SHELL / 'OwnFrames.qml')
        self.assertIn('readonly property bool on: DeskState.fireboxAny || ruled', of)   # Firebox's safe mode too
        self.assertIn('of.ruled = r.on === true;', of)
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


class OwnFramesOnLabwc(unittest.TestCase):
    """The owner, 4:11 pm: no title bar or border on stock labwc too ("either way")."""

    def setUp(self):
        import importlib.machinery
        import importlib.util
        import sys
        import tempfile
        sys.path.insert(0, str(SHELL))
        loader = importlib.machinery.SourceFileLoader('hyd_frames', str(SHELL / 'hearth-your-desktop'))
        spec = importlib.util.spec_from_loader('hyd_frames', loader)
        self.m = importlib.util.module_from_spec(spec)
        loader.exec_module(self.m)
        self.tmp = tempfile.mkdtemp()

    def fake_wm(self, name, conf):
        import os
        proc = os.path.join(self.tmp, 'proc')
        d = os.path.join(proc, '4242')
        os.makedirs(d, exist_ok=True)
        with open(os.path.join(d, 'cmdline'), 'wb') as f:
            f.write(b'\0'.join([name.encode(), b'-C', conf.encode()]) + b'\0')
        return proc

    def test_the_rule_goes_into_this_sign_ins_folder_once(self):
        import os
        import shutil
        conf = os.path.join(self.tmp, 'labwc')
        os.makedirs(conf)
        shutil.copy(ROOT / 'hosts/linux/desktop/labwc/rc.xml', conf)
        before = read(os.path.join(conf, 'rc.xml'))
        os.environ['HEARTH_PROC'] = self.fake_wm('/usr/bin/labwc', conf)
        try:
            r = self.m.cmd_own_frames('')
            self.assertEqual((r['on'], r['changed'], r['pid'], r['folder']), (True, True, 4242, conf))
            after = read(os.path.join(conf, 'rc.xml'))
            self.assertEqual(after.count(self.m.OWN_FRAMES_RULE), 1)
            self.assertEqual(after.replace('\n    ' + self.m.OWN_FRAMES_RULE, ''), before, 'nothing else changes')
            self.assertEqual(self.m.cmd_own_frames('')['changed'], False)
        finally:
            del os.environ['HEARTH_PROC']

    def test_no_desktop_or_read_only_folder_keeps_the_title_bars(self):
        import os
        os.environ['HEARTH_PROC'] = os.path.join(self.tmp, 'empty')
        try:
            self.assertFalse(self.m.cmd_own_frames('')['on'])
        finally:
            del os.environ['HEARTH_PROC']
        self.assertFalse(self.m.cmd_own_frames(os.path.join(self.tmp, 'missing'))['on'])
        self.assertIsNone(self.m.own_frames_rc('<openbox_config/>'))
        self.assertIn('<windowRules>', self.m.own_frames_rc('<labwc_config>\n</labwc_config>\n'))
        self.assertIn(self.m.OWN_FRAMES_RULE, self.m.own_frames_rc('<labwc_config><windowRules/></labwc_config>'))

    def test_files_body_never_draws_a_copy_of_the_wallpaper(self):
        self.assertIn('readonly property string picture: body && !through ? "" :', read(SHELL / 'GlassPane.qml'))

    def test_the_fallback_is_told_as_a_notification(self):
        fw = read(SHELL / 'FireboxWatch.qml')
        self.assertIn('Loader { source: "FireboxWatch.qml"', read(SHELL / 'shell.qml'))
        self.assertIn('"notify-send"', fw)
        self.assertIn('if (d.wmNow === "firebox" && d.fireboxMode !== "safe") return null;', fw)   # full Firebox: nothing
        self.assertIn('if (d.wmNow !== "labwc") return null;', fw)
        self.assertIn('"firebox", "retry"', fw)
        self.assertIn("Your settings weren't changed.", fw)


class OnFireboxWhateverTheAutostartSays(unittest.TestCase):
    """The owner's laptop, 4:29 pm: on Firebox with no title bar and no buttons, and no see-through: 1.18.0's labwc
    autostart says HEARTH_WM=labwc for Firebox too, so Mantel thought it was on labwc."""

    def test_mantel_asks_the_compositors_process(self):
        ds = read(SHELL / 'DeskState.qml')
        self.assertIn('"/proc/" + root.desktopPid + "/comm"', ds)
        self.assertIn('readonly property bool fireboxAny: Quickshell.env("HEARTH_WM") === "firebox" || fireboxProc', ds)
        self.assertIn('"LABWC_PID"', read(ROOT / 'hosts/hearth-ui/src/theme.rs'))

    def test_status_says_firebox(self):
        import os
        import tempfile
        import importlib.machinery
        import importlib.util
        import sys
        sys.path.insert(0, str(SHELL))
        loader = importlib.machinery.SourceFileLoader('hyd_wm', str(SHELL / 'hearth-your-desktop'))
        spec = importlib.util.spec_from_loader('hyd_wm', loader)
        m = importlib.util.module_from_spec(spec)
        loader.exec_module(m)
        t = tempfile.mkdtemp()
        os.makedirs(os.path.join(t, '77'))
        with open(os.path.join(t, '77', 'comm'), 'w') as f:
            f.write('firebox\n')
        old = {k: os.environ.get(k) for k in ('HEARTH_PROC', 'HEARTH_WM', 'HEARTH_DESKTOP_PID')}
        os.environ.update(HEARTH_PROC=t, HEARTH_WM='labwc', HEARTH_DESKTOP_PID='77')
        try:
            self.assertEqual(m.wm_now(), 'firebox')
            with open(os.path.join(t, '77', 'comm'), 'w') as f:
                f.write('labwc\n')
            self.assertEqual(m.wm_now(), 'labwc')
        finally:
            for k, v in old.items():
                if v is None:
                    os.environ.pop(k, None)
                else:
                    os.environ[k] = v


class HeaderMovesTheWindow(unittest.TestCase):
    """The owner, 4:32 pm: the Store moved only by its name; every empty part of a header moves the window."""

    def test_headers_are_drag_bands(self):
        ui = read(ROOT / 'hosts/hearth-ui/src/ui.rs')
        self.assertIn('pub fn drag_band<', ui)
        self.assertIn('mouse_area(band).on_press(drag).on_double_click(maximize)', ui)
        self.assertIn('drag_band(container(r)', ui, 'every Hearth app title bar')
        self.assertIn('ui::drag_band(band, Msg::Drag, Msg::Maximize)', read(ROOT / 'hosts/hearth-ui/apps/store/src/one.rs'))
        self.assertIn('ui::drag_band(bar, Msg::Drag, Msg::Maximize)', read(ROOT / 'hosts/hearth-ui/apps/store/src/w11.rs'))
        self.assertIn('ui::drag_band(bar, Msg::Drag, Msg::Maximize)', read(ROOT / 'hosts/hearth-ui/apps/files/src/view.rs'))
        self.assertIn('helpers_come_from_the_mantel_running_now', read(ROOT / 'hosts/hearth-ui/src/run.rs'))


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

"""Small things a person met on the first day (Dec 26, 2026), each kept from coming back: promises of an update that isn't coming, a Bluetooth
adapter that Quick settings didn't notice, buttons under other buttons, a circle that was an oval, words from the systems underneath."""
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
SETTINGS = ROOT / 'hosts/hearth-ui/apps/settings/src'


def text(p):
    return p.read_text(encoding='utf-8')


def said(p):
    """A file without its comment lines."""
    return '\n'.join(l for l in text(p).split('\n') if not re.match(r'\s*(//|#)', l))


class FirstDay(unittest.TestCase):
    def test_home_server_promises_no_update(self):
        files = list(SHELL.glob('SetHome*.qml')) + list((SETTINGS / 'cats/hs').glob('*.rs')) + [SETTINGS / 'cats/net_ts.rs', SHELL / 'hearth-home-server']
        self.assertGreater(len(files), 15)
        bad = [f'{p.name}: {m[0]}' for p in files for m in re.finditer(r'[^"\n]{0,60}with the (next )?Hearth OS update that[^"\n]{0,40}', said(p))]
        self.assertEqual(bad, [], 'say what is missing and what still works, not an update nobody planned')

    def test_notices_wait_for_the_first_question(self):
        """Firebox's notice lay over "How do you want your desktop?" (Dec 27, 2026)."""
        for f, wait in (('FireboxWatch.qml', '12000'), ('DesktopNotice.qml', '4000')):
            self.assertRegex(text(SHELL / f), r'Timer \{ interval: %s; running: !\w+\.asked && !SettingsNav\.firstStartDue;' % wait, f)

    def test_mantel_says_nothing_of_the_edition_names(self):
        bad = [f'{p.name}: {m[0]}' for p in SHELL.glob('Set*.qml') for m in re.finditer(r'"[^"\n]*(Peppermint|Anatase|KRunner|Breeze and)[^"\n]*"', said(p))]
        self.assertEqual(bad, [])

    def test_quick_settings_hears_about_bluetooth_while_its_open(self):
        q = text(SHELL / 'QuickAccess.qml')
        block = q[q.index('target: NetBtWatch'):][:400]
        for k in ('Present', 'Powered', 'Connected'):
            self.assertRegex(block, r'function onBt%sChanged\(\) \{ root\.bt%s = NetBtWatch\.bt%s;' % (k, k, k))
        w = text(SHELL / 'NetBtWatch.qml')
        self.assertIn('InterfacesAdded', w)

    def test_resource_monitors_buttons_are_left_of_the_windows_own(self):
        v = text(SHELL / 'ResourceMonitorView.qml')
        right = int(re.search(r'rightMargin: OwnFrames\.on \? (\d+) : 14', v)[1])
        chrome = re.search(r'WindowChrome \{ barHeight: (\d+); size: (\d+) \}', text(SHELL / 'ResourceMonitor.qml'))
        size = int(chrome[2])
        self.assertGreater(right, 3 * round(size * 1.2) + 2 * 2 + 6, 'three buttons, the gaps between them and their margin')
        self.assertIn('Layout.preferredHeight: OwnFrames.on ? %s : 34' % chrome[1], v)

    def test_task_managers_buttons_and_names_have_room(self):
        v = text(SHELL / 'TaskManagerView.qml')
        cols = v[v.index('tableId: "procs"'):v.index('showIcons: true')]
        widths = {k: (int(w), g) for k, w, g in re.findall(r'key: "(\w+)", title: "[^"]*", width: (\d+)[^}]*?(?:gives: (\d))? \}', cols)}
        self.assertEqual(len(widths), 9)
        # the window as it opens: 1180 wide, 228 of it the pages down the side
        left = 1180 - 228 - 8 - sum(w for w, g in widths.values() if not g)
        self.assertGreaterEqual(left, 200, 'with every column that gives way gone, the names have room')
        self.assertIn('delegate: Rectangle {\n                                id: cb', v)
        self.assertIn('width: lone ? iconW : fullW', v)

    def test_calendars_today_is_a_circle(self):
        css = re.search(r'\.cell \.dn \{([^}]*)\}', text(ROOT / 'hosts/hearth-time/ui/calendar.html'))[1]
        self.assertIn('align-self:center', css, 'stretched across its day, the circle was an oval')

    def test_the_browser_is_called_by_its_own_name(self):
        js = text(ROOT / 'os/system_files/usr/share/hearth-browser/firefox/hearth/hearth.sys.mjs')
        self.assertIn('ourName(win)', js)


if __name__ == '__main__':
    unittest.main()

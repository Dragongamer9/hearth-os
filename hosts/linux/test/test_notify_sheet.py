#!/usr/bin/env python3
"""The notification center and Today (the Mantel overhaul, desk-07 and hand-5; checklist
docs/mockups/checklists/mantel-overhaul.md): one sheet from the clock, notifications grouped by app with their own
buttons, what waited in another room, Earlier today folded, Today's month and its blocks (the "today" surface of the
one block system), the handheld's tabs; nothing runs while it's closed."""
import json
import pathlib
import shutil
import subprocess
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
NS = (SHELL / 'NotifySheet.qml').read_text()


class Sheet(unittest.TestCase):
    def test_the_clock_opens_it(self):
        shell = (SHELL / 'shell.qml').read_text()
        self.assertIn('NotifySheet { id: calendar }', shell)
        for f in ('function toggle(scr, portrait)', 'function open(scr, portrait)', 'function close()', 'WlrLayershell.namespace: "hearth-calendar"'):
            self.assertIn(f, NS)

    def test_board_parts(self):
        for part in ['"Notifications"', '"Clear all"', '"Show them"', '"While you were in "', '"NOW"', '"EARLIER TODAY"', '"Notification settings ›"',
                     '" more"', '"Today"', 'icon: "edit"; t: "Edit"', '"The dashboard is blocks too: Edit adds, sizes and stacks them like the desktop."',
                     '"Notifications · "', '"TODAY · RB"', '"LB / RB"', 'Family only"', 'GlassMorph', 'glass.firebox: true', 'GelPress']:
            self.assertIn(part, NS, part)

    def test_waited_is_marked_where_it_came_in(self):
        n = (SHELL / 'Notifications.qml').read_text()
        self.assertIn('if (!pop) { DeskState.markHeld(item.key, SettingsNav.activityName || "Desk"); return; }', n)
        d = (SHELL / 'DeskState.qml').read_text()
        self.assertIn('function markHeld(key, room)', d)
        self.assertIn('save([o], []);', d)   # kept like the rest of the history
        self.assertIn('h.held === true && h.room && h.room !== here', NS)

    def test_buttons_are_the_apps_own(self):
        self.assertIn('DeskState.invoke(b.key, b.id)', NS)
        self.assertIn('NotifyHub.jobAction(b.job, b.op)', NS)
        self.assertIn('"That notification\'s app closed, so its buttons don\'t work any more"', NS)   # never a dead button

    def test_today_is_blocks(self):
        self.assertIn('BlockStore.surface("*", "today")', NS)
        self.assertIn('SettingsNav.blocks.startEdit("", "", "*", "today")', NS)
        self.assertIn('{ id: "today", t: "Today" }', (SHELL / 'BlockEditor.qml').read_text())
        self.assertIn('if (root.editSurf) item.surf = root.editSurf;', (SHELL / 'Blocks.qml').read_text())
        self.assertIn('item.live = Qt.binding(() => root.shown)', NS)   # nothing ticks while it's closed
        face = (SHELL / 'BlockFace.qml').read_text()
        self.assertIn('id: timerFace', face)
        self.assertIn('"+1 min"', face)

    @unittest.skipUnless(shutil.which('node'), 'needs node')
    def test_hearths_today(self):
        src = (SHELL / 'blocks.js').read_text().replace('.pragma library', '')
        js = src + '\nconst r = ready("today"); console.log(JSON.stringify({ r: r, fit: fitLayout(r, 4, 40), media: info("media").sizes.map(s => s.name) }));'
        o = json.loads(subprocess.run(['node', '-e', js], capture_output=True, text=True, check=True).stdout)
        self.assertEqual([b['kind'] for b in o['r']], ['calendar', 'weather', 'timer', 'media', 'pcs'])
        self.assertEqual([(b['x'], b['y']) for b in o['fit']], [(b['x'], b['y']) for b in o['r']], 'fits 4 across as it is')
        self.assertIn('bar', o['media'])


if __name__ == '__main__':
    unittest.main()

#!/usr/bin/env python3
"""The bar and the dock, and editing them (the Mantel overhaul, desk-09; checklist
docs/mockups/checklists/mantel-overhaul.md): one sheet with Undo and Done, the four layouts as pictures, Things for the
bar (the ones already in it dimmed), the real bar with a − on each item and where a dragged one drops, Screens, Apps in
this room, Size and feel, Hide it; each choice does something (red flag 17) and is saved only when you make it."""
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
ED = (SHELL / 'BarDockEdit.qml').read_text()
ISL = (SHELL / 'Islands.qml').read_text()
LB = (SHELL / 'LayoutBlock.qml').read_text()
WT = (SHELL / 'widget-tools.js').read_text()
DOCK = (SHELL / 'Dock.qml').read_text()
SHELLQ = (SHELL / 'shell.qml').read_text()
SET = (SHELL / 'Settings.qml').read_text()
BL = (SHELL / 'BarLayout.qml').read_text()


class Sheet(unittest.TestCase):
    def test_the_boards_parts_in_order(self):
        order = ['text: "Bar and dock"', '"drag items into the bar below, or out of it"', 'label: "↶ Undo"', 'label: "Done"',
                 'text: "LAYOUT"', 'text: "THINGS FOR THE BAR"', 'title: "SCREENS"', 'title: "APPS IN THIS ROOM"', 'title: "SIZE AND FEEL"', 'title: "HIDE IT"']
        at = [ED.index(t) for t in order]
        self.assertEqual(at, sorted(at))

    def test_four_layouts_drawn_as_pictures(self):
        for t in ['"One bar"', '"Bar on top, dock below"', '"Dock only"', '"Down the side"']:
            self.assertIn(t, ED)
        self.assertIn('onClicked: root.setMany(lc.modelData.set)', ED)

    def test_things_for_the_bar(self):
        names = re.findall(r'\{ t: "([^"]+)", icon:', ED[ED.index('readonly property var things'):])
        self.assertEqual(names[:18], ['Hearth', 'Room', 'Search', 'Your apps', 'Windows', 'Tray', 'Wi-Fi', 'Sound', 'Battery', 'Notifications',
                                      'Clock', 'Weather', 'Playing', 'CPU, GPU', 'Game Mode', 'Show desktop', 'Space', 'Your own…'])
        self.assertIn('opacity: there ? 0.45 : 1', ED, 'ones already in it dimmed')
        self.assertIn('" is in the bar already: press its − to take it out"', ED, 'a dimmed chip still says something (red flag 17)')

    def test_the_new_items_draw_and_do_something(self):
        for i in ['weather', 'playing', 'cpugpu', 'space']:
            self.assertIn('{ id: "%s",' % i, WT)
            self.assertIn('blk.kind === "%s"' % i, LB)
            self.assertIn('case "%s": return cBlock;' % i, ISL)
        self.assertIn('running: blk.kind === "cpugpu"', LB, 'read only while it is in the bar (red flag 19)')
        self.assertIn('blk.player.togglePlaying()', LB)

    def test_the_real_bar_in_edit_state_and_the_drop(self):
        self.assertIn('BarLayout.editing && isl.primary && !(T.barItem(slot.modelData) || {}).keep', ISL, 'the Hearth button cannot be removed')
        self.assertIn('BarLayout.editRemove(slot.modelData)', ISL)
        self.assertIn('T.baseId(slot.modelData) !== "activity"', ISL, 'the room chip always stays, so it has no −')
        self.assertIn('onClicked: DeskState.unpin(task.modelData.id)', (SHELL / 'TaskStrip.qml').read_text(), 'a − on each app too')
        self.assertIn('"Drop it between the apps and the tray"', ED)
        self.assertIn('function editAdd(id, zone, at)', BL)
        self.assertIn('function undo()', ED)
        self.assertIn('function redo()', ED)
        self.assertIn('signal changedFrom(', BL, 'every change of the bar can be undone: the editor hears of each')

    def test_choices_are_real(self):
        self.assertIn('if (!perScreen.primary && Settings.barScreens === "main")', SHELLQ, 'Main only: no bar on the other screens')
        self.assertIn('function onBarScreensChanged()', SHELLQ)
        self.assertIn('Activities.setOwnPins(Activities.current, v === "own")', ED)
        self.assertIn('Settings.dockIconSize >= 28', DOCK)
        self.assertIn('scale: Settings.dockGrow && !Theme.still && grows ? 1.22 : 1', DOCK, 'grow, but never with Reduce motion')
        self.assertIn('readonly property bool dodging: Theme.dockDodge', DOCK)
        self.assertIn('autoHide || Theme.dockDodge || keyboardOpen ? 0', DOCK, 'dodging keeps no space, so windows never resize')
        for k in ['barScreens', 'dockIconSize', 'dockGrow']:
            self.assertIn('on%sChanged: save("%s")' % (k[0].upper() + k[1:], k), SET)
            self.assertIn('"%s"' % k, SET[SET.index('readonly property var keys'):SET.index('readonly property var keys') + 1200])

    def test_opens_from_the_editor_and_the_bar(self):
        self.assertIn('"call", "bardock", "open"', (SHELL / 'BlockEditor.qml').read_text())
        self.assertIn('label: "Edit the bar and dock…"', ISL)
        self.assertIn('source: "BarDockEdit.qml"', SHELLQ)

    def test_esc_works_again_after_the_say_box(self):
        """Esc in "Say what you'd like changed" left nobody with the keys, so Esc never closed the editor (Dec 26, 2026)."""
        self.assertIn('else { focus = false; sb.escaped(); }', (SHELL / 'SayBox.qml').read_text())
        users = [f for f in SHELL.glob('*.qml') if 'SayBox {' in f.read_text()]
        self.assertGreaterEqual(len(users), 4)
        for f in users:
            self.assertRegex(f.read_text().split('SayBox {', 1)[1][:200], r'onEscaped: .*(forceActiveFocus|focusEditKeys)', f.name)

    def test_the_editor_has_the_keys_while_it_is_open(self):
        """Opened from Settings, the keys stayed in Settings behind it: Esc didn't close it and Enter changed settings nobody saw."""
        self.assertIn('WlrLayershell.keyboardFocus: shown ? WlrKeyboardFocus.Exclusive', ED)

    def test_nothing_takes_a_name_qml_keeps_for_itself(self):
        """A signal called "left" in SayBox (Dec 26, 2026) stopped all of Mantel from loading: Item's own is final."""
        kept = r'(left|right|top|bottom|horizontalCenter|verticalCenter|baseline|anchors)'
        for f in SHELL.rglob('*.qml'):
            self.assertNotRegex(f.read_text(), r'(?m)^\s*signal %s\b' % kept, f.name)


if __name__ == '__main__':
    unittest.main()

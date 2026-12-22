#!/usr/bin/env python3
"""Build anything's ways in and its inputs (the Mantel overhaul, desk-03 and desk-04; checklist
docs/mockups/checklists/mantel-overhaul.md): a long press on the desktop, Super+Shift+E or holding ☰ opens the editor;
☰ on a handheld is quick settings (hand-2's and hand-4's hints); the picked block's sizes as chips with "Any size: hold
Alt"; keyboard arrows / Shift+arrows / Enter / Delete / Ctrl+Z; touch pinch to size."""
import ast
import json
import pathlib
import subprocess
import unittest

SHELL = pathlib.Path(__file__).resolve().parents[3] / 'hosts/linux/desktop'


def read(n):
    return (SHELL / 'shell' / n).read_text()


class WaysIn(unittest.TestCase):
    def test_long_press_super_shift_e_and_holding_menu(self):
        self.assertIn('if (BlockStore.ownsDesktop && SettingsNav.blocks) SettingsNav.blocks.startEdit("", ""); else root.backgroundMenu(mouse.x, mouse.y);', read('Desktop.qml'))
        self.assertIn('<keybind key="W-S-e"><action name="Execute" command="sh -c \'hearth-mantel-ipc call blocks edit\'" /></keybind>', (SHELL / 'labwc/rc.xml').read_text())
        p = read('Pad.qml')
        self.assertIn('case "menuhold": if (launcher.shown || quick.shown) { launcher.shown = false; quick.shown = false; if (SettingsNav.blocks) SettingsNav.blocks.startEdit("", ""); } break;', p)
        hp = read('hearth-pad')
        ast.parse(hp)
        self.assertIn("MENU_HOLD = 0.8", hp)
        self.assertIn("if t0 and len(self.held) == 1 and not self.game and not self.locked and now - t0 >= MENU_HOLD and getattr(self, 'menu_hold_sent', None) != t0:", hp)
        self.assertIn("self.out.send({'t': 'menuhold'})", hp)

    def test_menu_on_a_handheld_is_quick_settings(self):
        p = read('Pad.qml')
        self.assertIn('case "launcher": if (pad.handheldish()) quick.shown = !quick.shown; else launcher.toggle(); break;', p)
        self.assertIn('function handheldish() { const s = MainScreen.screen; return Theme.handheld || (!!s && s.width <= 1300 && s.height <= 820); }', p)


class Inputs(unittest.TestCase):
    def test_size_chips_and_alt(self):
        e = read('BlockEditor.qml')
        self.assertIn('model: B.sizesInOrder(bv.blk.kind)', e)
        # (until Dec 22 a drag only jumped between its own sizes unless Alt was held: "They just dont work, when resizing")
        self.assertIn('text: "Any size: drag an edge"', e)
        self.assertNotIn('Qt.AltModifier', e)
        # pictures run 26: the chips were centred under the block and the first one was cut off at the screen's edge
        self.assertIn('x: bv.parent ? Math.max(-bv.x, Math.min(0, bv.parent.width - bv.x - width)) : 0', e)
        self.assertNotIn('anchors { top: parent.bottom; topMargin: 10; horizontalCenter: parent.horizontalCenter }\n                    spacing: 6\n                    z: 20', e)
        self.assertIn('text: "ITS SIZES"', e)
        self.assertIn("Text { id: sizesT; anchors.centerIn: parent", e)

    def test_size_chips_smallest_first(self):
        load = r'''const src = require('fs').readFileSync(process.argv[1], 'utf8').replace('.pragma library', ''); const B = {};
new Function('exports', src + '; exports.sizesInOrder = sizesInOrder;')(B);
console.log(JSON.stringify([B.sizesInOrder("clock").map(s => s.w + "x" + s.h), B.sizesInOrder("nope")]));'''
        r = subprocess.run(['node', '-e', load, str(SHELL / 'shell/blocks.js')], capture_output=True, text=True, check=True)
        o = json.loads(r.stdout)
        self.assertEqual(o[0][:4], ['2x2', '3x2', '4x2', '4x3'], 'Small 2x2, Medium 3x2, Wide 4x2, Large 4x3 as desk-04')
        self.assertEqual(o[1], [])

    def test_keyboard(self):
        load = r'''const src = require('fs').readFileSync(process.argv[1], 'utf8').replace('.pragma library', ''); const B = {};
new Function('exports', src + '; exports.keyAction = keyAction;')(B);
console.log(JSON.stringify([B.keyAction("right", true, {}), B.keyAction("right", false, {shift: true}), B.keyAction("enter", false, {}),
  B.keyAction("delete", false, {}), B.keyAction("z", false, {ctrl: true}), B.keyAction("z", false, {ctrl: true, shift: true})]));'''
        r = subprocess.run(['node', '-e', load, str(SHELL / 'shell/blocks.js')], capture_output=True, text=True, check=True)
        o = json.loads(r.stdout)
        self.assertEqual([x['act'] for x in o], ['move', 'size', 'pick', 'remove', 'undo', 'redo'])

    def test_pinch(self):
        e = read('BlockEditor.qml')
        self.assertIn('PinchHandler {', e)
        self.assertIn('const s = B.snapSize(bv.blk.kind, bv.blk.w * f, bv.blk.h * f, false, ed.grid);', e)


if __name__ == '__main__':
    unittest.main()

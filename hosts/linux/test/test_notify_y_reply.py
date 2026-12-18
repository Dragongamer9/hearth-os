#!/usr/bin/env python3
"""hand-5's "Y reply" (the Mantel overhaul; docs/mockups/checklists/mantel-overhaul.md): on the notification sheet, Y (the
controller's Y or the Y key) answers the picked notification in place when its app takes a reply; one that can't be
answered says why (red flag 17); the handheld's hints read A open · X buttons · Y reply · LB RB tabs · B close."""
import pathlib
import unittest

SHELL = pathlib.Path(__file__).resolve().parents[3] / 'hosts/linux/desktop/shell'


def read(n):
    return (SHELL / n).read_text()


class YReply(unittest.TestCase):
    def test_hints(self):
        self.assertIn('[["A", "open", "#3fae5a"], ["X", "buttons", "#3b82f6"], ["Y", "reply", "#d9a521"], ["LB RB", "tabs", "#ffffff"], ["B", "close", "#d9483b"]]', read('NotifySheet.qml'))

    def test_y_reaches_the_sheet_first(self):
        p = read('Pad.qml')
        self.assertIn('if (typeof SettingsNav.notifyPadY === "function" && SettingsNav.notifyPadY()) break;', p)
        n = read('NotifySheet.qml')
        self.assertIn('Component.onCompleted: SettingsNav.notifyPadY = () => root.padY()', n)
        self.assertIn('function padY() { if (!shown || tab !== "notes") return false; reply(); return true; }', n)
        self.assertIn('case Qt.Key_Y: if (root.tab === "notes") root.reply(); break;', n)

    def test_reply_only_where_the_app_takes_one(self):
        n = read('NotifySheet.qml')
        self.assertIn('return !!n && n.hasInlineReply === true;', n)
        self.assertIn("That one can't be answered from here: open it (A)", n)
        self.assertIn('NotifReply { id: replyBox; notification: root.replyTo;', n)
        r = read('NotifReply.qml')
        self.assertIn('notification.sendInlineReply(t);', r)
        self.assertIn('function focusInput()', r)


if __name__ == '__main__':
    unittest.main()

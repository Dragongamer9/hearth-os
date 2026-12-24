"""12-hour clocks: Qt's "h:mm" without AM/PM counts 0 to 23, so the lock screen said 0:38 at 12:38 AM (Dec 24, 2026).
A clock without AM/PM goes through Settings.clockTime()."""
import glob
import os
import re
import unittest

SHELL = os.path.join(os.path.dirname(__file__), '..', 'desktop', 'shell')


class TwelveHour(unittest.TestCase):
    def test_no_bare_h_mm(self):
        bad = []
        for f in glob.glob(os.path.join(SHELL, '**', '*.qml'), recursive=True):
            with open(f, encoding='utf-8') as h:
                for n, line in enumerate(h, 1):
                    if re.search(r'"h:mm"', line) and not line.lstrip().startswith('//'):
                        bad.append('%s:%d' % (os.path.basename(f), n))
        self.assertEqual(bad, [])

    def test_lists_follow_the_setting(self):
        """Files, phone messages and Home server's apps always said 21:40, whatever the clock setting."""
        bad = []
        for f in glob.glob(os.path.join(SHELL, '**', '*.qml'), recursive=True):
            with open(f, encoding='utf-8') as h:
                for n, line in enumerate(h, 1):
                    if re.search(r'format(Date)?Time\([^;]*"[^"]*hh:mm', line):
                        bad.append('%s:%d' % (os.path.basename(f), n))
        self.assertEqual(bad, [])

    def test_the_login_screen(self):
        with open(os.path.join(SHELL, '../../../../os/system_files/usr/share/hearth/greeter/Login.qml'), encoding='utf-8') as h:
            t = h.read()
        self.assertNotRegex(t, r'"h:mm"(?! alone)')
        self.assertIn('Qt.locale().timeFormat(Locale.ShortFormat)', t)

    def test_the_lock_screen_follows_the_setting(self):
        with open(os.path.join(SHELL, 'Lock.qml'), encoding='utf-8') as h:
            self.assertEqual(h.read().count('Settings.clockTime(new Date())'), 2)


if __name__ == '__main__':
    unittest.main()

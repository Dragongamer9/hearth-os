#!/usr/bin/env python3
"""What Mantel tells the one log (hearth-log.js, HearthLog.qml; os-bases/scratch/LOGS.md): notices word for word, but never a name of somebody's file,
window, network or device, nor what's in another app's notification or behind a helper's word. And every place that tells it is still there."""
import json
import pathlib
import re
import shutil
import subprocess
import unittest

SHELL = pathlib.Path(__file__).resolve().parents[1] / 'desktop' / 'shell'
JS = (SHELL / 'hearth-log.js').read_text().replace('.pragma library', '')


def ask(*calls):
    r = subprocess.run(['node', '-e', JS + '\nconsole.log(JSON.stringify([' + ','.join('%s(%s)' % (f, ','.join(json.dumps(a) for a in args)) for f, *args in calls) + ']))'], capture_output=True, text=True, check=True)
    return json.loads(r.stdout)


@unittest.skipUnless(shutil.which('node'), 'node is needed')
class Words(unittest.TestCase):
    def test_messages_word_for_word_without_names(self):
        self.assertEqual(ask(
            ('words', 'Display settings kept'),
            ('words', 'Delete “tax 2026.odt” for good?'),
            ('words', 'her-diary.txt couldn\'t be opened'),
            ('words', 'My secret letter → Work'),
            ('words', 'Couldn\'t change Wi-Fi: it isn\'t there'),
            ('words', 'x' * 1000),
        ), ['Display settings kept', 'Delete “[name]” for good?', '[file].txt couldn\'t be opened', '[name] → Work', 'Couldn\'t change Wi-Fi: it isn\'t there', 'x' * 399 + '…'])

    def test_rows_and_choices(self):
        self.assertEqual(ask(
            ('row', 'About', 'system'), ('row', 'Mom\'s Wi-Fi', 'wifi'), ('row', 'Chris\'s phone', 'bluetooth-devices'), ('button', 'Connect', 'wifi'),
            ('picked', 'Night light', 'On', 'display'), ('picked', 'Wi-Fi', 'Off', 'wifi'), ('picked', 'Default printer', 'Mom\'s HP', 'printers'), ('picked', 'Volume', '40%', 'bluetooth'),
        ), ['pressed: About on system', 'pressed a row on wifi', 'pressed a row on bluetooth-devices', 'pressed: Connect on wifi',
            'changed: Night light on display, to On', 'changed: Wi-Fi on wifi, to Off', 'changed: Default printer on printers, to another choice', 'changed: Volume on bluetooth, to 40%'])

    def test_settings_old_and_new(self):
        self.assertEqual(ask(
            ('setting', 'nightLight', False, True), ('setting', 'accent', '#ff7a1a', '#3388ff'), ('setting', 'wallpaper', '', '/home/chris/me.png'),
            ('setting', 'weatherPlace', 'Denver', 'Austin'), ('setting', 'greeting', 'usual', 'hello my love'), ('setting', 'pins', [], ['a']),
        ), ['a setting is saved: nightLight was false, now true', 'a setting is saved: accent was #ff7a1a, now #3388ff', 'a setting is saved: wallpaper was the usual, now (their own)',
            'a setting is saved: weatherPlace was (their own), now (their own)', 'a setting is saved: greeting was usual, now (their own)', 'a setting is saved: pins was (a list), now (a list)'])

    def test_helpers_only_by_their_word(self):
        self.assertEqual(ask(('asked', '/usr/share/nimbus/desktop/shell/hearth-system', ['wifi-join', 'Home', 'hunter22']), ('asked', 'hearth-x', ['Hunter 22'])), ['hearth-system wifi-join', 'hearth-x'])

    def test_whose_words_are_hearths(self):
        self.assertEqual(ask(('own', 'Hearth'), ('own', 'Hearth Store'), ('own', 'Hearth Mail'), ('own', 'Hearth Phone'), ('own', 'Discord'), ('own', '')), [True, True, False, False, False, False])


class Places(unittest.TestCase):
    def test_every_place_tells(self):
        for f, what in {
            'Help.qml': 'HearthLog.toast(', 'Notifications.qml': 'HearthLog.notice(', 'DeskDialog.qml': 'HearthLog.asks(', 'PolkitPrompt.qml': 'HearthLog.say(', 'Settings.qml': 'HearthLog.saved(',
            'SetJob.qml': 'HearthLog.did(', 'SetRow.qml': 'HearthLog.pressed(', 'SetButton.qml': 'HearthLog.button(', 'SetSwitch.qml': 'HearthLog.picked(', 'SetChoice.qml': 'HearthLog.picked(',
            'SetDropdown.qml': 'HearthLog.picked(', 'SetSlider.qml': 'HearthLog.picked(', 'SettingsApp.qml': 'HearthLog.opened(', 'Launcher.qml': 'HearthLog.say(', 'PowerMenu.qml': 'HearthLog.say(',
            'Lock.qml': 'HearthLog.say(', 'shell.qml': 'LogWatch.qml',
        }.items():
            self.assertIn(what, (SHELL / f).read_text(), f)

    def test_what_is_typed_is_never_told(self):
        for f in SHELL.glob('*.qml'):
            for line in f.read_text().splitlines():
                for call in re.findall(r'HearthLog\.\w+\((.*)', line):
                    self.assertNotRegex(re.sub(r'"[^"]*"', '', call), r'\b(typed|password|asked|field\.text|payload|input)\b', '%s: %s' % (f.name, line.strip()[:160]))


if __name__ == '__main__':
    unittest.main()

"""Dec 24, 2026: Mantel's own Files opened as a second Files button beside the pinned one. The pinned one lights up."""
import json
import re
import shutil
import subprocess
import unittest
from pathlib import Path

SHELL = Path(__file__).resolve().parents[1] / 'desktop/shell'


class OwnWindowsPinned(unittest.TestCase):
    @unittest.skipUnless(shutil.which('node'), 'needs node')
    def test_the_pinned_button_is_found(self):
        q = (SHELL / 'AppIcons.qml').read_text()
        names = re.search(r'ownIcons: \((\{.*?\})\)', q, re.S)[1]
        fn = '\n'.join(re.search(r'^    function %s\(.*?^    }' % n, q, re.S | re.M)[0] for n in ('ownName', 'ownPin'))
        js = 'const ownIcons = %s;\n%s\n' % (names, fn) + '''
const files = {"hearth-files": {pinned: true, entry: {icon: "hearth-files"}}}, tasks = {"hearth-task-manager": {pinned: true, entry: {icon: "hearth-tasks"}}};
console.log(JSON.stringify([ownPin("chris – Files", files), ownPin("Files", files), ownPin("Task Manager", tasks), ownPin("Hearth Settings", files), ownPin("Welcome", files),
                            ownPin("Files", {"hearth-files": {pinned: false, entry: null}})]));'''
        got = json.loads(subprocess.run(['node', '-e', js], capture_output=True, text=True, check=True).stdout)
        self.assertEqual(got, ['hearth-files', 'hearth-files', 'hearth-task-manager', '', '', ''])

    def test_the_bar_and_the_dock_ask(self):
        for f in ('Bar.qml', 'Dock.qml'):
            self.assertIn('AppIcons.ownPin(t.title, byKey)', (SHELL / f).read_text(), f)

    def test_every_button_in_files_toolbar_has_a_picture(self):
        q = (SHELL / 'FileManager.qml').read_text()
        bar = q[q.index('id: cmdRow'):q.index('id: cmdChip')]
        self.assertEqual(re.findall(r'\{ t: "(\w+)", icon: ""', bar), ['sortdl'])


if __name__ == '__main__':
    unittest.main()

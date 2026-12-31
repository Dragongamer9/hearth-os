"""On Brackhorn Desktop its own apps are the ones people get (os-bases/scratch/apps/their-apps.py): ours that do the same leave its menu, files open
in its own, and an app the desktop has none of stays."""
import contextlib
import importlib.machinery
import importlib.util
import io
import pathlib
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True
ROOT = pathlib.Path(__file__).resolve().parents[3]


def load(path, name):
    loader = importlib.machinery.SourceFileLoader(name, str(path))
    m = importlib.util.module_from_spec(importlib.util.spec_from_loader(name, loader))
    loader.exec_module(m)
    return m


class TheirApps(unittest.TestCase):
    def setUp(self):
        self.t = load(ROOT / 'os-bases/scratch/apps/their-apps.py', 'their_apps_t')
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.root = pathlib.Path(d.name)
        self.apps = self.root / 'usr/share/applications'
        self.apps.mkdir(parents=True)

    def put(self, name, mime=''):
        (self.apps / (name + '.desktop')).write_text('[Desktop Entry]\nType=Application\nName=X\n' + ('MimeType=%s\n' % mime if mime else ''))

    def run_(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = self.t.main(str(self.root))
        return code, out.getvalue()

    def test_ours_give_way_and_the_rest_stay(self):
        for n in ('hearth-files', 'hearth-photos', 'hearth-store', 'hearth-forge'):
            self.put(n)
        self.put('brackhorn-files', 'inode/directory;')
        self.put('brackhorn-viewer', 'image/png;application/pdf;')
        self.assertEqual(self.run_()[0], 0)
        self.assertEqual(self.run_()[0], 0, 'twice is the same as once')
        hidden = [p.stem for p in sorted(self.apps.iterdir()) if p.read_text().count('NotShowIn=Brackhorn;') == 1]
        self.assertEqual(hidden, ['hearth-files', 'hearth-photos'])
        said = (self.root / 'etc/xdg/brackhorn-mimeapps.list').read_text()
        self.assertIn('image/png=brackhorn-viewer.desktop;', said)
        self.assertIn('inode/directory=brackhorn-files.desktop;', said)

    def test_an_entry_for_the_desktop_from_before_only_keeps_one_of_the_two_keys(self):
        self.put('brackhorn-files')
        (self.apps / 'hearth-files.desktop').write_text('[Desktop Entry]\nType=Application\nName=X\nOnlyShowIn=Nimbus;Brackhorn;\n')
        self.assertEqual(self.run_()[0], 0)
        t = (self.apps / 'hearth-files.desktop').read_text()
        self.assertIn('OnlyShowIn=Nimbus;\n', t)
        self.assertNotIn('NotShowIn', t)

    def test_one_the_desktop_came_without_is_an_error_and_ours_stays(self):
        self.put('hearth-player')
        code, said = self.run_()
        self.assertTrue(code)
        self.assertIn('without videos (for hearth-player)', said)
        self.assertNotIn('NotShowIn', (self.apps / 'hearth-player.desktop').read_text())

    def test_show_in_folder_is_the_desktops_files(self):
        p = load(ROOT / 'hosts/linux/desktop/shell/hearth-portal', 'hearth_portal_t')
        self.assertEqual(p.their_files({'XDG_CURRENT_DESKTOP': 'Brackhorn'}, '/a/b'), [['/usr/lib/brackhorn/brackhorn-files', '/a/b']])
        self.assertEqual(p.their_files({'XDG_CURRENT_DESKTOP': 'Nimbus:wlroots'}, '/a/b'), [])


if __name__ == '__main__':
    unittest.main()

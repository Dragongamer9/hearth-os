"""Apps the Hearth Store installs as a .deb (docs/HEARTH-STORE.md "Apps that come as a .deb"; Hearth AI from 1.18.1):
the list says so in "deb" while "asset" goes on naming the AppImage, so a Store from before finds nothing to install
instead of putting the .deb in place of her AppImage; tools/store-check.py refuses a list that breaks that."""
import importlib.util
import json
import pathlib
import sys
import unittest

sys.dont_write_bytecode = True
ROOT = pathlib.Path(__file__).resolve().parents[3]
CATALOG = ROOT / 'os/system_files/usr/share/hearth/store/catalog.json'
spec = importlib.util.spec_from_file_location('store_check_t', ROOT / 'tools/store-check.py')
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)


def lst(**kw):
    app = {'id': 'hearth-ai', 'name': 'Hearth AI', 'github': 'o/r', 'asset': 'x86_64.AppImage',
           'deb': {'package': 'hearth-ai', 'asset': 'amd64.deb', 'exe': '/opt/Hearth AI/hearth-ai'}}
    app.update(kw)
    return {'serial': 1, 'apps': [{k: v for k, v in app.items() if v is not None}]}


class DebApps(unittest.TestCase):
    def test_hearth_ai_in_the_built_in_list(self):
        d = json.loads(CATALOG.read_text())
        e = next(a for a in d['apps'] if a['id'] == 'hearth-ai')
        self.assertEqual(e['deb'], {'package': 'hearth-ai', 'asset': 'amd64.deb', 'exe': '/opt/Hearth AI/hearth-ai'})
        self.assertEqual((e['asset'], e['file']), ('x86_64.AppImage', 'Hearth-AI.AppImage'))
        self.assertEqual(e['data'], ['~/HearthAI', '~/.config/Hearth AI'])
        self.assertEqual(check.problems(d), [])

    def test_the_list_check(self):
        self.assertEqual(check.problems(lst()), [])
        self.assertEqual(check.problems(lst(deb=None)), [])
        self.assertTrue(check.problems(lst(asset='amd64.deb')), 'an older Store would run the .deb as the app')
        self.assertTrue(check.problems(lst(asset='amd64.deb', deb=None)))
        for bad in ({'package': 'Bad Name'}, {'exe': '/home/x/app'}, {'exe': '/opt/../etc/x'}, {'asset': 'x.AppImage'}, {'asset': '../a.deb'}):
            self.assertTrue(check.problems(lst(deb={**lst()['apps'][0]['deb'], **bad})), bad)
        self.assertTrue(check.problems(lst(deb={'package': 'hearth-ai'})))


if __name__ == '__main__':
    unittest.main()

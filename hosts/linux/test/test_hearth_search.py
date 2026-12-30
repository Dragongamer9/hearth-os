"""Hearth's file index (hosts/linux/desktop/shell/hearth-search, like KDE's Baloo): names and (when asked) documents'
text into SQLite FTS5, hidden folders / caches / game libraries / your exclusions never read, gone files out, paused on
battery, settings written only as you change them (hearth_settings_io), the app menus' and Hearth Files' searches
asking it first, the ECB rates parsed and kept when offline, and the user service at the lowest priority with nothing
at sign-in waiting for it."""
import importlib.machinery
import importlib.util
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest
import zipfile

sys.dont_write_bytecode = True
ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts' / 'linux' / 'desktop' / 'shell'
HELPER = SHELL / 'hearth-search'
UNIT = ROOT / 'os' / 'system_files' / 'usr' / 'lib' / 'systemd' / 'user' / 'hearth-search.service'


def load(name, path):
    loader = importlib.machinery.SourceFileLoader(name, str(path))
    spec = importlib.util.spec_from_loader(name, loader)
    mod = importlib.util.module_from_spec(spec)
    loader.exec_module(mod)
    return mod


class Index(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        h = pathlib.Path(self.tmp.name)
        self.home = h
        self.env = dict(os.environ, HOME=str(h), XDG_CONFIG_HOME=str(h / '.config'), XDG_DATA_HOME=str(h / '.local/share'),
                        XDG_CACHE_HOME=str(h / '.cache'), XDG_STATE_HOME=str(h / '.local/state'), HEARTH_INPUT='')
        # (XDG_STATE_HOME too: other tests in the same run set it in os.environ, and the events log follows it)
        for d in ('Documents/Taxes', 'Music', '.secret', 'node_modules', 'Games/steamapps', 'Private', '.cache'):
            (h / d).mkdir(parents=True, exist_ok=True)
        (h / 'Documents/report.txt').write_text('the quarterly budget numbers')
        (h / 'Documents/Taxes/Budget-2026.ods').write_bytes(b'')
        (h / '.secret/budget.txt').write_text('x')
        (h / 'node_modules/budget.js').write_text('x')
        (h / 'Games/steamapps/budget.vdf').write_text('x')
        (h / 'Private/budget-private.txt').write_text('x')
        (h / 'Music/song.mp3').write_bytes(b'')
        with zipfile.ZipFile(h / 'Documents/letter.docx', 'w') as z:
            z.writestr('word/document.xml', '<w:document><w:p><w:t>Dear landlord, about the heating</w:t></w:p></w:document>')
        with zipfile.ZipFile(h / 'Documents/minutes.odt', 'w') as z:
            z.writestr('content.xml', '<office:text><text:p>Café meeting &amp; plans</text:p></office:text>')

    def tearDown(self):
        self.tmp.cleanup()

    def run_h(self, *args, stdin=''):
        env = dict(self.env, HEARTH_INPUT=stdin)
        r = subprocess.run([sys.executable, str(HELPER)] + list(args), capture_output=True, text=True, env=env, timeout=60)
        last = r.stdout.strip().splitlines()[-1] if r.stdout.strip() else ''
        return r.returncode, (json.loads(last) if last and not last.startswith('error:') else last)

    def names(self, hits):
        return sorted(x['name'] for x in hits)

    def test_hidden_folders_that_are_really_in_sight_stay_out(self):
        """Hearth from scratch: ~/.local/share is ~/AppData/Local. The index was in its own index and wrote itself again for ever."""
        import shutil
        for name, real in (('.local/share', 'AppData/Local'), ('.config', 'AppData/Roaming')):
            shutil.rmtree(self.home / name, ignore_errors=True)
            (self.home / real).mkdir(parents=True)
            (self.home / name).parent.mkdir(parents=True, exist_ok=True)
            (self.home / name).symlink_to(self.home / real)
        (self.home / 'AppData/Roaming/budget-app.json').write_text('x')
        self.run_h('index')
        import sqlite3
        db = sqlite3.connect(self.home / 'AppData/Local/hearth/search/index.db')
        paths = [r[0] for r in db.execute('SELECT path FROM files')]
        db.close()
        self.assertTrue(any(p.endswith('Documents/report.txt') for p in paths))
        self.assertFalse([p for p in paths if 'AppData' in p])
        # somebody's own folder with that name, which nothing hidden leads to, is theirs
        spec = "import importlib.machinery as m,importlib.util as u;l=m.SourceFileLoader('s',%r);x=u.module_from_spec(u.spec_from_loader('s',l));l.exec_module(x);print(sorted(x.in_sight()))" % str(HELPER)
        for name in ('.local/share', '.config'):
            (self.home / name).unlink()
            (self.home / name).mkdir()
        self.assertEqual(subprocess.run([sys.executable, '-c', spec], capture_output=True, text=True, env=self.env).stdout.strip(), '[]')

    def test_no_index_yet_says_so(self):
        self.assertEqual(self.run_h('query', 'budget'), (0, None))

    def test_names_and_what_is_never_read(self):
        self.assertEqual(self.run_h('prefs-set', stdin='{"exclude": ["~/Private"]}')[0], 0)
        code, res = self.run_h('index')
        self.assertEqual(code, 0, res)
        _, hits = self.run_h('query', 'budget')
        self.assertEqual(self.names(hits), ['Budget-2026.ods'])        # not hidden, node_modules, steamapps, Private
        self.assertEqual(hits[0]['folder'], 'Documents › Taxes')
        _, hits = self.run_h('query', 'heating')
        self.assertEqual(hits, [])                                     # documents' text: off until you turn it on
        db = self.home / '.local/share/hearth/search/index.db'
        self.assertEqual(oct(db.stat().st_mode & 0o777), '0o600')

    def test_a_name_that_isnt_utf8_doesnt_stop_the_index(self):
        # The owner's PC, Dec 3: one file named with bytes that aren't UTF-8 stopped the whole index (UnicodeEncodeError).
        odd = os.fsencode(str(self.home / 'Documents')) + b'/budget-\xff\xfe.txt'
        try:
            with open(odd, 'wb') as f:
                f.write(b'x')
        except OSError:
            self.skipTest('this file system takes only UTF-8 names')
        code, res = self.run_h('index')
        self.assertEqual(code, 0, res)
        _, hits = self.run_h('query', 'budget')
        self.assertIn('Budget-2026.ods', self.names(hits))           # the rest is still found

    def test_a_folder_with_a_bad_name_and_any_other_surprise_never_stops_the_index(self):
        # The owner's PC, Dec 8, 2026: hearth-search.service crashed three times on one name that wasn't UTF-8
        # ("surrogates not allowed"), systemd gave up, and search went stale with no word. Nothing about one file or
        # folder may stop the walk, and the log says which one it was.
        base = os.fsencode(str(self.home / 'Documents'))
        try:
            os.mkdir(base + b'/old-zip-\xff\xfe')
            with open(base + b'/old-zip-\xff\xfe/budget-inside.txt', 'wb') as f:
                f.write(b'x')
            with open(base + b'/bad\xff\xfename.txt', 'wb') as f:
                f.write(b'x')
        except OSError:
            self.skipTest('this file system takes only UTF-8 names')
        env = dict(self.env)
        r = subprocess.run([sys.executable, str(HELPER), 'index'], capture_output=True, text=True, env=env, timeout=60)
        self.assertEqual(r.returncode, 0, r.stderr[-600:])
        self.assertNotIn('Traceback', r.stderr)
        self.assertIn('left out', r.stderr)
        self.assertIn('bad\\udcff\\udcfename.txt', r.stderr, 'the log names the file that was left out')
        _, hits = self.run_h('query', 'budget')
        self.assertIn('Budget-2026.ods', self.names(hits))
        # the folder-by-folder update (what the watcher runs) takes the same folder without stopping
        code, res = self.run_h('update', str(self.home / 'Documents'))
        self.assertEqual(code, 0, res)
        # and any other error on one file is logged and stepped over
        mod = load('hearth_search_guard', HELPER)
        said = []
        mod.note_once = lambda key, line: said.append(line)
        def boom(*a):
            raise ValueError('something odd about this one')
        mod.put = boom
        self.assertEqual(mod.safe_put(None, None, '/x/odd.bin', 'odd.bin', '/x', False, None, False), 'skipped')
        self.assertIn('/x/odd.bin', said[0])
        self.assertIn('ValueError', said[0])

    def test_contents_and_gone_files(self):
        self.run_h('prefs-set', stdin='{"contents": true}')
        self.run_h('index')
        _, hits = self.run_h('query', 'landlord')
        self.assertEqual(self.names(hits), ['letter.docx'])
        self.assertIn('[landlord]', hits[0]['snippet'])
        _, hits = self.run_h('query', 'cafe')                         # accents folded
        self.assertEqual(self.names(hits), ['minutes.odt'])
        _, hits = self.run_h('query', 'quarterly', '--under', str(self.home / 'Music'))
        self.assertEqual(hits, [])
        (self.home / 'Documents/report.txt').unlink()
        _, res = self.run_h('index')
        self.assertEqual(res['removed'], 1)
        _, hits = self.run_h('query', 'quarterly')
        self.assertEqual(hits, [])
        # contents off again: the text is dropped from the index
        self.run_h('prefs-set', stdin='{"contents": false}')
        self.run_h('index')
        _, hits = self.run_h('query', 'landlord', '--contents')
        self.assertEqual(hits, [])

    def test_settings_only_what_you_change(self):
        cfg = self.home / '.config/hearth/search.json'
        self.run_h('status')
        self.run_h('index')
        self.assertFalse(cfg.exists(), 'defaults must never be written')
        self.assertEqual(self.run_h('prefs-set', stdin='{"bogus": 1}')[1], 'error: Unknown setting: bogus')
        self.assertEqual(self.run_h('prefs-set', stdin='{"contents": "yes"}')[1], 'error: contents must be true or false')
        self.run_h('prefs-set', stdin='{"pluginsOff": {"emoji": true, "calc": false}}')
        self.assertEqual(json.loads(cfg.read_text()), {'pluginsOff': {'emoji': True}})
        cfg.write_text(json.dumps({'pluginsOff': {'emoji': True}, 'someoneElse': 5}))
        self.run_h('prefs-set', stdin='{"indexing": false}')
        self.assertEqual(json.loads(cfg.read_text()), {'pluginsOff': {'emoji': True}, 'someoneElse': 5, 'indexing': False})
        self.assertEqual(self.run_h('enabled')[0], 1)
        self.run_h('prefs-set', stdin='{"indexing": null}')
        self.assertEqual(self.run_h('enabled')[0], 0)
        # a damaged file is not overwritten with defaults by reading it
        cfg.write_text('{not json')
        self.run_h('status')
        self.assertTrue(cfg.exists())

    def test_new_files_found_before_the_index_catches_up(self):
        self.run_h('index')
        (self.home / 'Documents' / 'budget-new.txt').write_text('x')          # Documents' time changes
        (self.home / 'Fresh' / 'deep').mkdir(parents=True)
        (self.home / 'Fresh' / 'deep' / 'budget-deep.txt').write_text('x')    # a new folder: everything in it
        (self.home / 'node_modules' / 'budget2.js').write_text('x')           # still never from the index
        _, hits = self.run_h('query', 'budget')
        self.assertEqual(self.names(hits), ['Budget-2026.ods', 'budget-deep.txt', 'budget-new.txt', 'budget-private.txt'])

    def test_update_only_changed_folders(self):
        self.run_h('index')
        (self.home / 'Music' / 'budget-song.mp3').write_bytes(b'')
        (self.home / 'Documents' / 'Taxes' / 'Budget-2026.ods').unlink()
        code, res = self.run_h('update', str(self.home / 'Music'), str(self.home / 'Documents' / 'Taxes'))
        self.assertEqual((code, res['added'], res['removed']), (0, 1, 1))
        db = self.home / '.local/share/hearth/search/index.db'
        import sqlite3
        names = [r[0] for r in sqlite3.connect(str(db)).execute("SELECT name FROM files WHERE name LIKE '%budget%'")]
        self.assertEqual(sorted(names), ['budget-private.txt', 'budget-song.mp3'])

    def test_unindexed_folders_listed_for_files(self):
        self.run_h('prefs-set', stdin='{"exclude": ["~/Private"]}')
        self.run_h('index')
        _, u = self.run_h('unindexed', str(self.home))
        self.assertEqual(u, sorted([str(self.home / 'node_modules'), str(self.home / 'Games/steamapps'), str(self.home / 'Private')]))

    def test_damaged_index_is_moved_aside_and_made_again(self):
        self.run_h('index')
        d = self.home / '.local/share/hearth/search'
        (d / 'index.db').write_bytes(b'this is not a database' * 100)
        for f in ('index.db-wal', 'index.db-shm'):
            (d / f).unlink(missing_ok=True)
        self.assertEqual(self.run_h('query', 'budget'), (0, None))           # searches fall back, no crash
        self.assertTrue(any(f.name.startswith('index.db.broken-') for f in d.iterdir()))
        code, res = self.run_h('index')
        self.assertEqual((code, res['ok']), (0, True))
        _, hits = self.run_h('query', 'budget')
        self.assertEqual(self.names(hits), ['Budget-2026.ods', 'budget-private.txt'])
        log = self.home / '.local/state/nimbus/settings-events.log'
        self.assertIn('search index was damaged', log.read_text())

    def test_rebuild(self):
        self.run_h('index')
        code, res = self.run_h('rebuild')
        self.assertEqual((code, res['ok']), (0, True))
        import time
        for _ in range(100):                                  # the new index is made in the background
            st = self.run_h('status')[1]
            if st['complete'] and not st['running']:
                break
            time.sleep(0.1)
        self.assertTrue(st['complete'])
        self.assertEqual(self.names(self.run_h('query', 'budget')[1]), ['Budget-2026.ods', 'budget-private.txt'])


class Battery(unittest.TestCase):
    def setUp(self):
        self.mod = load('hearth_search_mod', HELPER)
        self.tmp = tempfile.TemporaryDirectory()

    def tearDown(self):
        self.tmp.cleanup()

    def supply(self, name, **files):
        d = pathlib.Path(self.tmp.name) / name
        d.mkdir()
        for k, v in files.items():
            (d / k).write_text(v)

    def test_on_battery(self):
        self.assertFalse(self.mod.on_battery(self.tmp.name))           # a desktop: nothing there
        self.supply('BAT0', type='Battery', status='Discharging')
        self.supply('AC', type='Mains', online='0')
        self.assertTrue(self.mod.on_battery(self.tmp.name))
        (pathlib.Path(self.tmp.name) / 'AC' / 'online').write_text('1')
        self.assertFalse(self.mod.on_battery(self.tmp.name))

    def test_any_charger_online_wins_whatever_the_order(self):
        # a laptop with an offline USB-C port listed after the online mains (and before it, in the other test)
        self.supply('BAT0', type='Battery', status='Discharging')
        self.supply('ucsi-source-psy-1', type='USB', online='0')
        self.supply('AC0', type='Mains', online='1')
        self.supply('ucsi-source-psy-2', type='USB', online='0')
        self.assertFalse(self.mod.on_battery(self.tmp.name))

    def test_offline_charger_then_charging_battery(self):
        self.supply('AC', type='Mains', online='0')
        self.supply('BAT1', type='Battery', status='Charging')
        self.assertFalse(self.mod.on_battery(self.tmp.name))

    def test_inotify_says_which_folder_changed(self):
        try:
            ino = self.mod.Inotify()
        except OSError:
            self.skipTest('no inotify here')
        d = pathlib.Path(self.tmp.name) / 'watched'
        d.mkdir()
        self.assertTrue(ino.add(str(d)))
        (d / 'new.txt').write_text('x')
        got = {}
        for _ in range(10):
            got.update(ino.read(0.5))
            if got:
                break
        self.assertIn(str(d), got)

    def test_controller_battery_is_not_the_pc(self):
        self.supply('ps-controller-battery', type='Battery', scope='Device', status='Discharging')
        self.assertFalse(self.mod.on_battery(self.tmp.name))

    def test_ecb_rates(self):
        xml = ("<gesmes:Envelope><Cube><Cube time='2026-11-13'><Cube currency='USD' rate='1.1234'/><Cube currency='JPY' rate='170.5'/>"
               "<Cube currency='GBP' rate='0.87'/><Cube currency='CHF' rate='0.93'/><Cube currency='SEK' rate='11.2'/></Cube></Cube></gesmes:Envelope>")
        d = self.mod.parse_ecb(xml)
        self.assertEqual(d['date'], '2026-11-13')
        self.assertEqual(d['rates']['USD'], 1.1234)
        self.assertEqual(d['rates']['EUR'], 1.0)
        with self.assertRaises(self.mod.Fail):
            self.mod.parse_ecb('<html>captive portal</html>')

    def test_offline_keeps_old_rates(self):
        def boom():
            raise OSError('no network')
        old = dict(os.environ)
        try:
            os.environ['XDG_CONFIG_HOME'] = self.tmp.name
            mod = load('hearth_search_mod2', HELPER)
            mod.RATES = os.path.join(self.tmp.name, 'rates.json')
            pathlib.Path(mod.RATES).write_text('{"date": "2026-11-01", "source": "ecb", "rates": {"EUR": 1}}')
            self.assertEqual(mod.rates(fetch=boom)['offline'], True)
            self.assertIn('2026-11-01', pathlib.Path(mod.RATES).read_text())
        finally:
            os.environ.clear()
            os.environ.update(old)


class Wiring(unittest.TestCase):
    def test_service_is_low_priority_and_wanted_by_nothing(self):
        u = UNIT.read_text()
        for line in ('Nice=19', 'IOSchedulingClass=idle', 'ExecCondition=/usr/bin/python3 /usr/share/nimbus/desktop/shell/hearth-search enabled'):
            self.assertIn(line, u)
        self.assertNotIn('\n[Install]', u)
        auto = (ROOT / 'hosts/linux/desktop/labwc/autostart').read_text()
        self.assertIn('systemctl --user start --no-block hearth-search.service >/dev/null 2>&1 &', auto)

    def test_a_service_that_gave_up_is_said_and_can_be_started_again(self):
        # Dec 8, 2026: "Start request repeated too quickly", then nothing: Settings › Search still looked fine.
        mod = load('hearth_search_service', HELPER)
        gave_up = mod.service_state(show=lambda: 'ActiveState=failed\nSubState=failed\nResult=start-limit-hit\n')
        self.assertEqual(gave_up['state'], 'failed')
        self.assertIn('several times in a row', gave_up['why'])
        self.assertEqual(mod.service_state(show=lambda: 'ActiveState=active\nSubState=running\nResult=success\n')['state'], 'running')
        # indexing turned off skips the service: that's not a failure
        self.assertEqual(mod.service_state(show=lambda: 'ActiveState=inactive\nSubState=dead\nResult=exec-condition\n')['state'], 'stopped')
        self.assertEqual(mod.service_state(show=lambda: (_ for _ in ()).throw(OSError()))['state'], 'unknown')
        self.assertIn("'service': service_state()", HELPER.read_text())
        qml = (SHELL / 'SetSearch.qml').read_text()
        self.assertIn('st.service.state === "failed"', qml)
        self.assertIn('job.run(["start"]', qml)
        self.assertIn('Start the file index again', qml)
        rust = (ROOT / 'hosts/hearth-ui/apps/settings/src/cats/system_lang.rs').read_text()
        self.assertIn('"Start again"', rust)
        self.assertIn('py("hearth-search", &["start"])', rust)

    def test_the_service_runs_the_hearth_search_in_use_not_only_the_built_in_one(self):
        # The crash was fixed in Mantel's copy on Dec 4, but the service only ever ran the copy built into Hearth OS,
        # so the fix never reached it. Mantel starts the index through "start", which points the service at a launcher
        # that finds the Mantel in use (the Store's copy) and falls back to the built-in one.
        mod = load('hearth_search_newest', HELPER)
        with tempfile.TemporaryDirectory() as t:
            launcher, dropin = os.path.join(t, 'run/hearth-search-run'), os.path.join(t, 'unit.d/10-hearth-store.conf')
            self.assertTrue(mod.ensure_newest(launcher, dropin))
            self.assertFalse(mod.ensure_newest(launcher, dropin), 'nothing is written again when nothing changed')
            text = open(launcher).read()
            self.assertTrue(os.access(launcher, os.X_OK))
            self.assertIn('hearth-part path mantel', text)
            self.assertIn('d=/usr/share/nimbus/desktop/shell', text, 'the built-in copy is the fallback')
            self.assertEqual(subprocess.run(['sh', '-n', launcher]).returncode, 0)
            d = open(dropin).read()
            self.assertIn('ExecStart=\nExecStart=%s watch\n' % launcher, d)
            self.assertIn('ExecCondition=\nExecCondition=%s enabled\n' % launcher, d)
        self.assertIn('Quickshell.execDetached(["python3", Quickshell.shellDir + "/hearth-search", "start"])', (SHELL / 'shell.qml').read_text())

    def test_menus_and_files_ask_the_index_first(self):
        self.assertIn("'hearth-search'", (SHELL / 'hearth-appmenu').read_text())
        files = (SHELL / 'hearth-files').read_text()
        self.assertIn('got = None if hidden or glob else indexed_search(root, query.strip(), limit)', files)

    def test_appmenu_uses_index_hits(self):
        mod = load('hearth_appmenu_mod', SHELL / 'hearth-appmenu')
        mod.indexed = lambda q, limit: [{'path': '/x/a', 'name': 'a', 'folder': 'Home', 'dir': False, 'when': 1}]
        self.assertEqual(mod.find_files('ab')[0]['path'], '/x/a')
        mod.indexed = lambda q, limit: None
        with tempfile.TemporaryDirectory() as t:
            pathlib.Path(t, 'abc.txt').write_text('')
            self.assertEqual(mod.find_files('ab', base=t)[0]['name'], 'abc.txt')


if __name__ == '__main__':
    unittest.main()

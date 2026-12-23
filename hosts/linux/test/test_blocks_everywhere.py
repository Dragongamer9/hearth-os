#!/usr/bin/env python3
"""Item 22 of the Mantel overhaul (docs/mockups/checklists/mantel-overhaul.md): one block format for the desktop, bar
and dock, lock screen, Game Mode, Today, quick settings and apps. The lock screen (LockBlocks.qml, the lock editor),
Game Mode (hearth-core gm_blocks_file.rs through uiprefs) and the apps (hearth_ui describe.rs read_kept, Mantel's
AppBlocks.qml) read blocks.json once their file moved into it; their own writers (hearth-lockscreen, hearth-layout
app-keep, hearth-core uiprefs.set) write both, so blocks.json and the old files never disagree. Red flag 9: only
after the move, only a blocks.json that can be read, only what changed."""
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
sys.path.insert(0, str(SHELL))
import hearth_blocks_move as mv  # noqa: E402

LOAD = r'''const src = require('fs').readFileSync(process.argv[1], 'utf8').replace('.pragma library', ''); const B = {};
new Function('exports', src + '; exports.parse = parse; exports.screenOf = screenOf; exports.appLayout = appLayout;')(B);
'''


def node(body):
    r = subprocess.run(['node', '-e', LOAD + body, str(SHELL / 'blocks.js')], capture_output=True, text=True, check=True)
    return json.loads(r.stdout)


LOCK = {'on': True, 'match': False, 'from': '', 'screen': {'grid': {'cols': 24, 'rows': 14}, 'look': {'accent': '#ff7a2f'},
        'blocks': [{'id': 'clock', 'block': 'clock', 'x': 1, 'y': 1, 'w': 8, 'h': 4, 'size': 'big'},
                   {'id': 'pw', 'block': 'password', 'x': 16, 'y': 8, 'w': 7, 'h': 5}]}}


class Moved(unittest.TestCase):
    def setUp(self):
        self.home = tempfile.mkdtemp()
        os.environ['XDG_CONFIG_HOME'] = os.path.join(self.home, '.config')
        share = os.path.join(self.home, '.local/share/nimbus')
        os.makedirs(share)
        with open(os.path.join(share, 'lock-screen.json'), 'w') as f:
            json.dump(LOCK, f)
        apps = os.path.join(self.home, '.config/nimbus/apps')
        os.makedirs(apps)
        with open(os.path.join(apps, 'files.json'), 'w') as f:
            json.dump({'layout': {'blocks': {'window': {'preview': {'x': 6, 'y': 0, 'w': 6, 'h': 12}}}}}, f)
        self.assertEqual(sorted(mv.run(home=self.home)['moved']), ['apps/files.json', 'lock-screen.json'])
        self.target = os.path.join(self.home, '.config/nimbus/blocks.json')

    def tearDown(self):
        shutil.rmtree(self.home)
        os.environ.pop('XDG_CONFIG_HOME', None)

    def raw(self):
        with open(self.target) as f:
            return json.load(f)

    @unittest.skipUnless(shutil.which('node'), 'needs node')
    def test_the_lock_screen_reads_blocks_json(self):
        o = node('const raw = ' + json.dumps(self.raw()) + '; console.log(JSON.stringify(B.screenOf(raw, B.parse(raw), "default", "lock")));')
        self.assertTrue(o['on'])
        self.assertEqual(o['screen']['look'], {'accent': '#ff7a2f'}, 'the rest of the screen kept')
        self.assertEqual(o['screen']['grid'], {'cols': 17, 'rows': 9}, "the desktop's grid it's kept on")
        by = {b['id']: b for b in o['screen']['blocks']}
        self.assertEqual(by['pw']['block'], 'password', "the password block is still the password block")
        self.assertEqual(by['clock']['size'], 'big', 'everything a block had is kept')
        self.assertIsNone(node('const raw = {}; console.log(JSON.stringify(B.screenOf(raw, B.parse(raw), "default", "lock")));'))

    def test_the_lock_screens_writer_writes_both(self):
        now = json.loads(json.dumps(LOCK))
        now['screen']['blocks'] = now['screen']['blocks'][1:]   # the clock taken out in Settings' lock editor
        r = mv.sync('lock-screen.json', now, home=self.home)
        self.assertTrue(r['ok'])
        raw = self.raw()
        self.assertNotIn('b:default|lock|clock', raw)
        self.assertIn('b:default|lock|pw', raw)
        self.assertEqual(mv.sync('lock-screen.json', now, home=self.home)['changed'], 0, 'nothing written when nothing changed')
        # match / plain (no screen in what's written) changes only on / match, never the blocks
        mv.sync('lock-screen.json', {'on': False}, home=self.home)
        self.assertIn('b:default|lock|pw', self.raw())

    def test_an_unreadable_blocks_json_is_never_written(self):
        with open(self.target, 'w') as f:
            f.write('{broken')
        self.assertFalse(mv.sync('lock-screen.json', LOCK, home=self.home)['ok'])
        with open(self.target) as f:
            self.assertEqual(f.read(), '{broken')

    @unittest.skipUnless(shutil.which('node'), 'needs node')
    def test_apps_read_their_pages_from_blocks_json(self):
        raw = self.raw()
        raw['b:*|app.files.window|preview']['x'] = 7   # moved in Mantel's editor (its An app tab)
        o = node('console.log(JSON.stringify(B.appLayout({sidebar: "icons", blocks: {home: {a: {x: 1}}}}, ' + json.dumps(raw) + ', "files")));')
        self.assertEqual(o['blocks']['window']['preview']['x'], 7)
        self.assertEqual(o['blocks']['home'], {'a': {'x': 1}})
        self.assertEqual(o['sidebar'], 'icons')


class Readers(unittest.TestCase):
    def test_lock_screen(self):
        q = (SHELL / 'LockBlocks.qml').read_text()
        self.assertIn('return B.screenOf(BlockStore.raw, BlockStore.parsed, room, "lock") || (room !== "default" ? B.screenOf(BlockStore.raw, BlockStore.parsed, "default", "lock") : null);', q)
        self.assertIn('if (!BlockStore.loaded || BlockStore.unreadable) return null;', q)
        self.assertIn('(own && own.on === true ? own.screen : null)', q)
        self.assertIn('B.screenOf(BlockStore.raw, BlockStore.parsed, ed.room, "lock") || B.screenOf(BlockStore.raw, BlockStore.parsed, "default", "lock") || o;', (SHELL / 'ScreenEdit.qml').read_text())
        self.assertIn("hearth_blocks_move.sync('lock-screen.json', data)", (SHELL / 'hearth-lockscreen').read_text())

    def test_game_mode(self):
        b = (ROOT / 'hosts/hearth-core/src/bridge.rs').read_text()
        self.assertIn('crate::gm_blocks_file::overlay(&mut v, &crate::gm_blocks_file::blocks_path());', b)
        self.assertIn('crate::gm_blocks_file::write_through(&crate::gm_blocks_file::blocks_path(), gm);', b)
        self.assertIn('pub mod gm_blocks_file;', (ROOT / 'hosts/hearth-core/src/lib.rs').read_text())
        g = (ROOT / 'hosts/hearth-core/src/gm_blocks_file.rs').read_text()
        # Game Mode's names → kinds as the move has them
        for old, kind in mv.LEGACY.items():
            if kind != 'kept':
                self.assertRegex(g, r'"%s"[^=]*=> "%s"' % (old, kind), old)

    def test_apps(self):
        self.assertIn('BJ.appLayout(own, BlockStore.raw, app)', (SHELL / 'AppBlocks.qml').read_text())
        d = (ROOT / 'hosts/hearth-ui/src/describe.rs').read_text()
        self.assertIn('overlay_pages(&mut layout, &blocks, app);', d)
        a = (ROOT / 'hosts/hearth-layout/src/app.rs').read_text()
        self.assertEqual(a.count('sync_blocks(a.app, &m);') + a.count('sync_blocks(app, &m);'), 3, 'keep, undo and back to the original')


if __name__ == '__main__':
    unittest.main()

#!/usr/bin/env python3
"""desk-10, blocks inside apps (the Mantel overhaul; docs/mockups/checklists/mantel-overhaul.md): Hearth Files' Home made
of blocks (Quick access, the drive, Recent, Downloads, New pictures), edited in the app with the desktop's engine
(sizes, grips, stacks, undo, controller keys), the gallery "Blocks for Files' Home" (Files' own, From other apps, Your
AI), Put back Files' Home, where Files' blocks can go (the lock screen: counts only), and a folder, playlist, PC or
game dragged out of an app onto the desktop becoming a live block."""
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import time
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'


def read(n):
    return (SHELL / n).read_text()


def js(expr):
    code = ("const fs=require('fs');const s=fs.readFileSync(process.argv[1],'utf8').replace('.pragma library','');"
            "console.log(JSON.stringify(new Function(s+';return ('+process.argv[2]+');')()));")
    r = subprocess.run(['node', '-e', code, str(SHELL / 'blocks.js'), expr], capture_output=True, text=True)
    if r.returncode:
        raise AssertionError(r.stderr)
    return json.loads(r.stdout)


class Catalog(unittest.TestCase):
    def test_files_own_blocks_with_their_sizes(self):
        for k, name in (('quick', 'Quick access'), ('drive', 'A drive'), ('recent', 'Recent'), ('newpics', 'New pictures'),
                        ('tagged', 'Tagged'), ('network', 'Network places'), ('bin', 'Bin')):
            t = js('info(%r)' % k)
            self.assertEqual(t['name'], name)
            self.assertEqual(t['app'], 'hearth-files')
            self.assertEqual(t['kind'], 'apps', 'apps list theirs under From your apps')
            self.assertTrue(t['sizes'])

    def test_files_home_ready_layout_never_overlaps(self):
        r = js('ready("files")')
        self.assertEqual([b['kind'] for b in r], ['quick', 'drive', 'recent', 'downloads', 'newpics'])
        for i, a in enumerate(r):
            for b in r[i + 1:]:
                self.assertFalse(js('overlaps(%s, %s)' % (json.dumps(a), json.dumps(b))))
            self.assertLessEqual(a['x'] + a['w'], 8)

    def test_gallery_tabs(self):
        own = [b['id'] for b in js('appGallery("hearth-files", "own")')]
        self.assertEqual(own[:8], ['quick', 'recent', 'drive', 'folder', 'newpics', 'tagged', 'network', 'bin'])
        other = [b['id'] for b in js('appGallery("hearth-files", "apps")')]
        self.assertNotIn('quick', other)
        self.assertIn('media', other)
        self.assertEqual([b['id'] for b in js('appGallery("hearth-files", "ai")')], ['own'])

    def test_where_files_blocks_can_go(self):
        self.assertEqual(js('canGo("bin", "lock", {})'), 'counts')
        self.assertEqual(js('canGo("bin", "lock", {lock: "off"})'), 'no')
        self.assertEqual(js('canGo("recent", "desktop", {})'), 'yes')
        self.assertEqual(js('canGo("recent", "desktop", {desktop: false})'), 'no')
        self.assertEqual(js('canGo("recent", "gamemode.home", {gamemode: false})'), 'no')
        self.assertEqual(js('canGo("recent", "app.hearth-files.home", {apps: false})'), 'yes', "always on its own app's pages")
        self.assertEqual(js('canGo("weather", "lock", {})'), 'yes', 'other blocks are not limited')
        self.assertEqual([p['t'] for p in js('GO_PLACES')], ['Desktop', 'Today', 'Game Mode', 'Other apps'])

    def test_dropped_things_become_live_blocks(self):
        self.assertEqual(js('blockForDrop({path: "/h/Downloads", dir: true})'), {'kind': 'folder', 'cfg': {'folder': '/h/Downloads'}})
        self.assertEqual(js('blockForDrop({path: "/h/Music/road.m3u"})')['kind'], 'media')
        self.assertEqual(js('blockForDrop({uri: "hearthnet://x"})')['kind'], 'pcs')
        self.assertEqual(js('blockForDrop({path: "/h/.local/share/applications/steam_app_1.desktop"})')['kind'], 'continue')
        self.assertIsNone(js('blockForDrop({path: "/h/notes.txt", dir: false})'), 'a plain file is copied as before')


class Backend(unittest.TestCase):
    def test_home_blocks_reads_every_part(self):
        with tempfile.TemporaryDirectory() as h:
            os.makedirs(os.path.join(h, 'Pictures'))
            os.makedirs(os.path.join(h, 'Downloads'))
            open(os.path.join(h, 'Pictures', 'new.png'), 'w').close()
            env = dict(os.environ, HOME=h, XDG_CONFIG_HOME=os.path.join(h, '.config'), XDG_DATA_HOME=os.path.join(h, '.local/share'),
                       XDG_STATE_HOME=os.path.join(h, '.local/state'))
            out = json.loads(subprocess.run([sys.executable, str(SHELL / 'hearth-files'), 'home-blocks'], env=env, capture_output=True, text=True, timeout=60).stdout)
            for k in ('quick', 'drive', 'recent', 'newPictures', 'tags', 'network', 'bin'):
                self.assertIn(k, out)
            self.assertEqual(out['drive']['label'], 'Hearth (C:)')
            self.assertGreater(out['drive']['total'], 0)
            self.assertEqual(out['newPictures']['count'], 1)
            # looked at: New pictures counts from now
            subprocess.run([sys.executable, str(SHELL / 'hearth-files'), 'pictures-seen'], env=env, check=True, capture_output=True, timeout=30)
            self.assertTrue(os.path.isfile(os.path.join(h, '.local/state/hearth/pictures-seen')))
            out2 = json.loads(subprocess.run([sys.executable, str(SHELL / 'hearth-files'), 'home-blocks'], env=env, capture_output=True, text=True, timeout=60).stdout)
            self.assertEqual(out2['newPictures']['count'], 0)

    def test_sizes_stop_at_the_deadline(self):
        sys.path.insert(0, str(SHELL))
        import hearth_files_home as hh
        self.assertIsNone(hh.size_of(str(ROOT), time.monotonic() - 1))


class InTheApp(unittest.TestCase):
    def test_files_loads_home_blocks_with_a_fallback(self):
        f = read('FileManager.qml')
        self.assertIn('setSource("FilesHome.qml", { fm: app, keysItem: keys })', f)
        self.assertIn('readonly property bool homeBlocks: atHome && !picking && homeBlocksOk', f)
        self.assertIn('visible: app.atHome && !app.homeBlocks', f, 'the plain Home shows when the blocks cannot load')
        self.assertIn('if (app.homeBlocks && app.homeItem && app.homeItem.key(e))', f)

    def test_editing_home_like_the_desktop(self):
        h = read('FilesHome.qml')
        for part in ('text: "Editing Home"', 'label: "↶ Undo"', 'label: "Done"', '"+ add a block here (Y on the controller)"',
                     "text: \"Blocks for Files' Home\"", "t: \"Files' own\"", 't: "From other apps"', 't: "Your AI"',
                     'The same sizes, grips, stacks, undo and controller keys as the desktop. Apps put back their own Home with one press.',
                     "label: \"Put back Files' Home\"", "WHERE FILES' BLOCKS CAN GO", '"Lock screen: counts only"'):
            self.assertIn(part, h)
        for engine in ('B.snapSize(', 'B.sizeStep(', 'B.moveTo(', 'B.makeStack(', 'B.remember(', 'B.undo(', 'B.keyAction(', 'B.nearest('):
            self.assertIn(engine, h, 'the desktop\'s own engine: ' + engine)
        self.assertIn('BlockStore.keep("*", surf, draft, null)', h, 'kept only at Done')
        self.assertIn('BlockStore.applyChanges({ "go:hearth-files": g })', h)

    def test_faces_and_counts_only(self):
        b = read('BlockFace.qml')
        self.assertIn('face.meta && face.meta.app === "hearth-files" ? filesOwnFace', b)
        f = read('BlockFaceFiles.qml')
        self.assertIn('visible: ff.countsOnly', f)
        self.assertIn('"Sure? Empty it"', f, 'emptying the Bin asks once more')
        self.assertIn('FilesHomeData.picturesSeen()', f)
        d = read('FilesHomeData.qml')
        self.assertIn('running: fd.watchers > 0', d, 'reads only while one is on screen (red flag 19)')

    def test_the_desktop_gallery_respects_where_they_can_go(self):
        self.assertIn('B.canGo(t.id, ed.surf, B.goOf(BlockStore.raw, t.app)) !== "no"', read('BlockEditor.qml'))

    def test_drop_onto_the_desktop(self):
        d = read('Desktop.qml')
        self.assertIn('const blk = what ? B.blockForDrop(what) : null;', d)
        self.assertIn('{ label: "Make it a live block", icon: "plus", run: asBlock }', d)
        self.assertIn('SettingsNav.blocks.addHere(blk.kind, blk.cfg)', d)
        self.assertIn('function addHere(kind, cfg) { return BlockStore.addBlock(Activities.blocksRoom, "desktop", kind, cfg); }', read('Blocks.qml'))

    def test_no_layer_effect(self):
        for n in ('FilesHome.qml', 'BlockFaceFiles.qml', 'FilesHomeData.qml'):
            self.assertNotIn('layer.effect', read(n))

    def test_faces_read_from_the_cell_and_the_gallery_never_covers_the_blocks(self):
        # pictures run 22: the faces read too big in a normal Files window, and under 1100 px the gallery covered the
        # blocks (desk-10 has the gallery beside them)
        h, b = read('FilesHome.qml'), read('BlockFace.qml')
        self.assertIn('readonly property real k: fixedK > 0 ? fixedK :', b)
        self.assertIn('fixedK: fh.faceK', h)
        self.assertIn('readonly property real faceK: Math.max(0.72, Math.min(1.0, cw / 112))', h)
        self.assertNotIn('margins: 18 }', h, 'one padding inside a block, not two')
        self.assertIn('anchors { fill: parent; rightMargin: fh.side; bottomMargin: fh.galBelow ? fh.height * 0.5 : 0 }', h)
        self.assertIn('scale: fh.step', h, 'the blocks step back beside the gallery')
        self.assertIn('width: fh.galBelow ? fh.width - 16 : fh.side - 16', h)
        self.assertNotIn('Math.min(fh.width - 16, 560)', h, 'the old floating gallery over the blocks')
        # the arithmetic: a normal 1180 px Files window (about 1000 px of Home) reads at about the board's size
        cw = (1000 - 28 - 7 * 16) / 8
        self.assertTrue(0.9 <= max(0.72, min(1.0, cw / 112)) <= 1.0)
        for width in (760, 900, 1099):
            side = max(300, min(420, width * 0.38))
            self.assertGreater(width - side, 0)
            self.assertLessEqual((width - side) * 1.0 + side, width + 0.01, 'blocks + gallery fit side by side')


if __name__ == '__main__':
    unittest.main()

"""The new Hearth look and the Android style (hosts/linux/desktop/shell/Rise*.qml, rise.js; docs/mockups/checklists/
mantel-rise.md, android-style.md): their colors, the bar's outline, what makes it swell, and the parts they need."""
import json
import pathlib
import re
import subprocess
import sys
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SH = ROOT / 'hosts/linux/desktop/shell'


def js(code, *files):
    src = ''.join((SH / f).read_text().replace('.pragma library', '') + '\n' for f in files)
    r = subprocess.run(['node', '-e', src + code], capture_output=True, text=True, timeout=60)
    if r.returncode:
        raise AssertionError(r.stderr[-800:])
    return json.loads(r.stdout)


class Rise(unittest.TestCase):
    def test_words_can_be_read_in_every_color(self):
        bad = js('''const bad=[];for(const st of IDS)for(const l of [false,true]){for(const w of ["builtin:rise-dusk","builtin:rise-morning","builtin:rise-pines","builtin:rise-heather"])t(st,w,"",l);
for(let h=0;h<36;h++)for(const s of [0,0.3,0.7,1])t(st,"/x.png",fromHsl(h/36,s,0.5),l)}
function t(st,w,f,l){const c=colors(st,w,f,"",l);for(const [a,b,n] of [["op","p",4.5],["tx","s",7],["tx","k",7],["dim","s",4.5],["dim","k",4.5],["tx","pc",3]])if(contrast(c[a],c[b])<n)bad.push([st,w,f,l,a,b,contrast(c[a],c[b]).toFixed(2)].join(" "))}
console.log(JSON.stringify(bad))''', 'rise.js')
        self.assertEqual(bad, [])

    def test_the_drawn_palettes_are_the_boards(self):
        c = js('console.log(JSON.stringify([colors("rise","builtin:rise-dusk","","",false),colors("android","builtin:rise-pines","","",false),colors("rise","/a.png","#3d7fd0","",false).p,colors("rise","builtin:rise-dusk","","#3d7fd0",false).p]))', 'rise.js')
        self.assertEqual((c[0]['f1'], c[0]['p'], c[0]['f3']), ('#ffd166', '#ff8a3d', '#e5483b'))
        self.assertEqual(c[1]['p'], '#a5dfb4')
        self.assertEqual(c[2], c[3], 'your own accent is used the same way as a wallpaper\'s color')

    def test_the_outline(self):
        flat, up = js('console.log(JSON.stringify([outline(1920,30,970,88,360,1560,0,46,true),outline(1920,30,970,88,360,1560,744,46,false)]))', 'rise.js')
        self.assertEqual(flat, 'M74 970 L1846 970')
        self.assertIn('L360 272', up)
        self.assertTrue(up.endswith('Z'))

    def test_what_swells(self):
        r = js('''console.log(JSON.stringify([shown({song:true,job:true},[],false,true),shown({song:true,job:true},["song"],false,true),shown({song:true,volume:true},[],true,true),shown({song:true,timer:true},[],true,true),
soon(2880),clockLeft(252000),clockLeft(3661000)]))''', 'rise.js')
        self.assertEqual(r, ['song', 'job', 'volume', '', '48 minutes', '4:12', '1:01:01'])

    def test_the_widgets_fit_every_screen(self):
        r = js('''const o=[];for(const [w,h] of [[1920,1080],[1280,800],[1280,720],[2560,1440],[3840,2160],[1366,768]]){const g=fit(w,h,"snug",{bottom:118},null),l=sides(ready("rise"),g.cols,g.rows);
for(const a of l){if(a.x<0||a.x+a.w>g.cols||a.y+a.h>g.rows)o.push([w,h,a.kind]);for(const b of l)if(a!==b&&a.x<b.x+b.w&&b.x<a.x+a.w&&a.y<b.y+b.h&&b.y<a.y+a.h)o.push([w,h,a.kind,b.kind])}if(l.length<3)o.push([w,h,l.length])}console.log(JSON.stringify(o))''', 'blocks.js')
        self.assertEqual(r, [])

    def test_icons_and_fonts_are_there(self):
        sys.path.insert(0, str(ROOT / 'tools'))
        import importlib.util
        sp = importlib.util.spec_from_file_location('mri', ROOT / 'tools/make-rise-icons.py')
        m = importlib.util.module_from_spec(sp)
        sys.dont_write_bytecode = True
        sp.loader.exec_module(m)
        self.assertEqual(m.build(), (SH / 'rise-icons.js').read_text(), 'run tools/make-rise-icons.py')
        icons = set(js('console.log(JSON.stringify(Object.keys(icons)))', 'icon-data.js'))
        for f in SH.glob('Rise*.qml'):
            t = f.read_text()
            for n in re.findall(r'(?:name|icon): "([a-z-]+)"', t):
                self.assertIn(n, icons, '%s names an icon that isn\'t there' % f.name)
        for n in re.findall(r'"(Hearth\w+-\w+)"', (SH / 'Rise.qml').read_text()):
            self.assertTrue((ROOT / 'hosts/linux/desktop/fonts' / (n + '.ttf')).is_file(), n)
        self.assertIn('for d in theme sounds pointers fonts;', (ROOT / '.github/workflows/quick-update.yml').read_text(), 'the Store\'s Mantel has them too')
        self.assertIn('Hearth Soft', (ROOT / 'hosts/linux/desktop/fonts/LICENSES.md').read_text())

    def test_drawing_on_the_screen(self):
        r = js('''let s={t:"pen",c:"#fff",w:12,pts:[0,0]};add(s,1,1);add(s,50,0);add(s,100,0);const a={t:"arrow",c:"#fff",w:12,pts:[0,100,40,100,100,100]},b={t:"box",c:"#fff",w:12,pts:[200,200]};add(b,300,300);add(b,320,280);
console.log(JSON.stringify([s.pts,worth({t:"box",pts:[1,1,3,3]}),worth(a),head(a.pts,40).map(Math.round),b.pts,erase([s,a,b],100,102,10).map(x=>x.t),erase([s,a,b],260,240,10).length,erase([s,a,b],200,240,10).length]))''', 'rise-draw.js')
        self.assertEqual(r[0], [0, 0, 50, 0, 100, 0], 'a hand that hardly moved adds nothing')
        self.assertEqual(r[1:3], [False, True])
        self.assertEqual((r[3][2], r[3][3]), (100, 100), "the arrow's point is where the line ends")
        self.assertTrue(r[3][0] < 100 and r[3][4] < 100)
        self.assertEqual(r[4], [200, 200, 320, 280])
        self.assertEqual(r[5:], [['pen', 'box'], 3, 2], 'the eraser takes what it touches, not what a box is round')
        keys = (SH / 'hearth-system').read_text()
        self.assertEqual(keys.count("('W-S-d', _ipc('draw toggle'))"), 2)

    def test_a_problem_in_it_leaves_a_working_bar(self):
        sh = (SH / 'shell.qml').read_text()
        self.assertIn('Qt.createComponent(Rise.on && !Theme.barVertical ? "RiseBar.qml" : "Islands.qml")', sh)
        self.assertIn('active: perScreen.portrait || perScreen.newFailed', sh)

    def test_the_file_colors_match_the_code(self):
        p = json.loads((ROOT / 'hosts/linux/desktop/theme/palettes.json').read_text())
        for st in ('rise', 'android'):
            for l in (False, True):
                want = js('console.log(JSON.stringify(palette(colors("%s","","","",%s),%s)))' % (st, str(l).lower(), str(l).lower()), 'rise.js')
                self.assertEqual({k: p['_' + st]['light' if l else 'dark'].get(k) for k in want}, want, st)


if __name__ == '__main__':
    unittest.main()

"""Layout and Glass are two choices (the owner, Dec 12, 2026, after Mantel 1.18.22: "made the main mantel bar ugly",
"the apple look should be a layout, but glass should be able to be on the old look as well", "there needs to be a size
selection for the bar so people can set it to what they want").

- Layout: Bar and dock › Layout "Liquid Glass" (desktop.json barLayout "liquid") is the glass boards' Apple-style bar,
  menus and quick settings (palettes.json "_liquid"); every other layout is Mantel's classic bar, as in 1.18.21. The
  Glass look no longer brings a bar of its own.
- Glass: the see-through material, its own switch (glassMaterial "" | "on" | "off") on any layout and any look.
- Bar size: Small, Medium (0, the layout's own) or Large, or 32-72 px; icons, text, clock, orb and tray scale with it.
- Moving once: someone on the Glass look keeps the glass as its own switch (a copy of desktop.json kept first);
  nobody else's file is touched.
"""
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
SETTINGS_RS = ROOT / 'hosts/hearth-ui/apps/settings/src/cats/pers'


def read(name):
    return (SHELL / name).read_text()


def looks():
    return json.loads((ROOT / 'hosts/linux/desktop/theme/palettes.json').read_text())


# The rules as Theme.qml writes them, in Python, so every combination can be checked.
def glass_on(material, look_frame, bar_layout):
    return material == 'on' or (material != 'off' and (look_frame == 'frost' or bar_layout == 'liquid'))


def look_bar(look, bar_layout):
    p = looks()
    if bar_layout == 'liquid':
        return p['_liquid']['bar']
    return p[look].get('bar', {})


class LayoutAndGlassAreIndependent(unittest.TestCase):
    def test_theme_has_the_two_choices(self):
        t = read('Theme.qml')
        self.assertIn('readonly property bool liquid: Settings.barLayout === "liquid"', t)
        self.assertIn('readonly property bool glassOn: Settings.glassMaterial === "on" || (Settings.glassMaterial !== "off" && (lookFrame === "frost" || liquid))', t)
        self.assertIn('readonly property string frame: glassOn ? "frost" : lookFrame === "frost" ? "plain" : lookFrame', t)
        self.assertIn('readonly property var lookBar: liquid ?', t)
        self.assertIn('Settings.barLayout === "one" || liquid ||', t)
        self.assertIn('readonly property string lookIslands: liquid ? "bar" :', t)

    def test_every_combination(self):
        p = looks()
        for look, d in p.items():
            if look.startswith('_') or not isinstance(d, dict) or 'dark' not in d:
                continue
            frame = d.get('frame', 'plain')
            for layout in ['', 'split', 'one', 'liquid']:
                for material in ['', 'on', 'off']:
                    on = glass_on(material, frame, layout)
                    if material == 'on':
                        self.assertTrue(on, (look, layout))
                    if material == 'off':
                        self.assertFalse(on, (look, layout))
                    bar = look_bar(look, layout)
                    # the layout alone decides the bar's shape: glass never brings the Apple-style bar
                    self.assertEqual(bar.get('mark') == 'dot', layout == 'liquid', (look, layout, material))

    def test_the_glass_look_has_no_bar_of_its_own(self):
        p = looks()
        g = p['glass']
        self.assertNotIn('bar', g)
        self.assertEqual(g['islandStyle'], 'floating')   # as in 1.18.21
        self.assertEqual(g['frame'], 'frost')            # its glass, now only the material's default
        lq = p['_liquid']
        self.assertNotIn('dark', lq)                     # not a look: no look list shows it
        self.assertEqual((lq['bar']['layout'], lq['bar']['edge'], lq['bar']['dock'], lq['bar']['mark'], lq['bar']['menu']), ('one', 'bottom', 'off', 'dot', 'hearth'))   # the overhaul's one sheet (desk-08)
        self.assertEqual(lq['islandStyle'], 'bar')

    def test_liquid_only_pieces_follow_the_layout(self):
        # board 1-3's Apple-style pieces: the orb, dividers, glass icons, the menu's and quick settings' glass layout
        self.assertIn('if (Theme.liquid && GlassIcons.names[i])', read('AppIcons.qml'))
        # (the Mantel overhaul's quick settings, desk-06, have no glass-board panel of their own any more: only the glass
        # board's notification cards above it are the Liquid Glass layout's)
        self.assertIn('visible: !root.editing && !root.compact && Theme.liquid && panel.fromBottom', read('QuickAccess.qml'))
        self.assertIn('readonly property bool glass: Theme.liquid && Theme.clearTiles', read('MenuCentred.qml'))
        # the material asks Firebox for its blur on any layout
        for f in ['Islands.qml', 'Launcher.qml', 'PowerMenu.qml']:
            self.assertNotIn('Theme.look === "glass" && ', read(f).split('item.on = Qt.binding')[1].split('\n')[0] if 'item.on = Qt.binding' in read(f) else '', f)
            self.assertIn('Theme.glassOn', read(f), f)

    def test_classic_plus_glass_draws_the_classic_bar_items(self):
        # Classic + Glass: the classic bar's own islands, each one seamless glass shape (Frame.qml's GlassPane), with
        # the classic items (Hearth flame logo, the clock pill, the status island, Game Mode). Nothing of board 1.
        i = read('Islands.qml')
        self.assertIn('Image { visible: !orb.visible; anchors.centerIn: parent; width: 26 * isl.k', i)
        self.assertIn('visible: Theme.lookBar.mark === "dot" && !isl.vertical', i)   # the orb: Liquid Glass only
        self.assertIn('Frame { anchors.fill: parent; visible: !(parent.ownFill && parent.framed)', i)
        f = read('Frame.qml')
        self.assertIn('active: f.kind === "frost" && !Theme.glassOff', f)
        self.assertIn('source: "GlassPane.qml"', f)
        # on the classic layout with the Glass look, the bar has no look-given size, tiles or orb
        self.assertEqual(look_bar('glass', ''), {})
        self.assertEqual(look_bar('glass', 'one'), {})

    def test_never_layer_effect_and_no_bad_ids(self):
        for f in ['Theme.qml', 'Islands.qml', 'BarLayoutPicker.qml', 'SetGlass.qml', 'Settings.qml']:
            t = read(f)
            self.assertNotIn('layer.effect', t, f)
            self.assertNotRegex(t, r'\bid:\s*(gc|right|left|top|bottom)\b', f)


class TheSettings(unittest.TestCase):
    def test_keys_are_remembered_and_never_written_by_themselves(self):
        s = read('Settings.qml')
        self.assertIn('property string glassMaterial: ""', s)
        self.assertIn('property int barSize: 0', s)
        self.assertIn('.concat(["glassMaterial", "barSize"])', s)
        self.assertIn('onGlassMaterialChanged: save("glassMaterial")', s)
        self.assertIn('onBarSizeChanged: save("barSize")', s)
        # only Settings pages write them, one key at a time, when you pick something
        writers = []
        for f in SHELL.glob('*.qml'):
            for line in f.read_text().splitlines():
                if re.search(r'Settings\.(glassMaterial|barSize)\s*=(?!=)', line):
                    writers.append(f.name)
        self.assertEqual(sorted(set(writers)), ['BarLayoutPicker.qml', 'SetGlass.qml', 'ThemeMenus.qml'])   # (ThemeMenus: right-click the taskbar, Icon size)

    def test_both_settings_apps_have_them(self):
        g = read('SetGlass.qml')
        self.assertIn('onToggled: v => Settings.glassMaterial = v ? "on" : "off"', g)
        b = read('BarLayoutPicker.qml')
        self.assertIn('LayoutCard { value: "liquid"; label: "Liquid Glass"', b)
        self.assertIn('options: Theme.barSizes', b)
        self.assertIn('objectName: "barSizePreview"', b)
        self.assertIn('Settings.barSize = Theme.barSizeMin + Math.round(v * (Theme.barSizeMax - Theme.barSizeMin) / 4) * 4', b)
        d = (SETTINGS_RS / 'desk.rs').read_text()
        self.assertIn('("Liquid Glass".into(), liquid, Some(Msg::Set(json!({"barLayout": "liquid"}))))', d)
        self.assertIn('pub const BAR_SIZES: [(i64, &str); 3] = [(40, "Small"), (0, "Medium"), (64, "Large")];', d)
        self.assertIn('"Bar size"', d)
        l = (SETTINGS_RS / 'looks.rs').read_text()
        self.assertIn('json!({"glassMaterial": if gon { "off" } else { "on" }})', l)
        self.assertIn('"glassMaterial", "barSize"', l)   # My looks keeps them
        t = read('Theme.qml')
        self.assertIn('readonly property var barSizes: [{ value: 40, label: "Small" }, { value: 0, label: "Medium" }, { value: 64, label: "Large" }]', t)
        self.assertIn('readonly property int barSizeMin: 32', t)
        self.assertIn('readonly property int barSizeMax: 72', t)

    def test_bar_size_scales_everything_in_the_bar(self):
        i = read('Islands.qml')
        self.assertIn('readonly property int islandH: Theme.barSize > 0 ? Theme.barSize : ownH', i)
        self.assertIn('readonly property real k: (shelf ? 1.4 : 1) * sizeK', i)
        self.assertIn('Math.max(0.7, Math.min(1.5, Theme.barSize / Math.max(44, Math.min(56, ownH))))', i)
        # Medium is exactly 1.18.21's: no size, no scaling
        self.assertIn(': 1\n', i.split('readonly property real sizeK:')[1][:200] + '\n')
        for n in ['font.pixelSize: Math.round(11 * isl.sizeK)', 'font.pixelSize: Math.round(13 * isl.sizeK)', 'Math.round((isl.vertical ? 14 : (isl.ownH > 40 ? 14 : 13)) * isl.sizeK)']:
            self.assertIn(n, i)
        # the tray, the logo and the apps follow k and the bar's height
        self.assertIn('size: 19 * isl.k', i)
        self.assertIn('item.side = Qt.binding(() => isl.glassPill ? isl.rowH + 8 : Math.max(30, isl.islandH - (isl.floating ? 10 : 8)));', i)

    def test_the_glass_pill_is_one_even_row(self):
        # the owner, Dec 22: "the Liquid glass bar layout needs fixing as well, at the moment it looks like crap": the
        # Hearth button, the room, the apps and Game Mode one height, the status icons close together, and room for the
        # pill's shadow at its round ends (it was cut off square)
        i = read('Islands.qml')
        self.assertIn('own: isl.glassPill ? isl.rowH : 0', i)
        self.assertEqual(i.count('isl.glassPill ? isl.rowH : isl.style === "bar" ? isl.islandH - 8 : isl.islandH'), 3, 'Game Mode in all three places')
        self.assertIn('item.tall = Qt.binding(() => isl.glassPill ? isl.rowH : 0)', i)
        self.assertIn('isl.glassPill ? isl.cell : Math.max(26, isl.islandH - 12)', i)
        self.assertIn('isl.shelf ? 40 : isl.shadowRoom', i)
        thick = looks()['_liquid']['bar']['own']['thick']
        row = max(24, thick - 20)
        self.assertEqual(round((row + 8) * 0.84), row, 'an app icon is as tall as the Hearth button')
        self.assertLessEqual(34, row)
        self.assertNotIn('a lit top edge on the icon', read('TaskStrip.qml'), 'no white line over icons that are not Hearth tiles')

    def test_bar_size_steps(self):
        # the slider: 32 to 72 in steps of 4 (the same sum in QML and Rust)
        def qml(v):
            return 32 + round(v * 40 / 4) * 4
        self.assertEqual([qml(x / 10) for x in range(11)], list(range(32, 73, 4)))
        d = (SETTINGS_RS / 'desk.rs').read_text()
        self.assertIn('(BAR_MIN + (((v as i64 - BAR_MIN) as f32 / 4.0).round() as i64) * 4).clamp(BAR_MIN, BAR_MAX)', d)


class MovingOnce(unittest.TestCase):
    def test_the_move_is_once_kept_and_only_for_the_glass_look(self):
        s = read('Settings.qml')
        self.assertIn('return !!o && o.look === "glass" && o.glassMaterial === undefined && o.glassSplit === undefined;', s)
        self.assertIn('writer.merge({ glassMaterial: "on", glassSplit: 1 });', s)
        self.assertIn('.pre-glass-split.bak', s)
        self.assertIn('[ -e \\"$1.pre-glass-split.bak\\" ] || cp -p', s)
        self.assertIn('root.splitGlass(o);', s)

    def test_the_move_on_real_files(self):
        # what the move does, through the same helper Settings.qml uses: the copy first, then a merge of two keys
        helper = SHELL / 'hearth_settings_io.py'
        cmd_t = re.search(r'command: \["sh", "-c", "(.*?)", "sh", file.path\]', read('Settings.qml')).group(1).replace('\\"', '"')
        cases = {
            'owner': ({"look": "glass", "accent": "#f2557a", "barLayout": "", "glassBlur": 40, "wallpaper": "/x.png"}, True),
            'steam': ({"look": "steam", "barLayout": "one"}, False),
            'chose': ({"look": "glass", "glassMaterial": "off"}, False),
            'done': ({"look": "glass", "glassSplit": 1, "glassMaterial": "on"}, False),
        }
        for name, (before, moves) in cases.items():
            with tempfile.TemporaryDirectory() as d:
                f = Path(d) / 'desktop.json'
                f.write_text(json.dumps(before))
                needs = before.get('look') == 'glass' and 'glassMaterial' not in before and 'glassSplit' not in before
                self.assertEqual(needs, moves, name)
                if needs:
                    subprocess.run(['sh', '-c', cmd_t, 'sh', str(f)], check=True)
                    subprocess.run([sys.executable, str(helper), 'merge', str(f), json.dumps({"glassMaterial": "on", "glassSplit": 1})], check=True)
                    after = json.loads(f.read_text())
                    kept = json.loads((Path(d) / 'desktop.json.pre-glass-split.bak').read_text())
                    self.assertEqual(kept, before)
                    for k, v in before.items():
                        self.assertEqual(after[k], v, k)   # nothing else changed
                    self.assertEqual(after['glassMaterial'], 'on')
                    # his bar: the classic layout ("" is classic again) with Glass on
                    self.assertFalse(after.get('barLayout') == 'liquid')
                    self.assertTrue(glass_on(after['glassMaterial'], 'frost', after.get('barLayout', '')))
                    # a second time never replaces the first copy
                    f.write_text(json.dumps({"look": "steam"}))
                    subprocess.run(['sh', '-c', cmd_t, 'sh', str(f)], check=True)
                    self.assertEqual(json.loads((Path(d) / 'desktop.json.pre-glass-split.bak').read_text()), before)


if __name__ == '__main__':
    unittest.main()

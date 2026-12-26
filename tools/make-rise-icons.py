#!/usr/bin/env python3
"""hosts/linux/desktop/shell/rise-icons.js: Hearth's own app icons (branding/icons/apps) with the fire's three colors left
open ({1} bright, {2} middle, {3} deep), so the new Hearth look tints them with the wallpaper. Everything the icons share
(tile, rim) is kept once. Run after branding/icons/make-icons.py; test_rise.py fails when they differ."""
import json
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[1]
OUT = ROOT / 'hosts/linux/desktop/shell/rise-icons.js'


def build():
    icons, defs = {}, None
    for f in sorted((ROOT / 'branding/icons/apps').glob('*.svg')):
        t = re.sub(r'<!--.*?-->', '', f.read_text(), flags=re.S)
        t = re.sub(r'\s*\n\s*', '', t)
        for a, b in (('#ffd166', '{1}'), ('#ff8a3d', '{2}'), ('#e5483b', '{3}')):
            t = t.replace(a, b)
        body = re.sub(r'^<svg[^>]*>|</svg>$', '', t)
        d = re.match(r'<defs>.*?</defs>', body)
        if defs is None and f.stem == 'hearth-files':
            defs = d.group(0)
        icons[f.stem] = body
    for k, v in icons.items():
        if v.startswith(defs):
            icons[k] = '@' + v[len(defs):]
    return ('.pragma library\n// Made by tools/make-rise-icons.py from branding/icons/apps: {1} {2} {3} are the fire\'s colors, @ is DEFS.\n'
            'var DEFS = %s;\nvar icons = %s;\n' % (json.dumps(defs), json.dumps(icons, indent=0)) +
            '''var ALSO = { "system-file-manager": "hearth-files", "web-browser": "hearth-browser", "applications-internet": "hearth-browser", "applications-games": "hearth-gamestore", "system-software-install": "hearth-apps",
             "preferences-system": "hearth-settings", "accessories-text-editor": "hearth-notes", "multimedia-audio-player": "hearth-player", "applications-graphics": "hearth-paint", "image-x-generic": "hearth-photos",
             "x-office-calendar": "hearth-calendar", "drive-harddisk": "hearth-disks", "utilities-terminal": "hearth-terminal", "accessories-calculator": "hearth-calculator", "hearth-store": "hearth-apps" };
function url(name, c) {
    var b = icons[name] || icons[ALSO[name]];
    if (!b) return "";
    b = (b.charAt(0) === "@" ? DEFS + b.slice(1) : b).split("{1}").join(c.f1).split("{2}").join(c.p).split("{3}").join(c.f3);
    return "data:image/svg+xml;utf8," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="20 20 472 474" width="128" height="128">' + b + "</svg>");
}
''')


if __name__ == '__main__':
    OUT.write_text(build())
    print(OUT, OUT.stat().st_size)

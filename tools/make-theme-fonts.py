#!/usr/bin/env python3
"""The type of the new Hearth look and the Android style, as plain fonts (hosts/linux/desktop/fonts), so Mantel and
Hearth's apps draw them the same everywhere: one file per width and weight cut from the variable fonts.
  Anybody (Tyler Finck, OFL) and Figtree (Erik Kennedy, OFL): the site's type. Google Sans Flex (Google, OFL).
The OFL asks a changed font to have its own name, so they're "Hearth Wide", "Hearth Sans" and so on; LICENSES.md credits
them. Run by hand when a cut changes: python3 tools/make-theme-fonts.py <folder with anybody, figtree, gsf .woff2>"""
import pathlib
import sys

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

OUT = pathlib.Path(__file__).resolve().parents[1] / 'hosts/linux/desktop/fonts'
LETTERS = ''.join(sorted(set('MondayTuesdayWednesdayThursdayFridaySaturdaySunday')))
CUTS = [
    # family, weight, source, axes, text ('' = everything the source has)
    ('Hearth Sans', 400, 'figtree', {'wght': 400}, ''), ('Hearth Sans', 500, 'figtree', {'wght': 500}, ''),
    ('Hearth Sans', 600, 'figtree', {'wght': 650}, ''), ('Hearth Sans', 700, 'figtree', {'wght': 750}, ''),
    ('Hearth Wide', 700, 'anybody', {'wght': 750, 'wdth': 128}, ''),
    ('Hearth Digits', 700, 'anybody', {'wght': 800, 'wdth': 112}, ''),
    ('Hearth Soft', 400, 'gsf', {'wght': 400}, 'latin'), ('Hearth Soft', 500, 'gsf', {'wght': 500}, 'latin'),
    ('Hearth Soft', 600, 'gsf', {'wght': 650}, 'latin'), ('Hearth Soft', 700, 'gsf', {'wght': 750}, 'latin'),
    ('Hearth Soft Wide', 700, 'gsf', {'wght': 780, 'wdth': 118}, 'latin'),
    ('Hearth Soft Digits', 700, 'gsf', {'wght': 900, 'wdth': 92}, 'latin'),
    ('Hearth Soft Day A', 700, 'gsf', {'wght': 1000, 'wdth': 130}, LETTERS), ('Hearth Soft Day B', 700, 'gsf', {'wght': 800, 'wdth': 112}, LETTERS),
    ('Hearth Soft Day C', 700, 'gsf', {'wght': 480, 'wdth': 100}, LETTERS), ('Hearth Soft Day D', 700, 'gsf', {'wght': 220, 'wdth': 92}, LETTERS),
]


def cut(src, family, weight, name, axes, text):
    f = TTFont(src / (name + '.woff2'))
    have = {a.axisTag: a.defaultValue for a in f['fvar'].axes}
    want = dict(have, **{k: v for k, v in axes.items() if k in have})
    if 'ROND' in have:
        want['ROND'] = 100
    f = instancer.instantiateVariableFont(f, want, inplace=True)
    if text:
        o = subset.Options(layout_features=['kern', 'liga', 'mark', 'ccmp', 'tnum'], name_IDs=['*'], notdef_outline=True)
        s = subset.Subsetter(o)
        s.populate(unicodes=[ord(c) for c in text] if text != 'latin' else list(range(0x20, 0x250)) + list(range(0x2010, 0x2040)) + [0x20ac, 0x2122, 0x2190, 0x2191, 0x2192, 0x2193, 0x2212, 0xb0])
        s.subset(f)
    bold = weight >= 700
    style = 'Bold' if bold else 'Regular' if weight == 400 else 'Medium' if weight == 500 else 'SemiBold'
    n = f['name']
    rights = [r.toUnicode() for r in n.names if r.nameID == 0][:1]
    n.names = []
    ps = family.replace(' ', '') + '-' + style
    ribbi = style in ('Regular', 'Bold')
    for i, v in ((0, (rights or [''])[0]), (1, family if ribbi else family + ' ' + style), (2, style if ribbi else 'Regular'), (3, ps), (4, family + ' ' + style), (5, 'Version 1.0'), (6, ps),
                 (13, 'SIL Open Font License 1.1'), (14, 'https://openfontlicense.org')) + (() if ribbi else ((16, family), (17, style))):
        n.setName(v, i, 3, 1, 0x409)
    f['OS/2'].usWeightClass = weight
    f['OS/2'].usWidthClass = 5
    f['OS/2'].fsSelection = f['OS/2'].fsSelection & ~0x61 | (0x20 if bold else 0x40)
    f['head'].macStyle = 1 if bold else 0
    if 'STAT' in f:
        del f['STAT']
    f.flavor = None
    OUT.mkdir(parents=True, exist_ok=True)
    f.save(OUT / (ps + '.ttf'))


if __name__ == '__main__':
    for c in CUTS:
        cut(pathlib.Path(sys.argv[1]), *c)
        print(c[0], c[1])

#!/usr/bin/env python3
"""Mantel's line icons (hosts/linux/desktop/shell/icons/*-light.svg) for Hearth's Rust apps: each as straight pieces on
its 24 grid, so an app draws the very same picture without an SVG reader. Writes hosts/hearth-ui/src/line_icons.rs.
  python3 tools/make-line-icons-rs.py [--check]"""
import math
import pathlib
import re
import sys
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parents[1]
SRC = ROOT / 'hosts/linux/desktop/shell/icons'
OUT = ROOT / 'hosts/hearth-ui/src/line_icons.rs'
NUM = re.compile(r'[-+]?(?:\d*\.\d+|\d+\.?)(?:e[-+]?\d+)?')
EXTRA = {   # pictures theme-icons.js draws besides them
    'cube': '<path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z"/><path d="M4 7.5l8 4.5 8-4.5M12 12v9"/>',
    'tag': '<path d="M4 4.5h7.2L20 13.3 13.3 20 4 10.7z"/><circle cx="8.3" cy="8.5" r="1.3"/>',
    'prompt': '<path d="M5 7l5 5-5 5"/><path d="M12.5 17H19"/>',
    'x': '<path d="M6 6l12 12M18 6L6 18"/>',
    'up': '<path d="M12 20V5M6 11l6-6 6 6"/>',
    'left': '<path d="M20 12H5M11 6l-6 6 6 6"/>',
    'right': '<path d="M4 12h15M13 6l6 6-6 6"/>',
    'rows': '<path d="M9 6.5h11M9 12h11M9 17.5h11M4.5 6.5h.01M4.5 12h.01M4.5 17.5h.01"/>',
}


def arc(p, rx, ry, rot, large, sweep, q):
    if p == q or not rx or not ry:
        return [q]
    f = math.radians(rot)
    c, s = math.cos(f), math.sin(f)
    dx, dy = (p[0] - q[0]) / 2, (p[1] - q[1]) / 2
    x, y = c * dx + s * dy, -s * dx + c * dy
    k = x * x / rx ** 2 + y * y / ry ** 2
    if k > 1:
        rx, ry = rx * math.sqrt(k), ry * math.sqrt(k)
    n = max(0, rx * rx * ry * ry - rx * rx * y * y - ry * ry * x * x)
    m = math.sqrt(n / (rx * rx * y * y + ry * ry * x * x)) * (-1 if large == sweep else 1)
    ux, uy = m * rx * y / ry, -m * ry * x / rx
    cx, cy = c * ux - s * uy + (p[0] + q[0]) / 2, s * ux + c * uy + (p[1] + q[1]) / 2
    a = math.atan2((y - uy) / ry, (x - ux) / rx)
    d = math.atan2((-y - uy) / ry, (-x - ux) / rx) - a
    if sweep and d < 0:
        d += 2 * math.pi
    if not sweep and d > 0:
        d -= 2 * math.pi
    steps = max(2, round(abs(d) / (math.pi / 8)))
    at = [a + d * i / steps for i in range(1, steps + 1)]
    return [(cx + c * rx * math.cos(t) - s * ry * math.sin(t), cy + s * rx * math.cos(t) + c * ry * math.sin(t)) for t in at]


def path(raw):
    lines, cur, start, cmd, last, pos = [], (0, 0), (0, 0), '', None, 0

    def skip():
        nonlocal pos
        while pos < len(raw) and raw[pos] in ' ,\t\n':
            pos += 1

    def num():
        nonlocal pos
        skip()
        m = NUM.match(raw, pos)
        pos = m.end()
        return float(m.group())

    def flag():     # an arc's flags may be written against the next number ("0 01.5")
        nonlocal pos
        skip()
        pos += 1
        return raw[pos - 1] == '1'

    while True:
        skip()
        if pos >= len(raw):
            return lines
        if raw[pos].isalpha():
            cmd = raw[pos]
            pos += 1
        u, o = cmd.upper(), cur if cmd.islower() else (0, 0)
        if u == 'Z':
            lines[-1].append(start)
            cur, last = start, None
            continue
        if u == 'M':
            cur = start = (o[0] + num(), o[1] + num())
            lines.append([cur])
            cmd, last = 'l' if cmd == 'm' else 'L', None
            continue
        if lines[-1][-1] != cur or (len(lines[-1]) > 2 and lines[-1][0] == cur and raw[pos - 2:pos - 1] in 'zZ'):
            lines.append([cur])
        if u in 'CSQ':
            a = [(o[0] + num(), o[1] + num()) for _ in range(3 if u == 'C' else 2)]
            if u == 'S':
                a.insert(0, (2 * cur[0] - last[0], 2 * cur[1] - last[1]) if last else cur)
            p = [cur] + a
            for k in range(1, 9):
                q = p
                while len(q) > 1:
                    q = [(x[0] + (y[0] - x[0]) * k / 8, x[1] + (y[1] - x[1]) * k / 8) for x, y in zip(q, q[1:])]
                lines[-1].append(q[0])
            last, cur = p[-2], p[-1]
            continue
        if u == 'L':
            to = [(o[0] + num(), o[1] + num())]
        elif u == 'H':
            to = [(o[0] + num(), cur[1])]
        elif u == 'V':
            to = [(cur[0], o[1] + num())]
        elif u == 'A':
            rx, ry, rot, large, sweep = num(), num(), num(), flag(), flag()
            to = arc(cur, rx, ry, rot, large, sweep, (o[0] + num(), o[1] + num()))
        else:
            raise SystemExit('a path uses ' + cmd)
        lines[-1] += to
        cur, last = to[-1], None


def shapes(el, fill, out):
    def g(k):
        return float(el.get(k, 0))
    if el.get('fill'):
        fill = el.get('fill') != 'none'
    tag, got = el.tag.split('}')[-1], []
    if tag == 'path':
        got = path(el.get('d'))
    elif tag in ('circle', 'ellipse'):
        rx, ry = (g('r'), g('r')) if tag == 'circle' else (g('rx'), g('ry'))
        got = [[(g('cx') + rx * math.cos(2 * math.pi * i / 24), g('cy') + ry * math.sin(2 * math.pi * i / 24)) for i in range(25)]]
    elif tag == 'rect':
        x, y, w, h, r = g('x'), g('y'), g('width'), g('height'), g('rx')
        a = 'A%f %f 0 0 1 ' % (r, r)
        got = path('M%f %fH%f%s%f %fV%f%s%f %fH%f%s%f %fV%f%s%f %fZ' % (x + r, y, x + w - r, a, x + w, y + r, y + h - r, a, x + w - r, y + h, x + r, a, x, y + h - r, y + r, a, x + r, y)) \
            if r else [[(x, y), (x + w, y), (x + w, y + h), (x, y + h), (x, y)]]
    elif tag == 'line':
        got = [[(g('x1'), g('y1')), (g('x2'), g('y2'))]]
    elif tag in ('polyline', 'polygon'):
        n = [float(v) for v in NUM.findall(el.get('points'))]
        got = [list(zip(n[::2], n[1::2]))]
        if tag == 'polygon':
            got[0].append(got[0][0])
    elif tag not in ('svg', 'g'):
        raise SystemExit('an icon uses <%s>' % tag)
    out += [(fill, p) for p in got]
    for c in el:
        shapes(c, fill, out)


def n(v):
    s = ('%.2f' % v).rstrip('0')
    return ('0.0' if s in ('-0.', '0.') else s + '0' if s.endswith('.') else s)


def main():
    src = {f.name[:-len('-light.svg')]: f.read_text() for f in sorted(SRC.glob('*-light.svg'))}
    src.update({k: '<svg fill="none">%s</svg>' % v for k, v in EXTRA.items()})
    t = ['//! Made by tools/make-line-icons-rs.py from hosts/linux/desktop/shell/icons: do not edit by hand.', '//! Each icon: its pieces on a 24 grid, filled or drawn as a line.', '',
         "pub type Piece = (bool, &'static [(f32, f32)]);", '', '#[rustfmt::skip]', 'pub const ICONS: &[(&str, &[Piece])] = &[']
    for k in sorted(src):
        out = []
        shapes(ET.fromstring(src[k]), False, out)
        t.append('    ("%s", &[%s]),' % (k, ', '.join('(%s, &[%s])' % (str(f).lower(), ', '.join('(%s, %s)' % (n(x), n(y)) for x, y in p)) for f, p in out)))
    text = '\n'.join(t + ['];', ''])
    if '--check' in sys.argv:
        sys.exit(0 if OUT.is_file() and OUT.read_text() == text else 'hosts/hearth-ui/src/line_icons.rs is older than the icons: run tools/make-line-icons-rs.py')
    OUT.write_text(text)
    print(len(src), 'icons,', len(text), 'bytes')


if __name__ == '__main__':
    main()

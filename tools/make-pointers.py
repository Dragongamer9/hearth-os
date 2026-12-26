#!/usr/bin/env python3
"""Hearth's own mouse pointers for the whole themes (Settings › Personalization › Themes): "Hearth-Light" (white, a thin
dark edge, crisp corners: the Windows 11 style) and "Hearth-Dark" (black, a white edge, soft corners: the Mac style).
Drawn here from plain shapes, nothing taken from anyone's pointer files, so they carry Hearth OS's licence (GPL-3.0).

  python3 tools/make-pointers.py        writes hosts/linux/desktop/pointers/<name>/{index.theme,cursors/*}

Each is an Xcursor file (what Wayland and X11 apps read) in four sizes. The other names apps ask for are listed in
`names` (JSON): hearth-lookset puts the set in ~/.local/share/icons and links them there. Needs cairocffi.
"""
import json
import math
import os
import struct
import sys

import cairocffi as cairo

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'hosts', 'linux', 'desktop', 'pointers')
SIZES = (24, 32, 48, 64)
SETS = {'Hearth-Light': dict(fill=(1, 1, 1), edge=(0.08, 0.08, 0.1), soft=0.0, line=1.3),
        'Hearth-Dark': dict(fill=(0.04, 0.04, 0.05), edge=(1, 1, 1), soft=1.0, line=1.7)}
# every picture on a 24 grid; hot: the point that clicks
ARROW = [(4, 2), (4, 18.6), (8.1, 14.8), (10.9, 21.2), (13.7, 20), (10.9, 13.8), (16.4, 13.8)]


def poly(c, pts, move=(0, 0), turn=0, about=(12, 12)):
    c.save()
    c.translate(*about)
    c.rotate(math.radians(turn))
    c.translate(-about[0] + move[0], -about[1] + move[1])
    for i, p in enumerate(pts):
        (c.move_to if i == 0 else c.line_to)(*p)
    c.close_path()
    c.restore()


def double(turn):
    """An arrow at both ends, TURN degrees from left-right."""
    pts = [(2, 12), (7, 7), (7, 10.6), (17, 10.6), (17, 7), (22, 12), (17, 17), (17, 13.4), (7, 13.4), (7, 17)]
    return lambda c: poly(c, pts, turn=turn)


def cross(c, arm, half):
    a, h = arm, half
    poly(c, [(12 - h, 12 - a), (12 + h, 12 - a), (12 + h, 12 - h), (12 + a, 12 - h), (12 + a, 12 + h), (12 + h, 12 + h), (12 + h, 12 + a),
             (12 - h, 12 + a), (12 - h, 12 + h), (12 - a, 12 + h), (12 - a, 12 - h), (12 - h, 12 - h)])


def move_(c):
    a, h, w = 10, 1.3, 3.6
    pts = []
    for q in range(4):
        r = math.radians(90 * q)
        for x, y in ((-h, -h), (-h, -a + w), (-w, -a + w), (0, -a), (w, -a + w), (h, -a + w)):
            pts.append((12 + x * math.cos(r) - y * math.sin(r), 12 + x * math.sin(r) + y * math.cos(r)))
    poly(c, pts)


def ibeam(c):
    poly(c, [(8, 3), (11, 3), (12, 4), (13, 3), (16, 3), (16, 4.8), (13, 4.8), (13, 19.2), (16, 19.2), (16, 21), (13, 21), (12, 20), (11, 21), (8, 21), (8, 19.2),
             (11, 19.2), (11, 4.8), (8, 4.8)])


def hand(c):
    """A pointing hand: one finger up, the rest folded."""
    c.new_sub_path()
    c.move_to(9, 13.5)
    c.line_to(9, 4.2)
    c.arc(10.6, 4.2, 1.6, math.pi, 0)
    c.line_to(12.2, 9.6)
    for x in (13.8, 16.6, 19.2):
        c.arc(x, 10.9 + (x - 13.8) * 0.14, 1.4, math.pi * 1.1, 0)
    c.line_to(20.6, 16)
    c.curve_to(20.6, 20, 18, 22, 14.6, 22)
    c.curve_to(11.4, 22, 10, 20.6, 8.6, 18.6)
    c.line_to(5, 13.6)
    c.curve_to(4.2, 12.2, 6, 10.8, 7.2, 12)
    c.close_path()


def ring(c, r=8.6, w=2.6, frm=0.0, to=2 * math.pi, at=(12, 12)):
    c.new_sub_path()
    c.arc(at[0], at[1], r, frm, to)
    c.arc_negative(at[0], at[1], r - w, to, frm)
    c.close_path()


def no(c):
    ring(c)
    poly(c, [(5.4, 10.8), (18.6, 10.8), (18.6, 13.2), (5.4, 13.2)], turn=45)


def progress(c):
    poly(c, ARROW)
    ring(c, 4.4, 1.8, -math.pi / 2, math.pi * 0.95, (18.6, 7))


PICS = {
    'default': (lambda c: poly(c, ARROW), (4, 2)),
    'text': (ibeam, (12, 12)),
    'pointer': (hand, (10.6, 3)),
    'crosshair': (lambda c: cross(c, 10, 0.9), (12, 12)),
    'move': (move_, (12, 12)),
    'ew-resize': (double(0), (12, 12)),
    'ns-resize': (double(90), (12, 12)),
    'nwse-resize': (double(45), (12, 12)),
    'nesw-resize': (double(-45), (12, 12)),
    'not-allowed': (no, (12, 12)),
    'wait': (lambda c: ring(c, 8.6, 3, -math.pi / 2, math.pi * 1.05), (12, 12)),
    'progress': (progress, (4, 2)),
}
# the other names apps and older toolkits ask for
NAMES = {
    'default': ['left_ptr', 'arrow', 'top_left_arrow', 'context-menu', 'help', 'question_arrow', 'left_ptr_help', 'whats_this', 'copy', 'alias', 'dnd-copy', 'dnd-link', 'link', 'zoom-in', 'zoom-out'],
    'text': ['xterm', 'ibeam', 'vertical-text'],
    'pointer': ['hand1', 'hand2', 'pointing_hand', 'hand', 'grab', 'openhand', 'grabbing', 'closedhand', 'dnd-none'],
    'crosshair': ['cross', 'tcross', 'cell', 'plus', 'cross_reverse', 'diamond_cross'],
    'move': ['fleur', 'all-scroll', 'size_all', 'dnd-move'],
    'ew-resize': ['e-resize', 'w-resize', 'col-resize', 'sb_h_double_arrow', 'h_double_arrow', 'size_hor', 'split_h', 'left_side', 'right_side'],
    'ns-resize': ['n-resize', 's-resize', 'row-resize', 'sb_v_double_arrow', 'v_double_arrow', 'size_ver', 'split_v', 'top_side', 'bottom_side'],
    'nwse-resize': ['nw-resize', 'se-resize', 'size_fdiag', 'top_left_corner', 'bottom_right_corner', 'bd_double_arrow'],
    'nesw-resize': ['ne-resize', 'sw-resize', 'size_bdiag', 'top_right_corner', 'bottom_left_corner', 'fd_double_arrow'],
    'not-allowed': ['no-drop', 'forbidden', 'crossed_circle', 'circle', 'dnd-no-drop'],
    'wait': ['watch'],
    'progress': ['left_ptr_watch', 'half-busy'],
}


def draw(name, size, st):
    pic, hot = PICS[name]
    s = cairo.ImageSurface(cairo.FORMAT_ARGB32, size, size)
    c = cairo.Context(s)
    k = size / 24.0
    c.scale(k, k)
    c.set_line_join(cairo.LINE_JOIN_ROUND if st['soft'] else cairo.LINE_JOIN_MITER)
    pic(c)
    path = c.copy_path()
    # a soft shadow, the edge round it, then the shape
    c.new_path()
    c.translate(0.5, 0.8)
    c.append_path(path)
    c.set_source_rgba(0, 0, 0, 0.18)
    c.set_line_width(st['line'] * 2)
    c.stroke()
    c.translate(-0.5, -0.8)
    c.append_path(path)
    c.set_source_rgb(*st['edge'])
    c.set_line_width(st['line'] * 2)
    c.stroke_preserve()
    c.set_source_rgb(*st['fill'])
    c.fill()
    s.flush()
    stride = s.get_stride()
    raw = bytes(s.get_data())
    return b''.join(raw[y * stride:y * stride + size * 4] for y in range(size)), int(hot[0] * k), int(hot[1] * k)


def xcursor(name, st):
    """The Xcursor file format: a header, a table of contents, one image per size (ARGB, little endian)."""
    toc, body, at = [], [], 16 + 12 * len(SIZES)
    for size in SIZES:
        px, hx, hy = draw(name, size, st)
        chunk = struct.pack('<9I', 36, 0xfffd0002, size, 1, size, size, hx, hy, 0) + px
        toc.append(struct.pack('<3I', 0xfffd0002, size, at))
        body.append(chunk)
        at += len(chunk)
    return b'Xcur' + struct.pack('<3I', 16, 0x10000, len(SIZES)) + b''.join(toc) + b''.join(body)


def main():
    for theme, st in SETS.items():
        d = os.path.join(OUT, theme, 'cursors')
        os.makedirs(d, exist_ok=True)
        for name in PICS:
            with open(os.path.join(d, name), 'wb') as f:
                f.write(xcursor(name, st))
        with open(os.path.join(OUT, theme, 'index.theme'), 'w') as f:
            f.write('[Icon Theme]\nName=%s\nComment=Hearth OS (GPL-3.0), made by tools/make-pointers.py\n' % theme.replace('-', ' '))
    with open(os.path.join(OUT, 'names.json'), 'w') as f:
        json.dump(NAMES, f, indent=1)
        f.write('\n')
    if len(sys.argv) > 1:   # a sheet to look at
        sheet = cairo.ImageSurface(cairo.FORMAT_ARGB32, 80 * len(PICS), 170)
        c = cairo.Context(sheet)
        c.set_source_rgb(0.55, 0.6, 0.66)
        c.paint()
        for y, st in enumerate(SETS.values()):
            for x, n in enumerate(PICS):
                px, _, _ = draw(n, 64, st)
                im = cairo.ImageSurface.create_for_data(bytearray(px), cairo.FORMAT_ARGB32, 64, 64)
                c.set_source_surface(im, 8 + x * 80, 10 + y * 80)
                c.paint()
        sheet.write_to_png(sys.argv[1])


if __name__ == '__main__':
    main()

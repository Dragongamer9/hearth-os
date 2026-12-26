#!/usr/bin/env python3
"""Draws the wallpapers of the two older-PC themes in the Hearth Store (hosts/hearth-layout/themes/store): green hills
under a blue sky, and light over deep blue glass. Hearth's own drawings, in the flat style of its cabins; made again with
`python3 tools/make-retro-wallpapers.py [FOLDER]` (needs Pillow)."""
import math
import pathlib
import sys

from PIL import Image, ImageDraw, ImageFilter

OUT = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else pathlib.Path(__file__).resolve().parents[1] / 'hosts/linux/desktop/shell/images/wallpapers'
W, H, K = 1920, 1080, 2


def mix(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def sky(stops):
    im = Image.new('RGB', (W * K, H * K))
    d = ImageDraw.Draw(im)
    for y in range(H * K):
        t = y / (H * K)
        for (p, a), (q, b) in zip(stops, stops[1:]):
            if p <= t <= q:
                d.line([(0, y), (W * K, y)], fill=mix(a, b, (t - p) / (q - p)))
                break
    return im


def hill(d, base, waves, color):
    pts = [(x, base * H * K + sum(a * H * K * math.sin(x / (W * K) * math.pi * f + o) for a, f, o in waves)) for x in range(0, W * K + 8, 8)]
    d.polygon(pts + [(W * K, H * K), (0, H * K)], fill=color)


def cloud(d, x, y, s, color):
    for dx, dy, r in ((0, 0, 40), (45, -22, 52), (105, -30, 62), (165, -10, 48), (210, 6, 34)):
        d.ellipse([(x + (dx - r) * s) * K, (y + (dy - r) * s) * K, (x + (dx + r) * s) * K, (y + (dy + r) * s) * K], fill=color)
    d.rounded_rectangle([(x - 40 * s) * K, y * K, (x + 244 * s) * K, (y + 40 * s) * K], radius=20 * s * K, fill=color)


def hills():
    im = sky([(0, (62, 124, 214)), (.55, (150, 200, 244)), (1, (214, 236, 250))])
    d = ImageDraw.Draw(im)
    for x, y, s, c in ((230, 250, 1.1, (236, 245, 253)), (1240, 190, 1.4, (244, 250, 255)), (820, 400, .7, (226, 240, 252))):
        cloud(d, x, y, s, c)
    hill(d, .66, ((.05, 2.2, .4), (.02, 5, 1)), (122, 184, 98))
    hill(d, .74, ((.07, 1.6, 2.6), (.015, 4, 0)), (92, 164, 72))
    hill(d, .86, ((.05, 1.9, .9),), (68, 140, 56))
    return im


def glass():
    im = sky([(0, (8, 32, 62)), (.6, (14, 82, 120)), (1, (24, 132, 142))])
    for off, amp, width, color, blur in ((.36, .10, .16, (70, 200, 190), 60), (.50, .13, .10, (120, 220, 150), 45), (.62, .09, .07, (170, 226, 246), 30)):
        mask = Image.new('L', (W, H))
        m = ImageDraw.Draw(mask)
        top = [(x, H * (off + amp * math.sin(x / W * 3.6 + off * 9))) for x in range(0, W + 6, 6)]
        low = [(x, y + H * width * math.sin(math.pi * x / W) ** .7) for x, y in top]
        m.polygon(top + low[::-1], fill=150)
        im.paste(Image.new('RGB', im.size, color), (0, 0), mask.filter(ImageFilter.GaussianBlur(blur)).resize(im.size))
    return im


if __name__ == '__main__':
    for name, f in (('hills', hills), ('glass', glass)):
        f().resize((W, H), Image.LANCZOS).save(OUT / (name + '.jpg'), quality=84, optimize=True)

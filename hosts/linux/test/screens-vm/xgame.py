"""A plain X11 program that sizes itself to the primary screen, as games do: the primary's size, or without one the first
screen's.   xgame.py [SECONDS OPEN] [SECONDS TO WAIT BEFORE IT LOOKS]   prints "WxH primary NAME", or "WxH no primary"."""
import sys
import time

from Xlib import X, display

d = display.Display()
if len(sys.argv) > 2:
    time.sleep(float(sys.argv[2]))
s = d.screen()
ms = s.root.xrandr_get_monitors().monitors
m = next((m for m in ms if m.primary), None)
u = m or ms[0]
w = s.root.create_window(u.x, u.y, u.width_in_pixels, u.height_in_pixels, 0, s.root_depth, X.InputOutput, background_pixel=0x336699)
w.set_wm_name('A game')
w.map()
d.sync()
print('%dx%d %s' % (u.width_in_pixels, u.height_in_pixels, 'primary ' + d.get_atom_name(m.name) if m else 'no primary'), flush=True)
time.sleep(float(sys.argv[1]) if len(sys.argv) > 1 else 0)

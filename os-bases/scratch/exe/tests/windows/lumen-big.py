"""The same desktop at 150 % and in its light look: how Windows programs fit in. lumen-big.py RUNNER FOLDER OUT"""
import time

from lumen_desk import check, end, env, home, one, runner, said, shot, start, until, windows, x

S = 1.5
at = lambda w, dx, dy: (int((w["rect"][0] + dx) * S), int((w["rect"][1] + dy) * S))
files = start("files", "brackhorn-files", f"{home}/Documents")
check("Files is there", one("files"))
p = start("sketcher-big", runner, "sketcher.exe")
s = one("windows.sketcher")
check("Sketcher is there", s, windows())
if s:
    time.sleep(1)
    shot("lumen-big-sketcher")
    x("mousemove", *at(s, 30, 54), "click", 1)
    time.sleep(0.6)
    shot("lumen-big-menu")
    x("key", "Escape", "key", "Escape")
    time.sleep(0.3)
    # the mouse is where it's seen to be: the box beside the line width, and the line of the menu
    x("key", "alt+d")
    time.sleep(0.4)
    x("key", "s")
    d = one("windows.sketcher", "Drawing settings", 6)
    check("its dialog is there", d, windows())
    time.sleep(0.5)
    shot("lumen-big-dialog")
    x("key", "Escape")
    check("and ends", until(lambda: "ended 2" in said("sketcher-big"), 4), said("sketcher-big")[-200:])
    b = s["rect"]
    x("mousemove", *at(s, b[2] / 2, b[3] / 2), "click", 1)
    check("a click arrives", until(lambda: "press" in said("sketcher-big"), 3), said("sketcher-big")[-300:])
    print("window", b, "said", [l for l in said("sketcher-big").splitlines() if l.startswith(("press", "size"))])
p.kill()
g = start("putty-big", runner, "real/putty.exe")
t = one("windows.putty", "PuTTY Configuration")
check("PuTTY's settings are there", t, windows())
time.sleep(1)
shot("lumen-big-putty")
g.kill()
end(files)

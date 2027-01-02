"""The desktop at 150 % and in its light look: how Windows programs fit in. lumen-big.py RUNNER FOLDER OUT"""
import os, re, subprocess, time

from lumen_real import check, click, end, env, key, out, runner, said, shot, start, to, until, windows

S = 1.5
home = os.environ["HOME"]
there = lambda app, title="": until(lambda: next((w for w in windows(app) if title in w["title"]), None), 15)
subprocess.run(["grim", f"{out}/big-first.png"], env=env)
size = subprocess.run(["identify", "-format", "%w %h", f"{out}/big-first.png"], capture_output=True, text=True).stdout
check("the screen is 1920 x 1080", size == "1920 1080", size)
files = start("big-files", "brackhorn-files", f"{home}/Documents")
f = there("files")
check("Files is there", f)
p = start("big-sketcher", runner, "sketcher.exe")
s = there("windows.sketcher")
check("Sketcher is there", s, said("big-sketcher"))
if s:
    time.sleep(1)
    shot("lumen-big-sketcher")
    x, y, w, h = s["rect"]
    got = [tuple(map(int, m)) for m in re.findall(r"size (\d+) (\d+)", said("big-sketcher"))][-1:]
    # (in dots of the screen, half as many again as the desktop counts: or else nothing here is at 150 %)
    check("it counts in the screen's own dots", got and abs(got[0][0] - w * S) <= 3, (got, s["rect"]))
    to(x + w / 2, y + h / 2)
    click()
    press = until(lambda: re.findall(r"press (\d+) (\d+)", said("big-sketcher"))[-1:], 3)
    check("a click arrives where it is", press and abs(int(press[0][0]) - w * S / 2) <= 4, (press, s["rect"]))
    print("window", s["rect"], "said", got, press)
    to(x + 24, y + 38 + 16)
    click()
    time.sleep(0.6)
    shot("lumen-big-menu")
    n = said("big-sketcher").count("answer")
    to(x + 60, y + 38 + 32 + 20)
    click()                                                     # the first line: New, which asks
    q = until(lambda: next((w for w in windows("windows.sketcher") if w["title"] == "Sketcher"), None), 5)
    check("the menu's first line is where it's seen", q, windows("windows.sketcher"))
    shot("lumen-big-question")
    key("esc")
    check("and its question ends", until(lambda: said("big-sketcher").count("answer") > n, 4), said("big-sketcher")[-200:])
    key("alt", "d")
    time.sleep(0.5)
    key("s")
    d = there("windows.sketcher", "Drawing settings")
    check("its dialog is there", d, windows("windows.sketcher"))
    shot("lumen-big-dialog")
    key("esc")
    check("and ends", until(lambda: "ended 2" in said("big-sketcher"), 4), said("big-sketcher")[-200:])
p.kill()
time.sleep(0.5)
g = start("big-putty", runner, "real/putty.exe")
t = there("windows.putty", "PuTTY Configuration")
check("PuTTY's settings are there", t, said("big-putty"))
shot("lumen-big-putty")
g.kill()
files.kill()
end()

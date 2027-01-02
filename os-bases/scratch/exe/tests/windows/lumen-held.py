"""Looking around in a game on Brackhorn's own desktop, each way games do it: the mouse goes far beyond the screen and its pointer nowhere. lumen-held.py RUNNER FOLDER OUT"""
import time

import lumen_real as real
from lumen_real import by, check, click, end, key, runner, shot, start, to, until, windows

for way in ("raw", "middle", "direct", "only"):
    p = start(f"held-{way}", runner, "look.exe", way)
    said = lambda: real.said(f"held-{way}")
    v = until(lambda: windows("windows.look"), 15)
    check(f"{way}: it's there", v, said())
    if not v:
        p.kill()
        continue
    time.sleep(0.6)
    x, y, ww, h = v[0]["rect"]
    to(x + ww // 2, y + h // 2)
    click()
    key("g")
    check(f"{way}: it begins", until(lambda: "go\n" in said(), 4), said()[-300:])
    time.sleep(0.4)
    by(100, -30, 60)
    check(f"{way}: it went as far as the mouse did", until(lambda: "went 6000 -1800" in said(), 4), said()[-200:])
    n = said().count("button")
    click()
    check(f"{way}: a click still arrives", until(lambda: said().count("button") > n, 3), said()[-200:])
    if way == "raw":
        shot("held")
    key("f")
    check(f"{way}: it's let go", until(lambda: "free" in said(), 4), said()[-200:])
    n = said().count("at ")
    # (it ran to the right and up as far as it may: from there it goes back into the window)
    by(-20, 20, 3)
    check(f"{way}: and the pointer moves again, in the window", until(lambda: said().count("at ") >= n + 2, 3), said()[-200:])
    at = [tuple(map(int, l.split()[1:])) for l in said().splitlines() if l.startswith("at ")][-1:]
    print(f"     {way}: it's at {at} in {ww} x {h}")
    check(f"{way}: and is where the program left it", at and 0 <= at[0][0] < ww and 0 <= at[0][1] < h, at)
    check(f"{way}: nothing it found wrong", "WRONG" not in said(), said()[-500:])
    p.kill()
    p.wait()
    time.sleep(0.5)
end()

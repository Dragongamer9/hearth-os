"""Things dragged between Windows programs and the desktop's own, and between two Windows programs. lumen-drop.py RUNNER FOLDER OUT"""
import os, time

from lumen_desk import check, drag, end, home, one, runner, said, shot, start, until, windows, x

BAR = 38                                                        # how high a title bar is


def put(app, title, at, to):
    """A window to a place, by its title bar."""
    w = one(app, title)
    if not w:
        return None
    time.sleep(0.5)
    l, t = one(app, title)["rect"][:2]
    drag(l + at, t + 15, to[0] + at, to[1] + 15)
    return one(app, title)["rect"]


files = start("drop-files", "brackhorn-files", f"{home}/Documents")
f = put("files", "", 700, (20, 120))
a = start("drop-one", runner, "drag.exe", "C:\\from one \u00e9.txt")
one("windows.drag")
r = put("windows.drag", "", 250, (1250, 120))
b = start("drop-two", runner, "drag.exe", "C:\\from two.txt")
until(lambda: len(windows("windows.drag")) == 2, 15)
time.sleep(0.5)
new = next((w for w in windows("windows.drag") if w["rect"] and w["rect"][:2] != r[:2]), None)
check("everything is there", f and r and new, windows())
if f and r and new:
    n = new["rect"]
    drag(n[0] + 250, n[1] + 15, 1500, 575)
    q = next(w["rect"] for w in windows("windows.drag") if w["rect"][:2] != r[:2])
    print("Files", f, "one", r, "two", q)
    file, text, note, taker, lower = ((110, 45), (110, 125), (110, 205), (355, 75), (355, 190))
    of = lambda w, p: (w[0] + p[0], w[1] + BAR + p[1])
    costs, empty = (f[0] + 293, f[1] + 125), (f[0] + 750, f[1] + 500)

    def go(what, start_at, end_at, name, *all, hold=None):
        """Drags, and looks whether the program says all this from now on."""
        before = len(said(name))
        drag(*start_at, *end_at, hold)
        new = lambda: said(name)[before:]
        missing = [t for t in all if not until(lambda: t in new(), 5)]
        check(what, not missing, (missing, new()[-600:]))
    go("a file from Files, into a field that takes everything", costs, of(r, taker), "drop-one", "enter files may", "over, where the mouse is", "drop, keys 0", "Costs.csv with x", hold="lumen-drop-in")
    go("a file from Files, as a message", costs, of(r, lower), "drop-one", "message with 1, in the field", "Costs.csv with x", hold="lumen-drop-message")
    go("a file out to Files", of(r, file), empty, "drop-one", "dragged 40100 effect", "asked 1, button 0", hold="lumen-drop-out")
    there = f"{home}/Documents/from one \u00e9.txt"
    check("and Files put it there", until(lambda: os.path.exists(there) and open(there).read() == "dragged", 6), os.listdir(f"{home}/Documents"))
    shot("lumen-drop-there")
    go("Files doesn't take a text", of(r, text), empty, "drop-one", "dragged 40101 effect 0")
    go("a text, from one Windows program to another", of(r, text), of(q, taker), "drop-two", "enter text may", "text Dragged text, caf\u00e9^$and its second line", hold="lumen-drop-text")
    check("and the first knows it's moved", until(lambda: "dragged 40100 effect 2" in said("drop-one"), 5), said("drop-one")[-400:])
    go("a file, from one Windows program to another", of(q, file), of(r, taker), "drop-one", "enter files may", "from two.txt with dragged")
    check("and the first knows it's copied", until(lambda: "dragged 40100 effect 1" in said("drop-two"), 5), said("drop-two")[-400:])
    go("what only one program knows stays in it", of(r, note), of(q, taker), "drop-one", "dragged 40101 effect 0")
    go("and goes to its own field", of(r, note), of(r, taker), "drop-one", "enter ours may 4", "note ours alone", "dragged 40100 effect 4")
    for n in ("drop-one", "drop-two"):
        check(f"{n}: nothing it found wrong", "WRONG" not in said(n), said(n)[-600:])
end(a, b, files)

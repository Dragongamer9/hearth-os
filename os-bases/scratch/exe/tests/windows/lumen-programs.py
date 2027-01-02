"""Programs people use, each opened on Brackhorn's own desktop, used a little and looked at. lumen-programs.py RUNNER FOLDER OUT"""
import glob, os, time

os.environ["BRACKHORN_EXE_LOG"] = "1"                         # (what goes wrong is said, for the log)
from lumen_desk import check, end, home, one, runner, said, shot, start, until, windows, x

ALL = "/tmp/programs"


def find(name, exe):
    return next(iter(sorted(glob.glob(f"{ALL}/{name}/**/{exe}", recursive=True))), None)


def program(name, exe, *more, title="", wait=25):
    """Starts it, and gives its window."""
    f = find(name, exe)
    if not f:
        print(f"     {name}: couldn't be had")
        return None, None
    had = {w["title"] for w in windows()}
    p = start(name, runner, f, *more)
    v = until(lambda: next((w for w in windows() if w["rect"] and w["title"] not in had and title in w["title"]), None) or p.poll() is not None, wait)
    time.sleep(2)
    shot(f"program-{name}")
    v = next((w for w in windows() if w["rect"] and w["title"] not in had and title in w["title"]), None)
    check(f"{name}: it opens", v, (p.poll(), windows(), said(name)[-900:]))
    return p, v


def finish(name, p):
    if p:
        check(f"{name}: and is still there", p.poll() is None, said(name)[-900:])
        p.kill()
        p.wait()
        time.sleep(0.7)


open(f"{home}/Documents/Poem.txt", "w").write("The river runs\nbelow the house,\nand nobody is home.\n")
T = "Z:" + f"{home}/Documents/Poem.txt".replace("/", "\\")
for name, exe, more in (("notepad++", "notepad++.exe", [T]), ("sumatrapdf", "SumatraPDF*.exe", []), ("winmerge", "WinMergeU.exe", []), ("notepad2", "Notepad2*.exe", [T]), ("jpegview", "JPEGView.exe", ["Z:\\usr\\share\\brackhorn\\wallpaper.jpg"]), ("lazpaint", "lazpaint*.exe", [])):
    p, v = program(name, exe, *more)
    finish(name, p)
end()

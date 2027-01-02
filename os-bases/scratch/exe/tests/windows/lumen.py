"""Windows programs on Brackhorn's own desktop, used as a person does: their place on the bar, their title bars, moving and snapping them, and the desktop's
own window to save. lumen.py RUNNER FOLDER OUT"""
import glob, json, os, re, socket, subprocess, sys, threading, time

runner, folder, out = sys.argv[1:4]
run, home, wrong = os.environ["XDG_RUNTIME_DIR"], os.environ["HOME"], []
W, H = 1920, 1080


def check(name, ok, more=""):
    print("ok   " if ok else "WRONG", name, "" if ok else f"· {more}", flush=True)
    if not ok:
        wrong.append(name)


def until(f, wait=10):
    end = time.time() + wait
    while time.time() < end:
        v = f()
        if v:
            return v
        time.sleep(0.1)
    return f()


def x(*a):
    return subprocess.run(["xdotool", *map(str, a)], capture_output=True, text=True).stdout


def shot(name):
    time.sleep(0.7)
    subprocess.run(["import", "-window", "root", f"{out}/{name}.png"])


log = open(f"{out}/lumen-desktop.txt", "w")
desk = subprocess.Popen(["brackhorn", "--nested"], stdout=log, stderr=log)
line = until(lambda: next(iter(glob.glob(f"{run}/brackhorn-*.settings")), None), 30)
if not line:
    print("the desktop didn't start")
    sys.exit(1)
time.sleep(3)
me = x("search", "--onlyvisible", "--name", ".").split()[-1]
x("windowmove", me, 0, 0, "windowsize", me, W, H)
time.sleep(1.5)
x("windowfocus", me)
env = dict(os.environ, WAYLAND_DISPLAY=re.search(r"brackhorn-(.+)\.settings$", line)[1])
env.pop("DISPLAY")
subprocess.run(["dbus-update-activation-environment", *[f"{k}={env[k]}" for k in ("WAYLAND_DISPLAY", "XDG_CURRENT_DESKTOP", "XDG_RUNTIME_DIR", "HOME", "PATH")]])
portal = subprocess.Popen(["/usr/libexec/xdg-desktop-portal", "-v"], env=env, stdout=open(f"{out}/lumen-portal.txt", "w"), stderr=subprocess.STDOUT)


def windows(app=""):
    s = socket.socket(socket.AF_UNIX)
    s.settimeout(5)
    s.connect(line)
    s.sendall(b'{"windows": true}\n')
    v = json.loads(s.makefile().readline())
    s.close()
    return [w for w in v["windows"] if app in w["app"]]


def one(app, title="", wait=15):
    return until(lambda: next((w for w in windows(app) if title in w["title"] and w["rect"]), None), wait)


def start(name, *a):
    f = open(f"{out}/lumen-{name}.txt", "w+")
    return subprocess.Popen(a, env=env, cwd=folder, stdout=f, stderr=f)


def said(name):
    return open(f"{out}/lumen-{name}.txt", errors="replace").read()


def drag(a, b, c, d, hold=None):
    x("mousemove", a, b, "mousedown", 1)
    for i in range(1, 21):
        x("mousemove", int(a + (c - a) * i / 20), int(b + (d - b) * i / 20))
        time.sleep(0.03)
    time.sleep(0.3)
    if hold:
        shot(hold)
    x("mouseup", 1)
    time.sleep(1)


files = start("files", "brackhorn-files", f"{home}/Documents")
check("Files is there", one("files"))
env["SKETCHES"] = "Z:" + f"{home}/Documents".replace("/", "\\")
p = start("sketcher", runner, "sketcher.exe")
s = one("windows.sketcher")
check("Sketcher is there", s, windows())
if s:
    time.sleep(1)
    shot("lumen-sketcher")
    for f in ("icons/hicolor/64x64/apps/windows.sketcher.png", "applications/windows.sketcher.desktop"):
        check(f"{f} was put down", os.path.exists(f"{home}/.local/share/{f}"))
    print(open(f"{home}/.local/share/applications/windows.sketcher.desktop").read())
    a = s["rect"]
    # by its title bar
    drag(a[0] + 300, a[1] + 15, a[0] + 420, a[1] + 75)
    b = one("windows.sketcher")["rect"]
    check("it's moved by its title bar", abs(b[0] - a[0] - 120) < 3 and abs(b[1] - a[1] - 60) < 3 and b[2:] == a[2:], (a, b))
    # to the left edge, and off it again
    drag(b[0] + 300, b[1] + 15, 1, 500, "lumen-snap-before")
    c = one("windows.sketcher")["rect"]
    check("it takes the left half", c[0] < 15 and 900 < c[2] <= 960, c)
    until(lambda: re.findall(r"size (\d+) ", said("sketcher"))[-1:] == [str(c[2])], 3)
    sizes = re.findall(r"size (\d+) (\d+)", said("sketcher"))
    check("and the program knows how big it is", sizes and abs(int(sizes[-1][0]) - c[2]) <= 2, (sizes[-3:], c))
    shot("lumen-snapped")
    drag(c[0] + 300, c[1] + 15, 900, 300)
    d = one("windows.sketcher")["rect"]
    check("and is as big as before when it's taken off", abs(d[2] - a[2]) <= 2 and abs(d[3] - a[3]) <= 2, (a, d))
    # a double click on its title bar, twice
    for big in (True, False):
        d = one("windows.sketcher")["rect"]
        x("mousemove", d[0] + 300, d[1] + 15, "click", "--repeat", 2, "--delay", 80, 1)
        time.sleep(1.2)
        check("maximized" if big else "and back", one("windows.sketcher")["maximized"] == big)
        if big:
            shot("lumen-maximized")
    # the desktop's own window to save
    x("key", "alt+f")
    time.sleep(0.5)
    shot("lumen-menu")
    x("key", "a")
    k = one("picker", wait=12)
    check("the desktop's window to save is there", k, windows())
    if k:
        time.sleep(1)
        shot("lumen-save")
        x("key", "Return")
        check("and its answer arrives", until(lambda: "save 1 River house 2.skt" in said("sketcher"), 6), said("sketcher")[-300:])
        time.sleep(0.5)
        # and to open, in the person's own folder; once it's called off, and once a file is picked with the mouse
        x("key", "ctrl+o")
        k = one("picker", wait=12)
        check("its window to open is there", k, windows())
        if k:
            x("key", "Escape")
            check("calling it off is an answer too", until(lambda: "open 0" in said("sketcher"), 6), said("sketcher")[-300:])
            time.sleep(0.5)
            x("key", "ctrl+o")
            k = one("picker", wait=12)
            time.sleep(1)
            shot("lumen-open")
            x("mousemove", k["rect"][0] + 326, k["rect"][1] + 160, "click", "--repeat", 2, "--delay", 80, 1)
            check("a file that's picked arrives", until(lambda: "open 1 River house.skt" in said("sketcher"), 6), said("sketcher")[-300:])
    else:
        x("key", "Escape")

# a real one, talking to somebody
there = socket.create_server(("127.0.0.1", 0))


def other():
    c, _ = there.accept()
    c.sendall(b"Welcome to the other side.\r\n\x1b[1;32mgreen\x1b[0m \x1b[1;33myellow\x1b[0m \x1b[44m blue \x1b[0m\r\n")
    while True:
        b = c.recv(100)
        if not b:
            return
        c.sendall(b)


threading.Thread(target=other, daemon=True).start()
q = start("putty", runner, "real/putty.exe", "-raw", "127.0.0.1", "-P", str(there.getsockname()[1]))
t = one("windows.putty", "PuTTY")
check("PuTTY is there", t, windows())
if t:
    time.sleep(1)
    r = t["rect"]
    drag(r[0] + 200, r[1] + 15, 1100 + 200, 480 + 15)
    x("type", "--delay", 40, "echo hello")
    x("key", "Return")
    shot("lumen-all")
    r = one("windows.putty")["rect"]
    check("PuTTY stands where it was put", abs(r[0] - 1100) < 4 and abs(r[1] - 480) < 4, r)
    # closed with the title bar's own button: it asks, in a window of its own
    x("mousemove", r[0] + r[2] - 20, r[1] + 15, "click", 1)
    check("its question is there", one("windows.putty", "Exit Confirmation", 6), windows())
    shot("lumen-putty-asks")
    x("key", "Return")
    check("and it's gone", until(lambda: not windows("windows.putty"), 6), windows())
    check("without a fault", until(lambda: q.poll() is not None, 5) and q.poll() == 0, (q.poll(), said("putty")[-300:]))
if s:
    d = one("windows.sketcher")
    if d:
        r = d["rect"]
        x("mousemove", r[0] + r[2] - 20, r[1] + 15, "click", 1)
    check("the title bar closes Sketcher", until(lambda: p.poll() is not None, 6) and "close" in said("sketcher"), (p.poll(), said("sketcher")[-300:]))
# ones to see through, over Files and the wallpaper
veils = []
for kind, at in (("half", (420, 200)), ("hole", (1100, 180)), ("disc", (500, 560)), ("shape", (1080, 560))):
    veils.append(start(f"veil-{kind}", runner, "veil.exe", kind))
    v = one("windows.veil", f"See-through {kind}")
    check(f"{kind} is there", v, windows())
    if v and kind == "half":
        drag(v["rect"][0] + 120, v["rect"][1] + 15, at[0] + 120, at[1] + 15)
time.sleep(0.5)
shot("lumen-veils")
for v in veils:
    v.kill()
time.sleep(0.5)

# one that lives beside the clock
i = start("tray", runner, "tray.exe")
until(lambda: "twice" in said("tray"), 8)
check("its icon is taken, once", "there 1" in said("tray") and "twice 0" in said("tray"), said("tray"))
check("and it has no window yet", not windows("windows.tray"), windows())
time.sleep(3)
shot("lumen-tray")
def press(button):
    """The icon is left of the desktop's own small ones: looked for from there on."""
    before = said("tray").count("icon 5")
    for px in place or (1712, 1704, 1720, 1696, 1688, 1680):
        x("mousemove", px, 1058, "click", button)
        if until(lambda: said("tray").count("icon 5") > before, 2.5):
            place[:] = [px]
            return True
        x("key", "Escape")
        time.sleep(0.3)
    return False
place = []
check("a right click arrives", press(3), said("tray"))
time.sleep(0.8)
shot("lumen-tray-menu")
def pick(keys, number, picture=None):
    """A line of its menu, gone to with the keys: the program has to hear which."""
    if not press(3):
        return False
    time.sleep(1)
    n = said("tray").count("picked")
    for k in keys.split():
        x("key", k)
        time.sleep(0.15)
    if picture:
        shot(picture)
    x("key", "Return")
    return until(lambda: said("tray").count("picked") > n, 4) and said("tray").split("picked ")[-1].split()[0] == str(number)
if place:
    x("key", "Escape")
    check("closing its menu is an answer too", until(lambda: "picked 0" in said("tray"), 3), said("tray"))
    time.sleep(0.5)
    check("a line of its menu", pick("Down Down", 12), said("tray"))
    time.sleep(1)
    shot("lumen-tray-note")
    check("what it says is taken", "note 1" in said("tray"), said("tray"))
    check("a line of the menu in the menu", pick("Down Down Down Right Down", 22, "lumen-tray-menus"), said("tray"))
    time.sleep(3)
    check("and the new icon is taken", "changed 1" in said("tray"), said("tray"))
    check("a left click opens its window", press(1) and one("windows.tray", "Door watcher", 6), (said("tray"), windows()))
    shot("lumen-tray-window")
    check("and both clicks were the right ones", "icon 5 204" in said("tray") and "icon 5 205" in said("tray") and "icon 5 202" in said("tray"), said("tray"))
    check("it ends from its menu", pick("Down Down Down Down", 19) and until(lambda: i.poll() is not None, 5), said("tray"))
    check("and takes its icon away", "gone 1" in said("tray") and i.poll() == 7, (i.poll(), said("tray")))
    time.sleep(3)
    shot("lumen-tray-gone")
i.kill()


def entries(name):
    """What's in Start with that name: the file, and the words it's started with."""
    import shlex
    for f in sorted(glob.glob(f"{home}/.local/share/applications/brackhorn-windows-*.desktop")):
        t = open(f).read()
        if re.search(rf"^Name={re.escape(name)}\b", t, re.M):
            return t, [a for a in shlex.split(re.search(r"^Exec=(.*)$", t, re.M)[1]) if a != "%f"]
    return None


def installed(exe, name, most=16):
    """A double click on an installer, and Enter on every page: the way a person puts a program in."""
    if not os.path.exists(f"{home}/Downloads/{exe}"):
        return None
    k = start(exe, "brackhorn-programs", f"{home}/Downloads/{exe}")
    if not one("", "Install this program?", 20):
        check(f"{exe}: it's asked about", False, (windows(), said(exe)[-400:]))
        k.kill()
        return None
    time.sleep(4)
    shot(f"start-{exe}-asks")
    x("key", "Return")
    until(lambda: windows("brackhorn-windows"), 20)
    for i in range(most):
        if entries(name) or k.poll() is not None:
            break
        if windows("brackhorn-windows"):
            shot(f"start-{exe}-{i}")
            x("key", "Return")
        time.sleep(1)
    got = until(lambda: entries(name), 15)
    logs = "".join(open(f, errors="replace").read()[-500:] for f in glob.glob(f"{home}/.local/share/brackhorn/windows/*.log"))
    check(f"{exe}: {name} is in Start", got, ([os.path.basename(f) for f in glob.glob(f"{home}/.local/share/applications/*")], windows(), said(exe)[-300:], logs[-700:]))
    time.sleep(1)
    for v in windows("brackhorn-windows"):
        r = v["rect"]
        if r:
            x("mousemove", r[0] + r[2] - 20, r[1] + 15, "click", 1)
            time.sleep(0.5)
    return got


for exe, name, title in (("putty-setup.exe", "PuTTY", "PuTTY Configuration"), ("nsis-setup.exe", "NSIS", "NSIS"), ("7z-setup.exe", "7-Zip File Manager", "")):
    got = installed(exe, name)
    if not got:
        continue
    print(got[0])
    check(f"{name}: Start opens it through brackhorn-programs", "brackhorn-programs" in got[1][0] and "--run" in got[1], got[1])
    k = start(f"run-{exe}", *got[1])
    # (one that doesn't run yet says so in a window: that's an answer too)
    v = until(lambda: next((v for v in windows() if v["rect"] and (title and title in v["title"] or not title and re.search("7-Zip", v["title"]))), None), 20)
    shot(f"start-{exe}-used")
    check(f"{name}: and {'it is there' if title else 'something comes'}", v, (windows(), said(f"run-{exe}")[-400:]))
    if v:
        print(name, "→", v["title"])
        x("mousemove", v["rect"][0] + v["rect"][2] - 20, v["rect"][1] + 15, "click", 1)
    else:
        for v in windows("brackhorn-programs"):
            x("key", "Escape")
    check(f"{name}: and it ends", until(lambda: k.poll() is not None, 10), windows())
import shutil
for f in glob.glob(f"{home}/.local/share/brackhorn/windows/*.log"):
    shutil.copy(f, f"{out}/start-{os.path.basename(f)}.txt")
for k in (p, q, files, portal, desk):
    k.kill()
print("ALL RIGHT" if not wrong else "WRONG: " + ", ".join(wrong))
sys.exit(1 if wrong else 0)

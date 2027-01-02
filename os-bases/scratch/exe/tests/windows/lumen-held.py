"""Looking around in a game on Brackhorn's own desktop, each way games do it: the mouse goes far beyond the screen and its pointer nowhere. lumen-held.py RUNNER FOLDER OUT"""
import fcntl, glob, json, os, re, socket, struct, subprocess, sys, time

runner, folder, out = sys.argv[1:4]
run, wrong = os.environ["XDG_RUNTIME_DIR"], []
KEYS = {"g": 34, "f": 33}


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
        time.sleep(0.05)
    return f()


# a mouse and a keyboard in one
W = lambda n, size: 1 << 30 | size << 16 | ord("U") << 8 | n
u = os.open("/dev/uinput", os.O_RDWR | os.O_NONBLOCK)


def made(name, kinds):
    u = os.open("/dev/uinput", os.O_RDWR | os.O_NONBLOCK)
    for n, all in kinds:
        for v in all:
            fcntl.ioctl(u, W(n, 4), v)
    fcntl.ioctl(u, W(3, 92), struct.pack("4H80sI", 3, 1, 2, 1, name, 0))
    fcntl.ioctl(u, ord("U") << 8 | 1)
    return u


os.close(u)
mouse = made(b"A test's mouse", ((100, (1, 2)), (101, (0x110, 0x111, 0x112)), (102, (0, 1, 8))))
board = made(b"A test's keyboard", ((100, (1,)), (101, range(1, 120))))


def put(d, *all):
    os.write(d, b"".join(struct.pack("16xHHi", *e) for e in all) + struct.pack("16xHHi", 0, 0, 0))
    time.sleep(0.008)


def by(dx, dy, times=1):
    for _ in range(times):
        put(mouse, (2, 0, dx), (2, 1, dy))


def click():
    put(mouse, (1, 0x110, 1))
    time.sleep(0.05)
    put(mouse, (1, 0x110, 0))


def key(c):
    put(board, (1, KEYS[c], 1))
    time.sleep(0.05)
    put(board, (1, KEYS[c], 0))


time.sleep(1.5)
log = open(f"{out}/held-desktop.txt", "w")
desk = subprocess.Popen(["brackhorn", "--tty"], stdout=log, stderr=log)
line = until(lambda: next(iter(glob.glob(f"{run}/brackhorn-*.settings")), None) or desk.poll() is not None, 30)
if not isinstance(line, str):
    print("the desktop didn't start on a screen of its own:", open(log.name).read()[-2500:])
    sys.exit(1)
time.sleep(4)
env = dict(os.environ, WAYLAND_DISPLAY=re.search(r"brackhorn-(.+)\.settings$", line)[1])


def windows(app):
    s = socket.socket(socket.AF_UNIX)
    s.settimeout(5)
    s.connect(line)
    s.sendall(b'{"windows": true}\n')
    v = json.loads(s.makefile().readline())
    s.close()
    return [w for w in v["windows"] if app in w["app"] and w["rect"]]


for way in ("raw", "middle", "direct", "only"):
    f = open(f"{out}/held-{way}.txt", "w+")
    p = subprocess.Popen([runner, "look.exe", way], env=env, cwd=folder, stdout=f, stderr=f)
    said = lambda: open(f.name, errors="replace").read()
    v = until(lambda: windows("windows.look"), 15)
    check(f"{way}: it's there", v, said())
    if not v:
        p.kill()
        continue
    time.sleep(0.6)
    x, y, ww, h = v[0]["rect"]
    # (from the corner, where the mouse surely is after this)
    by(-3000, -3000, 2)
    by(x + ww // 2, y + h // 2)
    time.sleep(0.2)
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
        subprocess.run(["grim", f"{out}/held.png"], env=env)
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
desk.kill()
print("ALL RIGHT" if not wrong else "WRONG: " + ", ".join(wrong))
sys.exit(1 if wrong else 0)

"""Brackhorn's own desktop on a screen of its own, with a mouse and a keyboard that aren't there, for the tests that need it that way (lumen-held.py,
lumen-big.py): importing this starts it."""
import fcntl, glob, json, os, re, socket, struct, subprocess, sys, time

runner, folder, out = sys.argv[1:4]
run, wrong = os.environ["XDG_RUNTIME_DIR"], []
KEYS = {"esc": 1, "s": 31, "d": 32, "f": 33, "g": 34, "a": 30, "alt": 56, "enter": 28, "down": 108, "v": 47}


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


def made(name, kinds):
    u = os.open("/dev/uinput", os.O_RDWR | os.O_NONBLOCK)
    for n, all in kinds:
        for v in all:
            fcntl.ioctl(u, W(n, 4), v)
    fcntl.ioctl(u, W(3, 92), struct.pack("4H80sI", 3, 1, 2, 1, name, 0))
    fcntl.ioctl(u, ord("U") << 8 | 1)
    return u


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


def key(*all):
    """Keys held together, like key("alt", "f")."""
    for c in all:
        put(board, (1, KEYS[c], 1))
    time.sleep(0.05)
    for c in reversed(all):
        put(board, (1, KEYS[c], 0))


def to(x, y):
    """The mouse to a place on the desktop: from the corner, where it surely is after going far enough."""
    by(-4000, -4000, 2)
    by(int(x), int(y))
    time.sleep(0.15)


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


def start(name, *a):
    f = open(f"{out}/{name}.txt", "w+")
    return subprocess.Popen(a, env=env, cwd=folder, stdout=f, stderr=f)


def said(name):
    return open(f"{out}/{name}.txt", errors="replace").read()


def shot(name):
    time.sleep(0.7)
    subprocess.run(["grim", f"{out}/{name}.png"], env=env)


def end():
    desk.kill()
    print("ALL RIGHT" if not wrong else "WRONG: " + ", ".join(wrong))
    sys.exit(1 if wrong else 0)

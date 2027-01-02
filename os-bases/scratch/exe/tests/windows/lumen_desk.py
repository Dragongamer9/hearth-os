"""Brackhorn's own desktop in a window of 1920 x 1080, for the tests that use it (lumen.py, lumen-big.py): importing this starts it."""
import glob, json, os, re, socket, subprocess, sys, time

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




def end(*all):
    for k in (*all, portal, desk):
        k.kill()
    print("ALL RIGHT" if not wrong else "WRONG: " + ", ".join(wrong))
    sys.exit(1 if wrong else 0)

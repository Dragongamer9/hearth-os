"""Plays real games as a person does, on a desktop without a screen, and pictures them.
play.py RUNNER HAND FOLDER OUT"""
import array, json, os, subprocess, sys, time

runner, hand, folder, out = sys.argv[1:5]
wrong = []


class Hand:
    def __init__(self, w=1280, h=800):
        self.p = subprocess.Popen([hand, str(w), str(h)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)

    def __call__(self, *lines):
        for l in lines:
            self.p.stdin.write(l + "\n")
            self.p.stdin.flush()
            self.p.stdout.readline()
        time.sleep(0.1)


def window(name):
    def look(t):
        if t.get("pid") and t.get("app_id") is not None and name in (t.get("name") or ""):
            r, i = t["rect"], t["window_rect"]
            return r["x"] + i["x"], r["y"] + i["y"], i["width"], i["height"]
        return next((f for f in map(look, t.get("nodes", []) + t.get("floating_nodes", [])) if f), None)
    return look(json.loads(subprocess.run(["swaymsg", "-r", "-t", "get_tree"], capture_output=True, text=True).stdout or "{}"))


def dots(w):
    """What's in the window: every fourth dot each way."""
    b = subprocess.run(["grim", "-t", "ppm", "-g", f"{w[0]},{w[1]} {w[2]}x{w[3]}", "-"], capture_output=True).stdout.split(b"\n", 3)
    n, d = int(b[1].split()[0]), b[3]
    return [d[(y * n + x) * 3:(y * n + x) * 3 + 3] for y in range(0, w[3], 4) for x in range(0, w[2], 4)]


def differ(a, b):
    """How much of the picture is another one, from 0 to 1."""
    return sum(max(abs(p - q) for p, q in zip(x, y)) > 24 for x, y in zip(a, b)) / max(len(a), 1)


class Game:
    def __init__(self, name, exe, title, *args, **env):
        self.name, self.log, self.shots = name, open(f"{out}/{name}.txt", "w+"), 0
        self.ear = subprocess.Popen(["parec", "-d", "null.monitor", "--format=s16le", "--rate=48000", "--channels=2", f"{folder}/{name}.raw"])
        self.p = subprocess.Popen([runner, f"{folder}/{exe}", *args], stdout=self.log, stderr=self.log, cwd=os.path.dirname(f"{folder}/{exe}"), env={**os.environ, **env})
        self.w, end = None, time.time() + 40
        while time.time() < end and self.p.poll() is None and not self.w:
            time.sleep(0.2)
            self.w = window(title)
        if not self.w:
            self.bad("there's no window")
        time.sleep(3)
        self.w = window(title) or self.w

    def said(self):
        with open(self.log.name, errors="replace") as f:
            return f.read()

    def bad(self, why):
        wrong.append(f"{self.name}: {why}. Ended: {self.p.poll()}. Its last words: {self.said()[-1500:]}")
        print("WRONG", wrong[-1], flush=True)

    def shot(self, what):
        self.shots += 1
        subprocess.run(["grim", f"{out}/{self.name}-{self.shots}-{what}.png"], check=False)
        return dots(self.w)

    def over(self):
        """Closes it, and says what was heard."""
        self.p.terminate()
        try:
            self.p.wait(5)
        except subprocess.TimeoutExpired:
            self.p.kill()
        self.ear.terminate()
        self.ear.wait()
        a = array.array("h")
        d = open(f"{folder}/{self.name}.raw", "rb").read()
        a.frombytes(d[:len(d) // 2 * 2])
        loud = [max(abs(v) for v in a[i:i + 4800]) for i in range(0, len(a) - 4800, 4800)]
        heard = sum(v > 300 for v in loud) / 20
        print(f"{self.name}: sound for {heard:.1f} s of {len(loud) / 20:.1f}, {max(loud, default=0) / 32768:.2f} at the loudest", flush=True)
        if heard < 1:
            self.bad("nothing was heard")


def doom(h):
    g = Game("chocolate-doom", "choc64/chocolate-doom.exe", "Chocolate Doom", "-iwad", "freedoom1.wad", "-window", "-geometry", "960x720")
    if not g.w:
        g.shot("nothing")
        return g.over()
    h(f"move {g.w[0] + g.w[2] // 2} {g.w[1] + g.w[3] // 2}", "click")
    title = g.shot("title")
    if len(set(title)) < 50:
        g.bad(f"the title has only {len(set(title))} colors")
    h("key esc")
    time.sleep(1)
    menu = g.shot("menu")
    if differ(title, menu) < 0.01:
        g.bad("Esc opened no menu")
    h("key enter", "wait 400", "key enter", "wait 400", "key enter")
    time.sleep(3)
    began = g.shot("begun")
    h("hold up", "wait 1500", "let up")
    walked = g.shot("walked")
    if differ(began, walked) < 0.1:
        g.bad(f"walking changed {differ(began, walked):.3f} of the picture")
    h("hold right", "wait 500", "let right")
    turned = g.shot("turned")
    if differ(walked, turned) < 0.1:
        g.bad(f"turning changed {differ(walked, turned):.3f} of the picture")
    h("hold ctrl", "wait 120")
    g.shot("fired")
    h("let ctrl", "wait 1500")
    if g.p.poll() is not None:
        g.bad("it ended by itself")
    g.over()


h = Hand()
for play in (doom,):
    try:
        play(h)
    except Exception as e:
        wrong.append(repr(e))
        print("WRONG", repr(e), flush=True)
print("ALL RIGHT" if not wrong else f"{len(wrong)} wrong")
sys.exit(bool(wrong))

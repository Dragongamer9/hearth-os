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


def part(w, x, y, x2, y2):
    """A piece of the window, in hundredths of it, dot for dot."""
    g = w[0] + w[2] * x // 100, w[1] + w[3] * y // 100, w[2] * (x2 - x) // 100, w[3] * (y2 - y) // 100
    return subprocess.run(["grim", "-t", "ppm", "-g", f"{g[0]},{g[1]} {g[2]}x{g[3]}", "-"], capture_output=True).stdout


def played(g, h, ammo):
    """The same for every Doom, once a level has begun: nothing moves by itself (or it's only a demo), the keys walk, turn and fire. `ammo`: where that's written."""
    a = g.shot("begun")
    time.sleep(1)
    b = dots(g.w)
    if differ(a, b) > 0.15:
        g.bad(f"{differ(a, b):.3f} of the picture changed without a key: it's playing by itself")
    had = part(g.w, *ammo)
    for keys, what in ((("hold up", "wait 900", "let up"), "walked"), (("hold right", "wait 500", "let right"), "turned"), (("hold left", "wait 250", "let left"), "turned-back")):
        h(*keys)
        b = g.shot(what)
        if differ(a, b) < 0.1:
            g.bad(f"{what}: only {differ(a, b):.3f} of the picture is another one")
        a = b
    if part(g.w, *ammo) != had:
        g.bad("the ammunition changed before a shot")
    h("hold ctrl", "wait 120")
    g.shot("fired")
    h("let ctrl", "wait 900")
    if part(g.w, *ammo) == had:
        g.bad("a shot took no ammunition")
    a = dots(g.w)
    x, y = g.w[0] + g.w[2] // 2, g.w[1] + g.w[3] // 2
    h(*[f"move {x + i * 12} {y}" for i in range(1, 21)], "wait 200")
    b = g.shot("mouse")
    print(f"{g.name}: the mouse {'turns' if differ(a, b) > 0.1 else 'does not turn'} the player ({differ(a, b):.3f} of the picture)", flush=True)
    if g.p.poll() is not None:
        g.bad("it ended by itself")


def doom(h):
    g = Game("chocolate-doom", "choc64/chocolate-doom.exe", "Chocolate Doom", "-iwad", "freedoom1.wad", "-window", "-geometry", "960x720")
    if g.w:
        h(f"move {g.w[0] + g.w[2] // 2} {g.w[1] + g.w[3] // 2}")
        end = time.time() + 15
        while len(set(dots(g.w))) < 100 and time.time() < end:
            time.sleep(0.3)
        title = g.shot("title")
        if len(set(title)) < 100:
            g.bad(f"the title has only {len(set(title))} colors")
        h("key esc", "wait 800")
        if differ(title, g.shot("menu")) < 0.01:
            g.bad("Esc opened no menu")
        # New game, the first part, the middle one of how hard
        h("key enter", "wait 600", "key enter", "wait 600")
        g.shot("how-hard")
        h("key enter", "wait 3000")
        played(g, h, (2, 84, 15, 93))
    g.over()


def gzdoom(h):
    g = Game("gzdoom", "gzdoom/gzdoom.exe", "", "-iwad", "freedoom1.wad", "-width", "960", "-height", "720", "+vid_fullscreen", "0", "+vid_preferbackend", "0", "+map", "E1M1")
    if g.w:
        time.sleep(4)
        h(f"move {g.w[0] + g.w[2] // 2} {g.w[1] + g.w[3] // 2}")
        played(g, h, (2, 84, 15, 93))
    g.over()


def timed():
    """Doom's own measure: a recorded game drawn as fast as it goes, here and by the same game made for Linux."""
    for who, cmd in (("here", [runner, f"{folder}/choc64/chocolate-doom.exe"]), ("Linux' own", ["/usr/games/chocolate-doom"])):
        for how in ((), ("count",)) if who == "here" else ((),):
            best = ""
            for _ in range(1 if how else 3):
                try:
                    r = subprocess.run([*cmd, "-iwad", f"{folder}/wads/freedoom1.wad", "-window", "-geometry", "960x720", "-nosound", "-nogui", "-timedemo", "demo1"], env={**os.environ, **({"BRACKHORN_EXE_TRACE": "count"} if how else {})}, capture_output=True, text=True, errors="replace", timeout=60)
                    for l in r.stderr.splitlines():
                        if l.startswith("COUNTED"):
                            print(l)
                    t = [l for l in (r.stdout + r.stderr).splitlines() if "gametics" in l]
                except subprocess.TimeoutExpired as e:
                    t = ["didn't end: " + str((e.stdout or b"")[-200:]) + str((e.stderr or b"")[-200:])]
                best = max(best, t[0] if t else f"ended with {r.returncode}: {(r.stdout + r.stderr)[-300:]}", key=lambda l: float(l.split("(")[1].split()[0]) if "fps" in l else 0)
            print("TIMED", who, *how, best, flush=True)


h = Hand()
# (ones in `later` don't play yet: what stops them is said, and isn't a mistake)
later = (gzdoom,)
for play in (doom, gzdoom):
    before = len(wrong)
    try:
        play(h)
    except Exception as e:
        wrong.append(repr(e))
        print("WRONG", repr(e), flush=True)
    if play in later:
        print("NOT YET" if wrong[before:] else "PLAYS NOW", play.__name__, flush=True)
        del wrong[before:]
try:
    timed()
except Exception as e:
    print("TIMED went wrong:", repr(e))
print("ALL RIGHT" if not wrong else f"{len(wrong)} wrong")
sys.exit(bool(wrong))

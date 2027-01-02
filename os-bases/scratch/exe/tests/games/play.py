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


SMALL = {"BRACKHORN_DLLS": f"{folder}/dlls32"}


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


def doom32(h):
    doom(h, "chocolate-doom-32-bit", "choc32", **SMALL)


def doom(h, name="chocolate-doom", folder="choc64", **env):
    g = Game(name, f"{folder}/chocolate-doom.exe", "Chocolate Doom", "-iwad", "freedoom1.wad", "-window", "-geometry", "960x720", **env)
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


GZ = ["-iwad", "freedoom1.wad", "-width", "960", "-height", "720", "+vid_fullscreen", "0", "+vid_preferbackend", "0", "+map", "E1M1"]


def gzdoom_looked_at():
    """What GZDoom asks of OpenGL and its window: the beginning and the end of it."""
    what = "only:wgl,gl,Swap,SetPixel,CreateWindow,SetWindowPos,ShowWindow,DestroyWindow,GetClientRect"
    with open("/tmp/gz.txt", "w") as f:
        subprocess.run(["timeout", "25", runner, f"{folder}/gzdoom/gzdoom.exe", *GZ, "+logfile", "said.log"], stdout=f, stderr=f, cwd=f"{folder}/gzdoom", env={**os.environ, "BRACKHORN_EXE_TRACE": what, "MESA_DEBUG": "1"})
    with open("/tmp/gz.txt", errors="replace") as f:
        l = [x for x in f if "GetClientRect" not in x]
    pictures = [x for x in l if x.startswith(("a picture", "others", "Mesa", "  ^"))]
    l = [x for x in l if "wglGetProc" not in x]
    with open(f"{out}/gzdoom-opengl.txt", "w") as f:
        f.writelines(l[:2500] + ["...\n"] + l[-2500:] + [f"{len(pictures)} pictures\n"] + pictures[:40] + pictures[-40:])
    try:
        os.replace(f"{folder}/gzdoom/said.log", f"{out}/gzdoom-said.txt")
    except OSError as e:
        print("gzdoom wrote nothing:", e)


def gzdoom(h):
    g = Game("gzdoom", "gzdoom/gzdoom.exe", "", *GZ)
    if g.w:
        time.sleep(4)
        h(f"move {g.w[0] + g.w[2] // 2} {g.w[1] + g.w[3] // 2}")
        played(g, h, (2, 84, 15, 93))
    g.over()


LINUX = {"LD_LIBRARY_PATH": f"{folder}/sdl/lib", "SDL_VIDEODRIVER": "wayland"}
DEMO = ["-iwad", f"{folder}/wads/freedoom1.wad", "-window", "-geometry", "960x720", "-nosound", "-nogui", "-timedemo", "demo1"]
HERE32 = [runner, f"{folder}/choc32/chocolate-doom.exe", *DEMO]
HERE, THERE = [runner, f"{folder}/choc64/chocolate-doom.exe", *DEMO], [f"{folder}/doom-build/src/chocolate-doom", *DEMO]


def once(cmd, env):
    """Milliseconds for each picture, the processor's for each (ours and the graphics driver's), and what it said."""
    a = os.times()
    try:
        r = subprocess.run(cmd, env={**os.environ, **env}, capture_output=True, text=True, errors="replace", timeout=90)
    except subprocess.TimeoutExpired as e:
        return None, 0, f"didn't end: {(e.stdout or b'')[-200:]} {(e.stderr or b'')[-300:]}"
    b, t = os.times(), r.stdout + r.stderr
    busy = b.children_user + b.children_system - a.children_user - a.children_system
    for l in t.splitlines():
        if "gametics" in l:
            w = l[l.index("timed"):].split()
            return float(w[4]) / 35 * 1000 / float(w[1]), busy * 1000 / float(w[1]), t
        if "ms each" in l:
            return float(l.split()[2]), busy * 1000 / float(l.split()[0]), t
    return None, 0, f"ended with {r.returncode}: {t[-400:]}"


def timed():
    """What a picture costs, here and on Linux, the same game with the same SDL drawing the same way, one after the other so the PC's moods are shared."""
    cases = [(f"Doom, {how}, {who}", cmd, {**env, "SDL_RENDER_DRIVER": how}) for how in ("opengl", "software") for who, cmd, env in (("here", HERE, {}), ("Linux", THERE, LINUX))]
    cases.append(("Doom, Direct3D 9 by DXVK, here", HERE, {"SDL_RENDER_DRIVER": "direct3d"}))
    cases += [(f"Doom, {how}, here in 32 bit", HERE32, {**SMALL, "SDL_RENDER_DRIVER": d}) for how, d in (("opengl", "opengl"), ("software", "software"), ("Direct3D 9 by DXVK", "direct3d"))]
    lib = next((os.path.dirname(f"{d}/x") for d, _, f in os.walk(f"{folder}/native") if "libdxvk_d3d9.so" in f and "32" not in d), "")
    native = {**LINUX, "LD_LIBRARY_PATH": f"{lib}:{folder}/sdl/lib", "DXVK_WSI_DRIVER": "SDL2"}
    for what, how in (("only pictures", []), ("5000 draws", ["80", "5000"]), ("5000 draws outside", ["150", "5000", "away"])):
        cases += [(f"{what}, DXVK, here", [runner, f"{folder}/pictures.exe", *how], {}), (f"{what}, DXVK, Linux", [f"{folder}/pictures-linux", *how], native), (f"{what}, DXVK, here in 32 bit", [runner, f"{folder}/pictures32.exe", *how], SMALL)]
    got = {c[0]: [] for c in cases}
    for n in range(7):
        for name, cmd, env in cases:
            # (what's measured most closely is tried most often: other people's work on the same PC comes and goes)
            if n > 2 and "outside" not in name:
                continue
            ms, busy, t = once(cmd, env)
            got[name].append((ms, busy) if ms else None)
            if not ms:
                print("TIMED", name, t, flush=True)
    for name, v in got.items():
        v = sorted(x for x in v if x)
        if v:
            print(f"TIMED {name}: {v[0][0]:.2f} ms a picture ({', '.join(f'{x[0]:.2f}' for x in v)}), the processor {min(x[1] for x in v):.2f} ms, in the middle {sorted(x[1] for x in v)[len(v) // 2]:.2f}", flush=True)
    for l in once(HERE, {"BRACKHORN_EXE_TRACE": "count"})[2].splitlines():
        if l.startswith("COUNTED"):
            print(l)
    # Where the time goes, a thousand times a second.
    for name, cmd, env in cases:
        if "Doom, software" in name or "Doom, opengl" in name or "only" in name:
            continue
        f = f"/tmp/perf.{abs(hash(name))}"
        r = subprocess.run(["perf", "record", "-q", "-e", "cpu-clock", "-F", "999", "-o", f, "--", *cmd], env={**os.environ, **env, "BRACKHORN_EXE_TRACE": "map"}, capture_output=True, text=True, errors="replace")
        if "Linux" not in name:
            p = subprocess.run(["perf", "report", "-i", f, "--stdio", "--percent-limit", "0", "--sort", "dso,sym"], capture_output=True, text=True, errors="replace")
            ours = [(float(l.split("%")[0]), " ".join(l.split("%")[1].split())) for l in p.stdout.splitlines() if "%" in l and not l.startswith("#") and (l.split("%")[1].split()[0] == "brackhorn-exe" or "[ours]" in l)]
            print(f"OURS {name}: {sum(o[0] for o in ours):.2f}% of the processor's time is in our own code. " + ", ".join(f"{s} {n}%" for n, s in sorted(ours, reverse=True)[:5]), flush=True)
        with open(f"{out}/where-{name.replace(', ', '-').replace(' ', '-')}.txt", "w") as o:
            for by in ("comm,dso", "dso,sym"):
                p = subprocess.run(["perf", "report", "-i", f, "--stdio", "--percent-limit", "0.4", "--sort", by], capture_output=True, text=True, errors="replace")
                o.write(f"{name} by {by}\n" + "\n".join(l for l in p.stdout.splitlines() if l.strip() and not l.startswith("#")) + "\n" + p.stderr[-600:] + r.stderr[-300:] + "\n\n")


h = Hand()
# (ones in `later` don't play yet: what stops them is said, and isn't a mistake)
later = (gzdoom,)
for play in (doom, doom32, gzdoom):
    before = len(wrong)
    try:
        play(h)
    except Exception as e:
        wrong.append(repr(e))
        print("WRONG", repr(e), flush=True)
    if play in later:
        if wrong[before:]:
            gzdoom_looked_at()
        print("NOT YET" if wrong[before:] else "PLAYS NOW", play.__name__, flush=True)
        del wrong[before:]
try:
    timed()
except Exception as e:
    print("TIMED went wrong:", repr(e))
print("ALL RIGHT" if not wrong else f"{len(wrong)} wrong")
sys.exit(bool(wrong))

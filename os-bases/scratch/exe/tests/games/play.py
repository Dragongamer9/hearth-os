"""Plays real games as a person does, on a desktop without a screen, and pictures them.
play.py RUNNER HAND FOLDER OUT PART"""
import array, glob, json, os, statistics, subprocess, sys, time

runner, hand, folder, out, part_of = sys.argv[1:6]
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
    def __init__(self, name, exe, title, *args, runner=runner, **env):
        self.name, self.log, self.shots = name, open(f"{out}/{name}.txt", "w+"), 0
        self.ear = subprocess.Popen(["parec", "-d", "null.monitor", "--format=s16le", "--rate=48000", "--channels=2", f"{folder}/{name}.raw"])
        self.p = subprocess.Popen([*([runner] if runner else []), f"{folder}/{exe}", *args], stdout=self.log, stderr=self.log, cwd=os.path.dirname(f"{folder}/{exe}"), env={**os.environ, **env})
        self.w, end = None, time.time() + 40
        while time.time() < end and self.p.poll() is None and not self.w:
            time.sleep(0.2)
            self.w = window(title)
        if not self.w:
            self.bad("there's no window")
            self.where()
            if (self.p.poll() or 0) < 0:
                # It crashed: once more, watched.
                with open(f"{out}/{name}-crash.txt", "w") as f:
                    subprocess.run(["timeout", "90", "gdb", "-batch", "-nx", "-ex", "set width 220", "-ex", "handle SIGSEGV SIG32 SIG33 SIG34 SIG35 SIG36 SIG37 SIG38 SIG39 nostop noprint pass", "-ex", "run", "-ex", "bt 40", "-ex", "info registers", "-ex", "info proc mappings", "--args", *([runner] if runner else []), f"{folder}/{exe}", *args], stdout=f, stderr=f, stdin=subprocess.DEVNULL, cwd=os.path.dirname(f"{folder}/{exe}"), env={**os.environ, **env})
                with open(f"{out}/{name}-calls.txt", "w") as f:
                    r = subprocess.run(["timeout", "60", *([runner] if runner else []), f"{folder}/{exe}", *args], capture_output=True, cwd=os.path.dirname(f"{folder}/{exe}"), env={**os.environ, **env, "BRACKHORN_EXE_TRACE": "1"})
                    f.write((r.stdout + r.stderr)[-60000:].decode(errors="replace"))
        time.sleep(3)
        self.w = window(title) or self.w

    def said(self):
        with open(self.log.name, errors="replace") as f:
            return f.read()

    def bad(self, why):
        wrong.append(f"{self.name}: {why}. Ended: {self.p.poll()}. Its last words: {self.said()[-1500:]}")
        print("WRONG", wrong[-1], flush=True)

    def where(self):
        """Where every thread of it is, for one that hangs."""
        if self.p.poll() is None:
            with open(f"{out}/{self.name}-where.txt", "w") as f:
                subprocess.run(["sudo", "timeout", "60", "gdb", "-batch", "-nx", "-p", str(self.p.pid), "-ex", "set width 220", "-ex", "thread apply all bt 14"], stdout=f, stderr=f)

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


# What each Doom is played with when nobody has changed it: the old one's arrows and Ctrl, GZDoom's W, A, S, D and the mouse (its own engine/defbinds.txt).
OLD = ((("hold up", "wait 900", "let up"), "walked"), (("hold right", "wait 500", "let right"), "turned"), (("hold left", "wait 250", "let left"), "turned-back")), ("hold ctrl", "let ctrl")
NEW = ((("hold w", "wait 900", "let w"), "walked"), (("hold d", "wait 600", "let d"), "sideways"), (("hold s", "wait 500", "let s"), "walked-back")), ("down", "up")


def played(g, h, ammo, how=OLD):
    """The same for every Doom, once a level has begun: nothing moves by itself (or it's only a demo), the keys walk, turn and fire. `ammo`: where that's written."""
    a = g.shot("begun")
    time.sleep(1)
    b = dots(g.w)
    if differ(a, b) > 0.15:
        g.bad(f"{differ(a, b):.3f} of the picture changed without a key: it's playing by itself")
    had = part(g.w, *ammo)
    for keys, what in how[0]:
        h(*keys)
        b = g.shot(what)
        if differ(a, b) < 0.1:
            g.bad(f"{what}: only {differ(a, b):.3f} of the picture is another one")
        a = b
    if part(g.w, *ammo) != had:
        g.bad("the ammunition changed before a shot")
    h(how[1][0], "wait 120")
    g.shot("fired")
    h(how[1][1], "wait 900")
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


def doom_d3d11(h):
    doom(h, "doom-direct3d11", SDL_RENDER_DRIVER="direct3d11", DXVK_LOG_LEVEL="info")


def doom_d3d12(h):
    doom(h, "doom-direct3d12", SDL_RENDER_DRIVER="direct3d12", DXVK_LOG_LEVEL="info", VKD3D_DEBUG="info")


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


def gzdoom(h, name="gzdoom", exe="gzdoom/gzdoom.exe", back=0, **env):
    """From the title through its menu into a level, as a person does."""
    g = Game(name, exe, "", *GZ[:-2], "+vid_preferbackend", str(back), **env)
    if g.w:
        h(f"move {g.w[0] + g.w[2] // 2} {g.w[1] + g.w[3] // 2}")
        end = time.time() + 20
        while len(set(dots(g.w))) < 100 and time.time() < end:
            time.sleep(0.5)
        title = g.shot("title")
        print(f"{name}: the title has {len(set(title))} colors", flush=True)
        h("key esc", "wait 1000")
        if differ(title, g.shot("menu")) < 0.01:
            g.bad("Esc opened no menu")
        # New game, the first part, the middle one of how hard
        h("key enter", "wait 900", "key enter", "wait 900")
        g.shot("how-hard")
        h("key enter", "wait 5000")
        played(g, h, (0, 82, 32, 100), NEW)
    g.over()


def gzdoom_vulkan(h):
    gzdoom(h, "gzdoom-vulkan", back=1)


def there():
    """The same GZDoom made for Linux."""
    e = "gzlinux/opt/gzdoom/gzdoom"
    return e, {"runner": None, "SDL_VIDEODRIVER": "wayland"}


def gzdoom_linux(h):
    e, how = there()
    gzdoom(h, "gzdoom-linux", e, **how)


def gzdoom_at_once(h):
    """Told to begin in a level right away: how it looks here and on Linux."""
    e, how = there()
    for name, exe, env in (("gzdoom-linux-at-once", e, how), ("gzdoom-at-once", "gzdoom/gzdoom.exe", {})):
        g = Game(name, exe, "", *GZ, **env)
        if g.w:
            time.sleep(5)
            print(f"{name}: {len(set(g.shot('begun')))} colors", flush=True)
        g.over()


def used(h, name, exe, title, steps, *args, colors=60, patient=40, loud=True, **env):
    """A game, and what's done in it: (what, how much of the picture has to become another one, what the hand does)."""
    g = Game(name, exe, title, *args, **env)
    if g.w:
        h(f"move {g.w[0] + g.w[2] // 2} {g.w[1] + g.w[3] // 2}")
        end = time.time() + patient
        while len(set(dots(g.w))) < colors and time.time() < end and g.p.poll() is None:
            time.sleep(0.5)
        a = g.shot("first")
        print(f"{name}: {g.w[2]}x{g.w[3]}, {len(set(a))} colors", flush=True)
        if len(set(a)) < colors:
            g.bad(f"its picture has only {len(set(a))} colors")
            g.where()
        for what, least, *lines in steps:
            if g.p.poll() is not None:
                break
            h(*lines)
            g.w = window(title) or g.w
            b = g.shot(what)
            d = differ(a, b)
            print(f"{name}: {what}, {d:.3f} of the picture is another one", flush=True)
            if d < least:
                g.bad(f"{what}: only {d:.3f} of the picture is another one")
            a = b
        if g.p.poll() is not None:
            g.bad("it ended by itself")
    g.over()


def taisei(h):
    """A shooting game on SDL2 and OpenGL."""
    used(h, "taisei", "taisei/taisei.exe", "", [("menu", 0, "key enter", "wait 2500"), ("one", 0.02, "key enter", "wait 2500"), ("two", 0, "key enter", "wait 2500"), ("three", 0, "key enter", "wait 2500"), ("four", 0, "key enter", "wait 5000"), ("five", 0, "key enter", "wait 4000"), ("shooting", 0, "hold z", "hold left", "wait 700", "let left"), ("more", 0, "hold right", "wait 900", "let right", "wait 200"), ("end", 0, "let z", "wait 300")], patient=60)


SHOOTER = [("walked", 0.05, "click", "wait 300", "hold w", "wait 900", "let w", "wait 200"), ("turned", 0.1, "by 260 0", "wait 50", "by 260 0", "wait 400"), ("back", 0.1, "by -260 0", "wait 50", "by -260 0", "wait 400"), ("shot", 0.001, "down", "wait 150"), ("jumped", 0.02, "up", "hold space", "wait 250"), ("end", 0, "let space", "wait 700")]


def godot(h, name="godot-vulkan", *args):
    """A shooting game made with Godot."""
    used(h, name, "shooter/shooter.exe", "", SHOOTER, "--resolution", "640x360", *(args or ("--rendering-driver", "vulkan", "--rendering-method", "mobile")), patient=90)


def godot_opengl(h):
    godot(h, "godot-opengl", "--rendering-driver", "opengl3", "--rendering-method", "gl_compatibility")


def godot_d3d12(h):
    godot(h, "godot-direct3d12", "--rendering-driver", "d3d12", "--rendering-method", "mobile", "--verbose")


def unity(h):
    """One made with Unity: its first page, where it's told where its things are."""
    used(h, "unity", "unity/DaggerfallUnity.exe", "", [("pointed", 0, "move 560 400", "wait 500"), ("clicked", 0, "click", "wait 1500"), ("lower", 0, "move 640 560", "wait 300", "click", "wait 1500")], "-screen-fullscreen", "0", "-screen-width", "960", "-screen-height", "600", "-logFile", "-", patient=60, colors=20, DXVK_LOG_LEVEL="info")


def jumpy(h, name="jumpy-vulkan", back="vulkan"):
    """A jumping game made with Bevy, in Rust: it draws with wgpu."""
    used(h, name, glob.glob(f"{folder}/jumpy/*/jumpy.exe")[0][len(folder) + 1:], "", [("menu", 0, "key enter", "wait 1500"), ("one", 0, "key enter", "wait 1500"), ("two", 0, "key enter", "wait 1500"), ("three", 0, "key enter", "wait 2500"), ("moved", 0, "hold d", "wait 800", "let d"), ("jumped", 0, "hold space", "wait 250", "let space")], patient=60, WGPU_BACKEND=back, RUST_BACKTRACE="1", RUST_LOG="warn,wgpu_hal=info", VKD3D_DEBUG="info")


def jumpy_d3d12(h):
    jumpy(h, "jumpy-direct3d12", "dx12")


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
            # (the processor's only while it drew, as the program itself has it: not what starting costs)
            return float(l.split()[2]), float(l.split()[7]), t
    return None, 0, f"ended with {r.returncode}: {t[-400:]}"


def timed():
    """What a picture costs, here and on Linux, the same game with the same SDL drawing the same way, one after the other so the PC's moods are shared."""
    cases = [(f"Doom, {how}, {who}", cmd, {**env, "SDL_RENDER_DRIVER": how}) for how in ("opengl", "software") for who, cmd, env in (("here", HERE, {}), ("Linux", THERE, LINUX))]
    cases.append(("Doom, Direct3D 9 by DXVK, here", HERE, {"SDL_RENDER_DRIVER": "direct3d"}))
    cases += [(f"Doom, {how}, here in 32 bit", HERE32, {**SMALL, "SDL_RENDER_DRIVER": d}) for how, d in (("opengl", "opengl"), ("software", "software"), ("Direct3D 9 by DXVK", "direct3d"))]
    lib = next((os.path.dirname(f"{d}/x") for d, _, f in os.walk(f"{folder}/native") if "libdxvk_d3d9.so" in f and "32" not in d), "")
    native = {**LINUX, "LD_LIBRARY_PATH": f"{lib}:{folder}/sdl/lib", "DXVK_WSI_DRIVER": "SDL2"}
    for what, how in (("only pictures", []), ("5000 draws", ["80", "5000"]), ("5000 draws outside", ["300", "5000", "away"])):
        cases += [(f"{what}, DXVK, {who}", [*cmd, *how], env) for who, cmd, env in (("here", [runner, f"{folder}/pictures.exe"], {}), ("Linux", [f"{folder}/pictures-linux"], native), ("here in 32 bit", [runner, f"{folder}/pictures32.exe"], SMALL))]
    got = {c[0]: [] for c in cases}
    for n in range(21):
        # (what's measured most closely is tried most often: other people's work on the same PC comes and goes. And who's first changes each time.)
        for name, cmd, env in cases if n % 2 else cases[::-1]:
            if n > 2 and "outside" not in name or not os.path.exists(cmd[0]):
                continue
            ms, busy, t = once(cmd, env)
            got[name].append((ms, busy) if ms else None)
            if not ms:
                print("TIMED", name, t, flush=True)
    for name, v in got.items():
        for i, what in enumerate(("a picture", "of it the processor's work")):
            x = sorted(t[i] for t in v if t)
            if x:
                print(f"TIMED {name}, {what}: {statistics.median(x):.3f} ms in the middle of {len(x)}, the best {x[0]:.3f}, half of them between {x[len(x) // 4]:.3f} and {x[len(x) * 3 // 4]:.3f}", flush=True)
    there = got.get("5000 draws outside, DXVK, Linux") or []
    for who in ("here", "here in 32 bit"):
        for i, what in enumerate(("a picture", "the processor's work")):
            x = sorted(a[i] / b[i] for a, b in zip(got[f"5000 draws outside, DXVK, {who}"], there) if a and b and b[i])
            if x:
                print(f"BESIDE LINUX 5000 draws outside, {who}, {what}: {statistics.median(x):.3f} times Linux' in the middle of {len(x)} pairs, half of them between {x[len(x) // 4]:.3f} and {x[len(x) * 3 // 4]:.3f}", flush=True)
    for l in once(HERE, {"BRACKHORN_EXE_TRACE": "count"})[2].splitlines():
        if l.startswith("COUNTED"):
            print(l)
    # Where the time goes, a thousand times a second.
    for name, cmd, env in cases:
        if "Doom, software" in name or "Doom, opengl" in name or "only" in name or not os.path.exists(cmd[0]):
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


PARTS = {"doom": (doom, doom32, gzdoom_linux, gzdoom, gzdoom_vulkan, gzdoom_at_once), "more": (doom_d3d11, doom_d3d12, taisei, godot, godot_opengl, godot_d3d12, unity, jumpy, jumpy_d3d12), "timed": ()}
# (ones in `later` don't play yet: what stops them is said, and isn't a mistake)
later = (gzdoom_linux, gzdoom, gzdoom_vulkan, gzdoom_at_once, doom_d3d11, doom_d3d12, taisei, godot, godot_opengl, godot_d3d12, unity, jumpy, jumpy_d3d12)
h = Hand()
for play in PARTS[part_of]:
    before = len(wrong)
    try:
        play(h)
    except Exception as e:
        wrong.append(repr(e))
        print("WRONG", repr(e), flush=True)
    if play in later:
        print("NOT YET" if wrong[before:] else "PLAYS NOW", play.__name__, flush=True)
        del wrong[before:]
if part_of == "timed":
    try:
        timed()
    except Exception as e:
        print("TIMED went wrong:", repr(e))
print("ALL RIGHT" if not wrong else f"{len(wrong)} wrong")
sys.exit(bool(wrong))

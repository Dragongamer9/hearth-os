"""Uses programs with windows as a person does, on a desktop without a screen (sway), and pictures them.
use.py RUNNER HAND FOLDER OUT   FOLDER: where the .exe files are; OUT: where the pictures go."""
import json, os, subprocess, sys, time

runner, hand, folder, out = sys.argv[1:5]
wrong = []


def sway(*a):
    return json.loads(subprocess.run(["swaymsg", "-r", *a], capture_output=True, text=True).stdout or "null")


class Hand:
    def __init__(self, w, h):
        self.p = subprocess.Popen([hand, str(w), str(h)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)

    def __call__(self, *lines):
        for l in lines:
            self.p.stdin.write(l + "\n")
            self.p.stdin.flush()
            self.p.stdout.readline()
        time.sleep(0.15)


def windows(t=None, seen=None):
    """Every window: its name, where its inside is, and whether it has the keys."""
    t = t or sway("-t", "get_tree")
    seen = [] if seen is None else seen
    if t.get("pid") and t.get("type") in ("con", "floating_con") and t.get("app_id") is not None:
        r, i = t["rect"], t["window_rect"]
        seen.append({"name": t["name"], "app": t["app_id"], "x": r["x"] + i["x"], "y": r["y"] + i["y"], "w": i["width"], "h": i["height"], "on": t["focused"], "id": t["id"]})
    for c in t.get("nodes", []) + t.get("floating_nodes", []):
        windows(c, seen)
    return seen


def shot(name):
    time.sleep(0.25)
    subprocess.run(["grim", f"{out}/{name}.png"], check=False)


def seen(x, y, w, h):
    """What's on the screen there: a function that says a dot's red, green and blue."""
    b = subprocess.run(["grim", "-t", "ppm", "-g", f"{x},{y} {w}x{h}", "-"], capture_output=True).stdout
    _, size, _, dots = b.split(b"\n", 3)
    n = int(size.split()[0])
    return lambda i, j: tuple(dots[(j * n + i) * 3:(j * n + i) * 3 + 3])


def triangle(p, x, y, w, h):
    """The tests' triangle fills that part of the screen: red at the top, green at the right, blue at the left, on dark grey."""
    at = seen(x, y, w, h)
    for i, j in ((3, 3), (w - 4, 3), (3, h - 4), (w - 4, h - 4)):
        if any(abs(c - 51) > 2 for c in at(i, j)):
            p.bad(f"the corner {i} {j} of {w} x {h} is {at(i, j)}")
    for most, i, j in ((0, w // 2, h * 30 // 100), (1, w * 70 // 100, h * 72 // 100), (2, w * 30 // 100, h * 72 // 100)):
        c = at(i, j)
        if c[most] < 150 or any(c[k] > 90 for k in range(3) if k != most):
            p.bad(f"{i} {j} of {w} x {h} is {c}")


def until(what, wait=20):
    end = time.time() + wait
    while time.time() < end and not what():
        time.sleep(0.05)
    return what()


class Program:
    def __init__(self, exe, *args, **env):
        self.exe, self.log = exe, open(f"{out}/{os.path.splitext(os.path.basename(exe))[0]}.txt", "w+")
        self.p = subprocess.Popen([runner, exe, *args], stdout=self.log, stderr=self.log, cwd=folder, env={**os.environ, **env})

    def said(self):
        with open(self.log.name, errors="replace") as f:
            return f.read()

    def window(self, name, wait=8):
        end = time.time() + wait
        while time.time() < end:
            for w in windows():
                if name in (w["name"] or ""):
                    time.sleep(0.2)
                    return next((x for x in windows() if x["id"] == w["id"]), w)
            if self.p.poll() is not None:
                break
            time.sleep(0.1)
        self.bad(f"no window named {name!r}; there are {[w['name'] for w in windows()]}")
        return None

    def gone(self, name, wait=4):
        end = time.time() + wait
        while time.time() < end:
            if not any(name in (w["name"] or "") for w in windows()):
                return
            time.sleep(0.1)
        self.bad(f"{name!r} is still there")

    def says(self, what, wait=3):
        end = time.time() + wait
        while time.time() < end:
            if what in self.said():
                return True
            time.sleep(0.05)
        self.bad(f"never said {what!r}")
        return False

    def bad(self, why):
        line = sys._getframe(2).f_lineno
        wrong.append(f"{os.path.basename(self.exe)}, line {line}: {why}. Its last words: {self.said()[-400:]!r}")
        print("WRONG", wrong[-1], flush=True)

    def end(self, code=0, wait=5):
        try:
            c = self.p.wait(wait)
        except subprocess.TimeoutExpired:
            self.bad("it didn't end")
            self.p.kill()
            return
        if c != code:
            self.bad(f"ended with {c}, not {code}")


def first():
    p = Program("first.exe")
    time.sleep(0.9)
    shot("first")
    p.says("ALL RIGHT")
    p.end()


def draw(h):
    p = Program("draw.exe")
    p.says("ALL RIGHT")
    w = p.window("Drawing")
    if w:
        shot("draw")
        if (w["w"], w["h"]) != (660, 350):
            p.bad(f"it's {w['w']} x {w['h']}")
        sway(f"[con_id={w['id']}]", "kill")
    p.end()


def parts():
    p = Program("parts.exe")
    p.says("ALL RIGHT", 15)
    p.end()


def sketcher(h):
    p = Program("sketcher.exe")
    w = p.window("River house.skt - Sketcher")
    if not w:
        p.p.kill()
        return
    x, y = w["x"], w["y"]
    bar = 32
    shot("sketcher")
    h(f"move {x + 500} {y + 300}", "click")
    p.says(f"press 500 {300 - bar}")
    p.says(f"let go 500 {300 - bar}")
    h("wheel 1")
    p.says("wheel -120")
    h("text aB")
    p.says("char 97\nchar 66")
    # the menu with the mouse, as on the approved picture
    h(f"move {x + 30} {y + 16}", "click", "wait 100", f"move {x + 120} {y + 50}", f"move {x + 120} {y + 32 + 5 + 32 * 3 + 16}", "wait 150")
    shot("menu")
    h(f"move {x + 125} {y + 16}", "wait 150", f"move {x + 180} {y + 32 + 5 + 32 + 9 + 16}", "wait 400")
    shot("menu-view")
    h("key esc", "key esc", "key esc", "wait 100")
    # with the keys: Alt V G
    h("key alt+v", "wait 200", "key g")
    p.says("command 120 0")
    h("key ctrl+g")
    p.says("command 120 1")
    shot("no-grid-and-back")
    # a list that drops down
    h(f"move {x + 300} {y + bar + 22}", "click", "wait 200", f"move {x + 300} {y + bar + 130}", "wait 100")
    shot("drop-down")
    h("click")
    p.says("command 301 1")
    h(f"move {x + 400} {y + bar + 22}", "click")
    p.says("command 302 0")
    shot("after-check")
    # the other button's menu
    h(f"move {x + 600} {y + 200}", "right", "wait 200")
    shot("menu-here")
    h(f"move {x + 640} {y + 205 + 16}", "click")
    p.says("picked 401")
    # a dialog, typed in
    h("key alt+d", "wait 200", "key s", "wait 300")
    d = p.window("Drawing settings")
    if d:
        shot("dialog")
        h("text Mill", "key tab", "key ctrl+end", "key enter", "text and a dog", "wait 100", "key alt+c", "key down", "key tab", "key down", "key tab", "key right", "key tab", "key space", "key tab", "text pass", "wait 200")
        shot("dialog-typed")
        h("key enter")
        p.says("settings name=Mill notes=Two windows//A red door//and a dog color=Roof green layer=2 corner=2 green=0 secret=pass")
        p.says("ended 1")
        p.gone("Drawing settings")
    h("key alt+d", "wait 200", "key s", "wait 300", "key esc")
    p.says("ended 2")
    # boxes that ask
    h("key ctrl+n", "wait 400")
    if p.window("Sketcher"):
        shot("question")
        h("key n")
        p.says("answer 7")
    h("key alt+h", "wait 200", "key a", "wait 300")
    a = p.window("About Sketcher")
    if a:
        shot("about")
        h(f"move {a['x'] + a['w'] - 60} {a['y'] + a['h'] - 36}", "click")
        p.says("answer 2")
    # bigger, and back
    sway(f"[con_id={w['id']}]", "resize set 900 600")
    time.sleep(0.5)
    shot("smaller")
    w = p.window("River house.skt - Sketcher")
    if w:
        p.says(f"size {w['w']} {w['h'] - bar}")
        sway(f"[con_id={w['id']}]", "kill")
    p.says("close")
    p.end(7)


def keys(h):
    """DirectInput's keyboard and mouse, as a game has them."""
    p = Program("keys.exe")
    w = p.window("Keys and mouse")
    if not w:
        p.p.kill()
        return
    p.says("ready")
    x, y = w["x"] + 100, w["y"] + 100
    h(f"move {x} {y}", "wait 200", f"move {x + 40} {y - 25}", "wait 200")
    # (the first one is from wherever the mouse was before)
    at = [tuple(map(int, l.split()[1:])) for l in p.said().splitlines() if l.startswith("moved")]
    first, last = at[0] if len(at) > 1 else (0, 0, 0), at[-1] if at else (0, 0, 0)
    if (last[0] - first[0], last[1] - first[1], last[2]) != (40, -25, 0):
        p.bad(f"the mouse went 40 right and 25 up, not {at}")
    h("key a")
    p.says("key 1e down\nkey 1e up")
    p.says("rang")
    h("hold shift", "wait 200")
    p.says("held 2a yes")
    h("key right", "let shift", "wait 200")
    p.says("key cd down\nkey cd up\nkey 2a up")
    p.says("held 2a no")
    h("down", "wait 200", "up", "right", "wait 200")
    p.says("button 0 down")
    p.says("button 0 up\nbutton 1 down\nbutton 1 up")
    h("wheel 1", "wait 200")
    p.says(f"moved {last[0]} {last[1]} -120")
    sway(f"[con_id={w['id']}]", "kill")
    p.says("released 0 0")
    p.says("ALL RIGHT")
    if "WRONG" in p.said():
        p.bad("it found something wrong")
    p.end(77)


def look(h):
    """Looking around in a game: the mouse goes far beyond the screen, and its pointer nowhere. Each way games do it."""
    for way in ("raw", "middle", "direct", "only"):
        p = Program("look.exe", way)
        w = p.window("Looking around")
        if not w:
            p.p.kill()
            continue
        mx, my = w["x"] + w["w"] // 2, w["y"] + w["h"] // 2
        h(f"move {mx} {my}", "wait 300", "key g", "wait 400")
        p.says("go")
        h(*["by 100 -30"] * 60, "wait 300")
        p.says("went 6000 -1800")
        # (the desktop's own pointer is where it was: a click still arrives in the window)
        h("click", "wait 100")
        p.says("button")
        shot(f"look-{way}")
        # let go of: the pointer moves again, and is where the program left it
        h("key f", "wait 300")
        p.says("free")
        h(f"move {w['x'] + 50} {w['y'] + 60}", "wait 200")
        p.says("at 50 60")
        h("key g", "wait 300")
        # another window in front: nothing is held
        o = Program("first.exe")
        time.sleep(0.9)
        o.end()
        sway(f"[con_id={w['id']}]", "focus")
        time.sleep(0.3)
        sway(f"[con_id={w['id']}]", "kill")
        p.says("ALL RIGHT")
        if "WRONG" in p.said():
            p.bad("it found something wrong")
        p.end(77)
        os.rename(p.log.name, f"{out}/look-{way}.txt")
    p = Program("look.exe", "box")
    w = p.window("Looking around")
    if not w:
        p.p.kill()
        return
    h(f"move {w['x'] + 20} {w['y'] + 20}", "wait 300", "key g", "wait 400")
    # (it was outside: now it's at the nearest place in it)
    p.says("at 100 100")
    h(*["by 50 40"] * 20, "wait 300")
    at = [tuple(map(int, l.split()[1:])) for l in p.said().splitlines() if l.startswith("at ")][-1]
    if not (290 <= at[0] < 300 and 190 <= at[1] < 200):
        p.bad(f"it should be kept at the corner 299 199, and is at {at}")
    h("key f", "wait 200", "by 60 50", "wait 200")
    now = [tuple(map(int, l.split()[1:])) for l in p.said().splitlines() if l.startswith("at ")][-1]
    if now != (at[0] + 60, at[1] + 50):
        p.bad(f"let go at {at} and moved 60 50, it's at {now}")
    # put somewhere while it's seen: the real one goes there too
    h("key p", "wait 300", "by 7 3", "wait 200")
    p.says("at 250 120")
    p.says("at 257 123")
    sway(f"[con_id={w['id']}]", "kill")
    p.says("ALL RIGHT")
    if "WRONG" in p.said():
        p.bad("it found something wrong")
    p.end(77)


def lists(h):
    """A list with columns, tabs and a row of buttons, used with the mouse and the keys."""
    p = Program("lists.exe")
    w = p.window("Sketches", 15)
    if not w:
        p.p.kill()
        return
    p.says("checked")
    if "WRONG" in p.said():
        p.bad("its own checks: " + " / ".join(l for l in p.said().splitlines() if "WRONG" in l))
    x, y = w["x"], w["y"]
    shot("lists")
    # where the list begins: under the buttons, the tabs and the names of its columns
    list_x, row = x + 14, 24
    first = None
    at = seen(x, y, w["w"], w["h"])
    # (a row's own picture tells where the rows are: the first one, sorted by name, is a sketch: blue)
    for j in range(60, 300):
        if any(at(i, j)[2] > 150 and at(i, j)[0] < 90 for i in range(20, 90)):
            first = j + 7
            break
    if first is None:
        p.bad("no row with its picture")
        sway(f"[con_id={w['id']}]", "kill")
        p.end(77)
        return
    line = lambda k: y + first + round(k * size)
    # (how high a row is: to the next blue one)
    size = 24
    h(f"move {list_x + 120} {y + first}", "click", "wait 150")
    p.says("picked 0")
    shot("lists-picked")
    # (the names of the columns are still there when only the list was painted again)
    names = seen(list_x, y + first - 36, 200, 20)
    if not any(max(names(i, j)) > 110 for i in range(4, 60) for j in range(20)):
        p.bad("the columns' names are gone")
    h("hold shift", "key down", "key down", "let shift", "wait 150")
    p.says("picked 1")
    p.says("picked 2")
    h("key down", "wait 100")
    p.says("left 0")
    p.says("picked 3")
    h("text bu", "wait 150")
    p.says("picked 1")
    h(f"move {list_x + 120} {y + first}", "twice", "wait 150")
    p.says("open 0")
    h("right", "wait 100")
    p.says("right 0")
    # its check, then the names of the columns: a click sorts
    h(f"move {list_x + 13} {y + first}", "click", "wait 150")
    p.says("check 0 1")
    h(f"move {list_x + 300} {y + first - 26}", "wait 100", "click", "wait 150")
    p.says("sorted by 1 up")
    h("click", "wait 150")
    p.says("sorted by 1 down, first Kitchen.skt")
    shot("lists-by-size")
    # wider, by its edge; then to another place
    h(f"move {list_x + 260} {y + first - 26}", "down", f"move {list_x + 280} {y + first - 26}", f"move {list_x + 320} {y + first - 26}", "up", "wait 150")
    h(f"move {list_x + 380} {y + first - 26}", "down", f"move {list_x + 300} {y + first - 26}", f"move {list_x + 60} {y + first - 26}", "wait 100")
    p.says("column 0 is 320 wide")
    shot("lists-moving")
    h("up", "wait 150")
    p.says("column 1 to 0")
    shot("lists-moved")
    h(f"move {list_x + 60} {y + first - 26}", "down", f"move {list_x + 200} {y + first - 26}", f"move {list_x + 440} {y + first - 26}", "up", "wait 150")
    p.says("column 1 to 1")
    # a name written where it stands
    h(f"move {list_x + 120} {y + first}", "click", "wait 900", "click", "wait 900")
    shot("lists-renaming")
    h("text Big kitchen", "key enter", "wait 150")
    p.says("renamed Big kitchen")
    # a tip, then the other views
    h(f"move {x + 30} {y + 20}", "wait 900")
    shot("lists-tip")
    h("click", "wait 100")
    p.says("command 10")
    bar_end = None
    for i in range(w["w"] - 1, 0, -1):
        # (the last button is where the row's last lines are)
        if any(max(at(i, j)) > 150 for j in range(10, 30)):
            bar_end = i
            break
    step = 32
    for name, k in (("small", 0), ("icons", 1), ("list", 2), ("details", 3)):
        h(f"move {x + bar_end - 6 - k * step} {y + 20}", "click", f"move {x + 400} {y + w['h'] - 60}", "wait 250")
        shot(f"lists-{name}")
    p.says("command 23")
    p.says("command 22")
    p.says("command 21")
    p.says("command 20")
    # the other pages
    h(f"move {x + 160} {y + 62}", "click", "wait 250")
    p.says("tab 1")
    shot("lists-million")
    h(f"move {x + 300} {y + 250}", "click", "key end", "wait 250")
    shot("lists-million-end")
    sway(f"[con_id={w['id']}]", "resize set 420 400")
    time.sleep(0.5)
    shot("lists-small-window")
    sway(f"[con_id={w['id']}]", "kill")
    p.says("ALL RIGHT")
    p.end(77)


def mixer(h):
    """Sliders, the small arrows beside a number, and a strip with bands."""
    p = Program("mixer.exe")
    w = p.window("Mixer", 15)
    if not w:
        p.p.kill()
        return
    p.says("checked")
    if "WRONG" in p.said():
        p.bad("its own checks: " + " / ".join(l for l in p.said().splitlines() if "WRONG" in l))
    x, y = w["x"], w["y"]

    def place(name):
        """Where the program last said that is, on the screen: its left, top, right and bottom."""
        l = [l for l in p.said().splitlines() if l.startswith(name + " at ")][-1]
        a = [int(v) for v in l.split(" at ")[1].split()]
        return a[0] + x, a[1] + y, a[2] + x, a[3] + y

    def middle(name):
        a = place(name)
        return (a[0] + a[2]) // 2, (a[1] + a[3]) // 2

    last = lambda who: [l for l in p.said().splitlines() if l.startswith(who + " ")][-1]
    h("move 1200 700", "wait 200")
    shot("mixer")
    # taken and moved, with its number over it
    kx, ky = middle("knob volume")
    h(f"move {kx} {ky}", "down", f"move {kx + 40} {ky}", f"move {kx + 80} {ky}", "wait 200")
    shot("mixer-held")
    h("up", "wait 150")
    p.says("volume drag")
    p.says("volume put")
    if not 66 <= int(last("volume").split()[-1]) <= 73:
        p.bad(f"80 dots of 276 from 40 isn't {last('volume')}")
    nx, _ = middle("knob volume")
    if abs(nx - kx - 80) > 2:
        p.bad(f"the knob went {nx - kx} instead of 80")
    # a click beside it, the keys, the wheel
    h(f"move {x + 30} {ky}", "click", "wait 150")
    p.says("volume page less")
    now = int(last("volume").split()[-1])
    h("key right", "key right", "wait 100")
    p.says(f"volume more {now + 2}")
    h("key home", "wait 100")
    p.says("volume first 0")
    h("key end", "wait 100")
    p.says("volume last 100")
    h("wheel -1", "wait 100")
    p.says("volume less 99")
    bx, by = middle("knob balance")
    h(f"move {bx} {by}", "click", "wait 100", "key left", "wait 100")
    p.says("balance less -1")
    kx, ky = middle("knob up")
    h(f"move {kx} {ky}", "down", f"move {kx} {ky + 30}", f"move {kx} {ky + 400}", "up", "wait 150")
    p.says("up put 10")
    shot("mixer-moved")
    # a number: one more, held down, and typed
    l, t, r, b = place("arrows more")
    h(f"move {(l + r) // 2} {t + 7}", "click", "wait 100", "click", "wait 100")
    p.says("more is 1000")
    shot("mixer-number")
    h("key up", "wait 100")
    p.says("more is 1001")
    h("down", "wait 1200", "up", "wait 100")
    if int(last("more is").split()[-1]) < 1006:
        p.bad("held down it didn't go on")
    h("key home", "hold shift", "key end", "let shift", "text 4999", "key up", "wait 100")
    p.says("more is 5000")
    h("key up", "key down", "wait 100")
    p.says("more is 4999")
    l, t, r, b = place("arrows hex")
    h(f"move {(l + r) // 2} {t + 7}", "click", "wait 60", "click", "wait 60", "click", "wait 100")
    p.says("hex is 18")
    p.says("hex says no at 18")
    l, t, r, b = place("arrows turn")
    h(f"move {l + 10} {(t + b) // 2}", "click", "wait 100")
    p.says("turn is 3")
    h(f"move {r - 10} {(t + b) // 2}", "click", "wait 100")
    p.says("turn is 0")
    # the strip: a button in it, a band made narrower, then past the other, then into the next row
    l, t, r, b = place("band 1")
    h(f"move {l + 30} {(t + b) // 2}", "click", "wait 100")
    p.says("command 10")
    l, t, r, b = place("band 2")
    h(f"move {l + 7} {(t + b) // 2}", "down", f"move {l - 50} {(t + b) // 2}", f"move {l - 120} {(t + b) // 2}", "up", "wait 250")
    p.says("takes 2")
    p.says("other order")
    shot("mixer-narrow")
    n = place("band 2")
    if abs(n[0] - l + 120) > 9:
        p.bad(f"the band went {n[0] - l} instead of -120")
    h(f"move {n[0] - 9} {(t + b) // 2}", "click", "wait 150")
    p.says("what's missing in 1, data 7")
    h(f"move {n[0] + 7} {(t + b) // 2}", "down", f"move {n[0] - 40} {(t + b) // 2}", f"move {x - 20} {(t + b) // 2}", f"move {x - 30} {(t + b) // 2}", "up", "wait 250")
    if place("band 2")[0] != x or place("band 1")[0] <= x:
        p.bad("the two bands didn't change places")
    shot("mixer-other-order")
    l, t, r, b = place("band 3")
    a = place("band 1")
    h(f"move {a[0] + 7} {(a[1] + a[3]) // 2}", "down", f"move {a[0] + 7} {(t + b) // 2}", f"move {a[0] + 9} {(t + b) // 2}", "up", "wait 250")
    if place("band 1")[1] <= place("band 2")[1] or place("band 1")[1] != place("band 3")[1]:
        p.bad("the band isn't in the next row")
    shot("mixer-next-row")
    sway(f"[con_id={w['id']}]", "resize set 480 380")
    time.sleep(0.5)
    shot("mixer-small-window")
    sway(f"[con_id={w['id']}]", "kill")
    p.says("ALL RIGHT")
    p.end(77)


LIGHT = f"{folder}/light"


def asking(mode, name, **env):
    """Opens one of the windows that ask, and gives the program and its window."""
    p = Program("asks.exe", mode, **env)
    w = p.window(name, 10)
    if not w:
        p.p.kill()
    return p, w


def asked(p, mode, light=False):
    """It's over: what it found wrong itself, and its words kept under their own name."""
    p.says("ALL RIGHT")
    if "WRONG" in p.said():
        p.bad("its own checks: " + " / ".join(l for l in p.said().splitlines() if "WRONG" in l))
    p.end(77)
    os.rename(p.log.name, f"{out}/asks-{mode}.txt")


def asks(h):
    """Windows that ask something: a color, a font, a printer, the paper, and the task dialog."""
    os.makedirs(f"{LIGHT}/brackhorn", exist_ok=True)
    with open(f"{LIGHT}/brackhorn/colors.json", "w") as f:
        json.dump({"surface": "#ffffff", "primary_container": "#f7630c"}, f)
    h("move 1260 780", "wait 100")
    # a desktop that answers for files, and a place for printers
    bus = subprocess.Popen(["dbus-daemon", "--session", "--nofork", "--print-address=1"], stdout=subprocess.PIPE, text=True)
    env = {"DBUS_SESSION_BUS_ADDRESS": bus.stdout.readline().strip()}
    answer, log = f"{folder}/answer", f"{out}/portal.txt"
    open(log, "w").close()
    door = subprocess.Popen(["/usr/bin/python3", "portal.py", answer, log], stdout=subprocess.PIPE, text=True, env={**os.environ, **env})
    if door.stdout.readline().strip() != "ready":
        wrong.append("the tests' own file window didn't start")

    p, w = asking("color", "Color")
    if w:
        x, y = w["x"], w["y"]
        shot("ask-color")
        h(f"move {x + 33} {y + 111}", "click", "wait 100")
        shot("ask-color-red")
        h(f"move {x + 300} {y + 200}", "down", f"move {x + 400} {y + 100}", f"move {x + 460} {y + 80}", "up", f"move {x + 542} {y + 150}", "click", "wait 100")
        shot("ask-color-any")
        h(f"move {x + 480} {y + 239}", "click", "key home", "hold shift", "key end", "let shift", "text 3366CC", "wait 100", "key alt+a", "wait 100")
        shot("ask-color-own")
        h(f"move {x + 410} {y + 384}", "click")
        p.says("hook begins with 1")
        p.says("color 1 3366cc own cc6633")
        asked(p, "color")

    p, w = asking("font", "Font")
    if w:
        x, y = w["x"], w["y"]
        shot("ask-font")
        h("text Liberation Sans", "key alt+s", "text 18", "key alt+u", "key alt+y", "key down", "wait 150")
        shot("ask-font-other")
        h(f"move {x + 398} {y + 388}", "click")
        p.says("font 1 Liberation Sans -24 weight 700 italic 1 under 1 size 180 type 2300 color 008000")
        asked(p, "font")

    pdf = f"{out}/printed.pdf"
    if os.path.exists(pdf):
        os.remove(pdf)
    with open(answer, "w") as f:
        f.write(pdf)
    p, w = asking("print", "Print", **env)
    if w:
        shot("ask-print")
        h("key alt+w", "key alt+g", "key tab", "text 2", "key tab", "text 5", "wait 100")
        shot("ask-print-some")
        h("key enter")
        p.says("printer Save as PDF")
        p.says("print 1 on Save as PDF, sideways, paper 1, pages from 2 to 5, copies 1")
        p.says("begun yes", 10)
        p.says("ended 1", 20)
        asked(p, "print")
        printed(p, pdf)
        if "save|Save as PDF|file|Two pages.pdf|" not in open(log).read():
            p.bad(f"the desktop was asked {open(log).read()!r}")
    # a printer that isn't there: what would go to it is kept
    office = f"{folder}/office"
    os.makedirs(office, exist_ok=True)
    for name, text in (("lpstat", 'case "$1" in -e) echo Office;; -d) echo "system default destination: Office";; esac'), ("lp", f'echo "$@" > {office}/asked; cat > {office}/paper.pdf')):
        with open(f"{office}/{name}", "w") as f:
            f.write("#!/bin/sh\n" + text + "\n")
        os.chmod(f"{office}/{name}", 0o755)
    p, w = asking("print", "Print", PATH=f"{office}:{os.environ['PATH']}", **env)
    if w:
        h("key alt+c", "text 2", "key alt+b", "wait 100")
        shot("ask-print-office")
        h("key enter")
        p.says("usual Office")
        p.says("print 1 on Office, upright, paper 1, pages all 1 to 3, copies 2")
        asked(p, "print-office")
        said = open(f"{office}/asked").read() if os.path.exists(f"{office}/asked") else "nothing"
        if "-d Office -t Two pages -n 1 -o sides=two-sided-long-edge" not in said:
            p.bad(f"lp was asked {said!r}")

    p, w = asking("page", "Page setup")
    if w:
        shot("ask-page")
        h("key alt+l", "text 0.1", "key enter", "wait 300")
        if p.window("Print"):
            shot("ask-page-too-close")
            h("key enter", "wait 200")
        h("key alt+l", "text 1.5", "key alt+w", "wait 100")
        shot("ask-page-sideways")
        h("key enter")
        p.says("page 1 11000 x 8500 edges 1500 1000 1250 500")
        asked(p, "page")

    p, w = asking("task", "River house")
    if w:
        p.says("created")
        p.says("three times", 6)
        shot("ask-task")
        h("hold shift", "key tab", "key tab", "let shift", "key enter", "wait 100")
        p.says("link more")
        h("key tab", "key down", "wait 50")
        p.says("choice 202")
        h("key tab", "key tab", "key tab", "key tab", "key space", "wait 150")
        p.says("open 1")
        h("key tab", "key space", "wait 100")
        p.says("check 1")
        shot("ask-task-open")
        h("key enter", "wait 400")
        p.says("button 101")
        p.says("second page")
        shot("ask-task-second")
        h("key enter")
        p.says("button 7")
        p.says("destroyed")
        p.says("task 0 button 7 choice 0 check 0")
        asked(p, "task")
    p, w = asking("plain", "Sketcher")
    if w:
        shot("ask-plain")
        h("key enter")
        p.says("plain 0 button 6")
        asked(p, "plain")
    for mode, name in (("color", "Color"), ("font", "Font"), ("print", "Print"), ("page", "Page setup"), ("task", "River house"), ("plain", "Sketcher"), ("fields", "Asks")):
        p, w = asking(mode, name, XDG_STATE_HOME=LIGHT, **env)
        if mode == "task" and w:
            p.says("three times", 6)
        if mode == "fields" and w:
            h("key f4")
        shot(f"ask-{mode}-light")
        p.p.kill()
        p.p.wait()
        time.sleep(0.3)
    door.kill()
    bus.kill()


def printed(p, name):
    """The two pages that were printed: how big they are, and the square on each."""
    import re, struct, zlib
    if not os.path.exists(name):
        p.bad("nothing was printed")
        return
    b = open(name, "rb").read()
    if b.count(b"/MediaBox [0 0 792.00 612.00]") != 2:
        p.bad("there aren't two sheets of Letter on their side")
    pages = re.findall(rb"/Width (\d+) /Height (\d+) /ColorSpace /Device(\w+) [^\n]*/Length (\d+) >>\nstream\n", b)
    at = [m.end() for m in re.finditer(rb"/Filter /FlateDecode /Length \d+ >>\nstream\n", b)]
    for i, (w, e, kind, n) in enumerate(pages):
        w, e, z = int(w), int(e), 3 if kind == b"RGB" else 1
        dots = zlib.decompress(b[at[i]:at[i] + int(n)])
        o = (1050 * w + 450) * z
        if tuple(dots[o:o + z]) != ((247, 99, 12) if i == 0 else (0,)):
            p.bad(f"the square on page {i + 1} is {tuple(dots[o:o + z])}")
        if not any(dots[(y * w + 300) * z + k] < 90 for y in range(300, 600) for k in range(0, 900 * z, z)):
            p.bad(f"page {i + 1} has no letters")
        # (every fourth dot, as a picture to look at)
        rows = b"".join(b"\0" + b"".join(dots[(y * w + x) * z:(y * w + x) * z + z] for x in range(0, w - 3, 4)) for y in range(0, e - 3, 4))
        part = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
        with open(f"{out}/printed-{i + 1}.png", "wb") as f:
            f.write(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", len(range(0, w - 3, 4)), len(range(0, e - 3, 4)), 8, 2 if z == 3 else 0, 0, 0, 0)) + part(b"IDAT", zlib.compress(rows)) + part(b"IEND", b""))


def fields(h):
    """Fields for dates, times, keys and addresses, a month, and text with links."""
    p, w = asking("fields", "Asks")
    if not w:
        return
    x, y = w["x"], w["y"]
    p.says("checked")
    h("move 1260 780", "wait 100")
    shot("fields")
    h("text 2", "wait 100")
    p.says("day 2027-02-28")
    h("key right", "text 14", "wait 100")
    p.says("day 2027-02-14")
    h("key up", "wait 50", "key f4", "wait 200")
    p.says("day 2027-02-15")
    p.says("day drops")
    shot("fields-month")
    h("key right", "key down", "wait 100", "key enter", "wait 150")
    p.says("day 2027-02-23")
    p.says("day shuts")
    h(f"move {x + 157} {y + 34}", "click", "wait 300", "key pagedown", "wait 100")
    p.says("day 2027-03-23")
    h("key esc", "wait 150")
    if p.said().count("day shuts") != 2 or "day 2027-02-23" not in p.said().split("day 2027-03-23")[-1]:
        p.bad("Esc didn't bring the day back")
    h(f"move {x + 30} {y + 74}", "click", "wait 50", "text 4:30", "key right", "key right", "text a", "wait 100")
    p.says("hour 2027-01-31 04:30:09")
    h(f"move {x + 160} {y + 67}", "click", "wait 100")
    p.says("hour 2027-01-31 16:30:09")
    h(f"move {x + 206} {y + 74}", "click", "wait 100")
    p.says("maybe 20")
    h("click", "wait 100")
    p.says("maybe none")
    h(f"move {x + 34} {y + 114}", "click", "key up", "wait 100")
    p.says("own 2027-04-30")
    at = [l for l in p.said().splitlines() if l.startswith("the 20th at")][0].split()
    h(f"move {x + int(at[3])} {y + int(at[4])}", "click", "wait 100")
    p.says("picked 1/20 to 1/20")
    h("hold shift", "key right", "key right", "let shift", "wait 100")
    p.says("moved 1/20 to 1/22")
    h("move 1260 780", "wait 100")
    shot("fields-used")
    h(f"move {x + 600} {y + 36}", "click", "wait 150")
    shot("fields-year")
    h(f"move {x + 60} {y + 164}", "click", "key ctrl+j", "wait 100")
    p.says("keys 24a")
    h("key j", "wait 100")
    p.says("keys 64a")
    h(f"move {x + 210} {y + 164}", "click", "key end", "key back", "text 250", "wait 100")
    p.says("net 4 c0a80063")
    h("key tab", "wait 50", "key enter", "wait 50")
    p.says("part 3 is 99")
    p.says("link 0 book")
    h("key tab", "wait 50", "key enter", "wait 100")
    p.says("link 1  https://brackhorn.example/fields")
    shot("fields-end")
    sway(f"[con_id={w['id']}]", "kill")
    asked(p, "fields")


def puttygen(h):
    """PuTTY's key maker: a real program, as its maker publishes it."""
    if not os.path.exists(f"{folder}/real/puttygen.exe"):
        return
    p = Program(f"{folder}/real/puttygen.exe")
    w = p.window("PuTTY Key Generator")
    if not w:
        p.p.kill()
        return
    shot("puttygen")
    h("key alt+g", "wait 200")
    h(*[f"move {w['x'] + 60 + i * 37 % 500} {w['y'] + 70 + i * 23 % 120}" for i in range(620)])
    time.sleep(5)
    shot("puttygen-key")
    sway(f"[con_id={w['id']}]", "kill")
    time.sleep(0.5)
    shot("puttygen-closing")
    h("key enter")
    p.end()


def veil(h):
    """Windows one sees through, on the test desktop's brown: what's seen in the middle and in the corner, and where the mouse stops."""
    brown = (0x2a, 0x1a, 0x18)
    mix = lambda c, a: tuple(round(c[i] * a / 255 + brown[i] * (255 - a) / 255) for i in range(3))
    blue = (0, 120, 200)
    for kind, middle, corner, stops in (("half", mix((200, 0, 0), 128), mix((200, 0, 0), 128), "both"), ("hole", brown, blue, "corner"), ("disc", mix((255, 255, 255), 200), brown, "middle"), ("shape", blue, brown, "middle")):
        h("move 20 20")                     # (the arrow of the one before would be on the picture)
        p = Program("veil.exe", kind)
        w = p.window(f"See-through {kind}")
        if not w:
            p.p.kill()
            continue
        p.says(f"{kind} 1")
        p.says({"half": "before 0", "hole": "after 1 ff00 0 1", "disc": "and not both 0", "shape": "shape 1"}[kind])
        shot(f"veil-{kind}")
        at = seen(w["x"], w["y"], w["w"], w["h"])
        for name, want, x, y in (("middle", middle, w["w"] // 2, w["h"] // 2), ("corner", corner, 6, 6)):
            got = at(x, y)
            if any(abs(a - b) > 3 for a, b in zip(got, want)):
                p.bad(f"{kind}: the {name} is {got}, not {want}")
            before = p.said().count("press")
            h(f"move {w['x'] + x} {w['y'] + y}", "click", "wait 150")
            if (p.said().count("press") > before) != (stops in (name, "both")):
                p.bad(f"{kind}: a click on the {name} {'did not arrive' if stops in (name, 'both') else 'did not go through'}")
        sway(f"[con_id={w['id']}]", "focus")
        h("wait 200", "text x")
        p.end(7)


def putty(h):
    if not os.path.exists(f"{folder}/real/putty.exe"):
        return
    p = Program(f"{folder}/real/putty.exe")
    w = p.window("PuTTY Configuration")
    if w:
        shot("putty")
        h(f"move {w['x'] + 60} {w['y'] + 90}", "click", "wait 200", "key down", "key down", "wait 200")
        shot("putty-other")
        h("key esc")
    p.end(0)
    # and talking to somebody: what comes is shown, what's typed arrives
    import socket, threading
    there = socket.socket()
    there.bind(("127.0.0.1", 0))
    there.listen(1)
    got = []

    def other():
        c, _ = there.accept()
        c.sendall(b"Welcome to the other side.\r\n\x1b[1;32mgreen\x1b[0m \x1b[1;33myellow\x1b[0m \x1b[44m blue \x1b[0m \x1b[4munderlined\x1b[0m\r\n\xe2\x94\x8c\xe2\x94\x80\xe2\x94\x80\xe2\x94\x90 caf\xc3\xa9\r\n$ ")
        while True:
            b = c.recv(100)
            if not b:
                return
            got.append(b)
            c.sendall(b)

    threading.Thread(target=other, daemon=True).start()
    p = Program(f"{folder}/real/putty.exe", "-raw", "127.0.0.1", "-P", str(there.getsockname()[1]))
    w = p.window("PuTTY")
    if w:
        h("text echo hello", "key enter", "wait 500")
        shot("putty-connected")
        # one cursor, and none left where it was
        at = seen(w["x"], w["y"], w["w"], w["h"])
        n = sum(at(i, j) == (0, 255, 0) for i in range(w["w"]) for j in range(w["h"]))
        if not 60 <= n <= 160:
            p.bad(f"{n} dots are as green as a cursor: one has about 120")
        if b"echo hello" not in b"".join(got):
            p.bad(f"what was typed didn't arrive: {got}")
        sway(f"[con_id={w['id']}]", "kill")
        time.sleep(0.6)
        shot("putty-closing")
        h("key enter")
    p.end(0)


def links(space):
    """The shortcuts an installer wrote into the program's own place: what the desktop's Start gets is made out of these by brackhorn-programs."""
    return sorted(f"{d[len(space) + 1:]}/{f}" for d, _, fs in os.walk(space) for f in fs if f.endswith(".lnk"))


def clear():
    for w in windows():
        sway(f"[con_id={w['id']}]", "kill")
    time.sleep(0.5)


def files():
    import glob
    trash = os.path.expanduser("~/.local/share/Trash")
    subprocess.run(["rm", "-rf", trash])
    p = Program("files.exe")
    if p.says("look", 20):
        time.sleep(0.4)
        shot("files")
    p.says("ALL RIGHT", 8)
    p.end()
    there, info = f"{trash}/files/to the trash \u00e9.txt", f"{trash}/info/to the trash \u00e9.txt.trashinfo"
    if not os.path.exists(there) or open(there).read() != "thrown away" or "to%20the%20trash%20%C3%A9.txt" not in open(info).read():
        p.bad(f"the Trash doesn't have it: {glob.glob(trash + '/*/*')}")


def props():
    """Property pages: behind tabs, and as a wizard."""
    p = Program("props.exe")
    for say, name in (("look", "props"), ("look again", "props-other"), ("look wizard", "props-wizard")):
        if p.says(say, 12):
            time.sleep(0.3)
            shot(name)
    p.says("ALL RIGHT", 15)
    p.end()


def dragging(h):
    """Things dragged out of a program, through the desktop, and into one: what's over a part of it is told all the way, and what falls arrives once."""
    p = Program("drag.exe")
    w = p.window("Dragging")
    if w and p.says("ready"):
        def go(a, b, *more):
            said = len(p.said())
            h(f"move {w['x'] + a[0]} {w['y'] + a[1]}", "wait 60", "down", "wait 200", *[f"move {w['x'] + a[0] + (b[0] - a[0]) * i // 10} {w['y'] + a[1] + (b[1] - a[1]) * i // 10}" for i in range(11)], "wait 250", *more)
            return lambda *all: [x for x in all if not until(lambda: x in p.said()[said:], 5) and not p.bad(f"{x!r} is missing")]
        file, text, note, taker, lower = (110, 45), (110, 125), (110, 205), (355, 75), (355, 190)
        says = go(file, taker)
        says("enter files may 3 keys 1", "over, where the mouse is")
        if "drop" in p.said():
            p.bad("it was let go too early")
        shot("dragging")
        h("up")
        says("drop, keys 0", "file C:\\dragged \u00e9.txt with dragged", "dragged 40100 effect 1, looked 1, asked 1, button 0")
        go(text, taker, "up")("enter text may 3", "text Dragged text, caf\u00e9^$and its second line", "dragged 40100 effect 2, looked 1, asked 1")
        go(note, taker, "up")("enter ours may 4", "note ours alone", "dragged 40100 effect 4")
        go(file, lower, "up")("message with 1, in the field", "file C:\\dragged \u00e9.txt with dragged", "dragged 40100 effect 1")
        # over it and away again
        says = go(file, taker)
        says("enter files")
        h(*[f"move {w['x'] + 355 - i * 24} {w['y'] + 75}" for i in range(11)], "wait 200", "up")
        says("leave", "dragged 40101 effect 0, looked 1, asked 0")
        sway(f"[con_id={w['id']}]", "kill")
        p.says("revoked 0 80040100")
        if "WRONG" in p.said():
            p.bad("it says so itself")
    p.end()


def installer(h):
    """7-Zip's own installer, as its maker publishes it: it really installs, what it installed works and is in its Start menu, and it's taken off again."""
    exe = f"{folder}/real/7z-setup.exe"
    if not os.path.exists(exe):
        return
    space = f"{folder}/installed"
    env = {"BRACKHORN_SPACE": space, "BRACKHORN_EXE_LOG": "1"}
    there = f"{space}/C/Program Files (x86)/7-Zip"
    p = Program(exe, **env)
    if not p.window("7-Zip"):
        p.p.kill()
        return
    shot("installer")
    h("key enter")
    entry = lambda: [l for l in links(space) if l.endswith("7-Zip File Manager.lnk")]
    if not until(lambda: os.path.exists(f"{there}/Uninstall.exe") and entry()):
        p.bad(f"it didn't install: there's {os.listdir(there) if os.path.isdir(there) else 'no folder'}, and {links(space)} in its Start menu")
    time.sleep(0.5)
    shot("installer-done")
    h("key enter")
    try:
        p.p.wait(3)
    except subprocess.TimeoutExpired:
        h("key esc")
    p.end(0)
    if not os.path.exists(f"{there}/7z.exe"):
        return
    with open(f"{space}/registry/machine.reg", errors="replace") as f:
        if "7-Zip" not in f.read():
            p.bad("nothing about it in the registry")
    print("7-Zip's shortcuts:", links(space))
    print("7zFM needs:", subprocess.run([runner, "--can", f"{there}/7zFM.exe"], capture_output=True, text=True).stdout.replace("\n", " "))
    # what it installed works
    with open(f"{folder}/words.txt", "w") as f:
        f.write("".join(f"{i} words\n" for i in range(20000)))
    r = subprocess.run([runner, f"{there}/7z.exe", "a", "words.7z", "words.txt"], cwd=folder, env={**os.environ, **env}, capture_output=True, text=True, timeout=60)
    os.rename(f"{folder}/words.txt", f"{folder}/was.txt")
    q = subprocess.run([runner, f"{there}/7z.exe", "x", "words.7z"], cwd=folder, env={**os.environ, **env}, capture_output=True, text=True, timeout=60)
    if r.returncode or q.returncode or open(f"{folder}/words.txt").read() != open(f"{folder}/was.txt").read():
        p.bad(f"the 7z.exe it installed: {r.stdout[-300:]} {r.stderr[-300:]} {q.stdout[-300:]} {q.stderr[-300:]}")
    # its own window
    q = Program(f"{there}/7zFM.exe", f"{folder}/words.7z", **env)
    if q.window("words.7z", 10):
        time.sleep(1)
        shot("7zfm")
        for w in windows():
            sway(f"[con_id={w['id']}]", "kill")
        q.end(0)
    else:
        shot("7zfm-nothing")
        q.p.kill()
        clear()
    # and off again (it copies itself somewhere else first, so that it can take itself away)
    u = Program(f"{there}/Uninstall.exe", **env)
    if not until(lambda: any("7-Zip" in (w["name"] or "") for w in windows()), 10):
        u.bad("no window to take it off")
        return
    time.sleep(0.5)
    shot("uninstall")
    h("key enter")
    if not until(lambda: not os.path.exists(f"{there}/7zFM.exe") and not entry()):
        u.bad(f"it's still there: {os.listdir(there) if os.path.isdir(there) else 'no folder'}, and {links(space)}")
    time.sleep(0.5)
    shot("uninstall-done")
    clear()
    u.end(0)


def wizard(h, exe, name, title, file, env, most=14):
    """An installer that asks page after page: each is looked at and answered with Enter, as most people do, until it's done."""
    p = Program(exe, **env)
    if not p.window(title, 20):
        shot(f"{name}-nothing")
        clear()
        with open(f"{out}/{name}-calls.txt", "w") as f:
            subprocess.run(["timeout", "6", runner, exe], stdout=f, stderr=f, cwd=folder, env={**os.environ, **env, "BRACKHORN_EXE_TRACE": "1"})
        p.p.kill()
        clear()
        return None
    import glob
    for t in glob.glob(env["BRACKHORN_SPACE"] + "/AppData/Local/Temp/*/*.tmp"):
        print(os.path.basename(t), "needs:", subprocess.run([runner, "--can", t], capture_output=True, text=True).stdout.replace("\n", " "))
    for i in range(most):
        time.sleep(0.9)
        if p.p.poll() is not None:
            break
        shot(f"{name}-{i}")
        h("key enter")
    if not until(lambda: os.path.exists(file), 10):
        p.bad(f"it didn't install: there's no {file}; windows {[w['name'] for w in windows()]}")
    clear()
    p.end(0, 10)
    return p if os.path.exists(file) else None


def inno(h):
    """An installer made with Inno Setup: PuTTY's own of some years ago."""
    exe = f"{folder}/real/putty-setup.exe"
    if not os.path.exists(exe):
        return
    space = f"{folder}/inno"
    env = {"BRACKHORN_SPACE": space, "BRACKHORN_EXE_LOG": "1"}
    there = f"{space}/C/Program Files (x86)/PuTTY"
    p = wizard(h, exe, "inno", "Setup", f"{there}/unins000.exe", env)
    if not p:
        return
    print("PuTTY's shortcuts:", links(space))
    if not any(l.endswith("PuTTY.lnk") for l in links(space)):
        p.bad("it's not in its Start menu")
    q = Program(f"{there}/putty.exe", **env)
    if q.window("PuTTY Configuration"):
        shot("inno-used")
        h("key esc")
    q.end(0)
    u = Program(f"{there}/unins000.exe", **env)
    if u.window("PuTTY", 15):
        shot("inno-off")
        h("key alt+y")
        until(lambda: not os.path.exists(f"{there}/putty.exe"), 15)
        # (what PuTTY itself asks on the way, and that it's done)
        for i in range(8):
            time.sleep(1)
            if u.p.poll() is not None and not windows():
                break
            shot(f"inno-off-{i}")
            h("key enter")
    if not until(lambda: not os.path.exists(f"{there}/putty.exe") and not links(space), 5):
        u.bad(f"it's still there: {os.listdir(there) if os.path.isdir(there) else 'no folder'}, and {links(space)}")
    clear()
    u.end(0)


def nsis(h):
    """One made with NSIS: NSIS' own. It installs, its menu opens, and it's taken off again."""
    exe = f"{folder}/real/nsis-setup.exe"
    if not os.path.exists(exe):
        return
    space = f"{folder}/nsis"
    env = {"BRACKHORN_SPACE": space, "BRACKHORN_EXE_LOG": "1"}
    there = f"{space}/C/Program Files (x86)/NSIS"
    p = wizard(h, exe, "nsis", "NSIS", f"{there}/uninst-nsis.exe", env)
    if not p:
        return
    print("NSIS' shortcuts:", links(space))
    if not any(l.endswith("NSIS.lnk") for l in links(space)):
        p.bad("it's not in its Start menu")
    q = Program(f"{there}/NSIS.exe", **env)
    if q.window("NSIS", 10):
        shot("nsis-used")
        clear()
    # (closed without picking anything: a menu that's made with NSIS says 1 then)
    q.end(1)
    # (its compiler is a program for the terminal that needs msvcp60.dll, Microsoft's C++ library of 1998, which isn't here)
    print("makensis needs:", subprocess.run([runner, "--can", f"{there}/Bin/makensis.exe"], capture_output=True, text=True).stdout.replace("\n", " ")[:300])
    u = Program(f"{there}/uninst-nsis.exe", **env)
    if until(lambda: any("NSIS" in (w["name"] or "") for w in windows()), 15):
        for i in range(6):
            time.sleep(0.9)
            shot(f"nsis-off-{i}")
            if not windows():
                break
            h("key enter")
    if not until(lambda: not os.path.exists(f"{there}/makensis.exe") and not any("NSIS" in l for l in links(space)), 10):
        u.bad(f"it's still there: {os.listdir(there) if os.path.isdir(there) else 'no folder'}, and {links(space)}")
    clear()
    u.end(0)


def game(h, kind, name):
    """Pictures of the graphics card's, in a window with a menu: seen from outside, moved, made bigger, with a menu over them."""
    p = Program("game.exe", kind, BRACKHORN_DLLS=f"{folder}/dlls", DXVK_LOG_PATH="none")
    w = p.window(name, 30)
    if not w:
        p.p.kill()
        return
    # (where its pictures are in the window)
    inside = lambda w: (w["x"] + 20, w["y"] + 52, w["w"] - 160, w["h"] - 72) if kind == "gl" else (w["x"], w["y"] + 32, w["w"], w["h"] - 32)
    if p.says("drawing", 30):
        time.sleep(0.3)
        shot(f"game-{kind}")
        triangle(p, *inside(w))
        x, y, _, _ = inside(w)
        h(f"move {x + 50} {y + 60}", "click")
        p.says("press 50 60 in " + ("its part" if kind == "gl" else "it"))
        h("text a")
        p.says("char 97")
        h(f"move {w['x'] + 30} {w['y'] + 16}", "click", "wait 300")
        shot(f"game-{kind}-menu")
        h("key esc", "key esc")
        sway(f"[con_id={w['id']}]", "resize set 900 620")
        time.sleep(1)
        w = p.window(name)
        if w:
            shot(f"game-{kind}-bigger")
            triangle(p, *inside(w))
            h("key alt+g", "wait 200", "key x")
            p.says("command 9")
    p.says("ALL RIGHT", 8)
    p.end(77)


os.makedirs(out, exist_ok=True)
h = Hand(1280, 800)
for t in (lambda: first(), lambda: draw(h), parts, lambda: sketcher(h), lambda: keys(h), lambda: look(h), lambda: lists(h), lambda: mixer(h), lambda: asks(h), lambda: fields(h), lambda: puttygen(h), lambda: veil(h), lambda: putty(h), files, props, lambda: dragging(h), lambda: installer(h), lambda: inno(h), lambda: nsis(h), lambda: game(h, "d3d11", "A game with Direct3D"), lambda: game(h, "gl", "A game with OpenGL")):
    t()
open(f"{out}/wrong.txt", "w").write("\n".join(wrong))
print("ALL RIGHT" if not wrong else f"{len(wrong)} WRONG")
sys.exit(1 if wrong else 0)

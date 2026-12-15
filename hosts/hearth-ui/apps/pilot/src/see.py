# Hearth Pilot's screen reader (docs/PILOT.md): what's on the screen as words, from the accessibility tree that apps
# already publish for screen readers (AT-SPI, over D-Bus; at-spi2-core and python3-dbus are in Hearth OS). Reading
# text is how Hearth Pilot is quick: a list of buttons and boxes is a few hundred words where a picture is thousands,
# and it's read in a fraction of a second. Run by hearth-pilot itself (see.rs), never by hand:
#
#   python3 -c <this> read            the front window's controls, as one JSON line
#   python3 -c <this> press BUS PATH  presses one of them (its own first action: Click, Press, Activate...)
#   python3 -c <this> focus BUS PATH  puts the keyboard in it (a text box), then typing goes there
#
# It never fails loudly: whatever can't be read is said in the answer ("found": false with why), so Hearth Pilot
# falls back to a picture of the screen.
import json
import sys
import time

INTERESTING = {
    "push button", "toggle button", "check box", "radio button", "menu item", "check menu item", "radio menu item",
    "link", "entry", "password text", "text", "combo box", "list item", "page tab", "slider", "spin button",
    "tree item", "menu", "icon", "table cell", "search box", "switch", "button", "heading", "label", "document web",
}
CLICKABLE = {"push button", "toggle button", "check box", "radio button", "menu item", "check menu item",
             "radio menu item", "link", "combo box", "list item", "page tab", "tree item", "menu", "icon",
             "switch", "button", "table cell", "spin button", "slider"}
TYPEABLE = {"entry", "password text", "text", "search box", "spin button", "combo box"}

ACTIVE, CHECKED, EDITABLE, ENABLED, FOCUSED, SELECTED, SENSITIVE, SHOWING, VISIBLE = 1, 4, 7, 8, 12, 23, 24, 25, 30
LIMIT, DEPTH, BUDGET = 400, 40, 1.6


def has(states, bit):
    word = bit // 32
    return word < len(states) and bool(int(states[word]) & (1 << (bit % 32)))


def out(v):
    sys.stdout.write(json.dumps(v, separators=(",", ":")) + "\n")
    sys.stdout.flush()


def connect():
    import dbus
    addr = dbus.SessionBus().get_object("org.a11y.Bus", "/org/a11y/bus").GetAddress(dbus_interface="org.a11y.Bus")
    return dbus, dbus.bus.BusConnection(str(addr))


class Node:
    def __init__(self, dbus, bus, name, path):
        self.dbus, self.bus, self.name, self.path = dbus, bus, str(name), str(path)
        self.obj = bus.get_object(self.name, self.path, introspect=False)

    def call(self, iface, method, *args):
        return getattr(self.obj, method)(*args, dbus_interface="org.a11y.atspi." + iface, timeout=0.6)

    def prop(self, iface, key):
        return self.obj.Get("org.a11y.atspi." + iface, key, dbus_interface="org.freedesktop.DBus.Properties", timeout=0.6)

    def children(self):
        return [Node(self.dbus, self.bus, n, p) for (n, p) in self.call("Accessible", "GetChildren")]

    def role(self):
        return str(self.call("Accessible", "GetRoleName"))

    def label(self):
        n = str(self.prop("Accessible", "Name") or "")
        if not n:
            try:
                n = str(self.prop("Accessible", "Description") or "")
            except Exception:
                n = ""
        return " ".join(n.split())[:120]

    def states(self):
        return list(self.call("Accessible", "GetState"))

    def box(self):
        try:
            x, y, w, h = self.call("Component", "GetExtents", self.dbus.UInt32(0))
            return [int(x), int(y), int(w), int(h)]
        except Exception:
            return None

    def value(self):
        try:
            n = int(self.prop("Text", "CharacterCount"))
            if n <= 0:
                return ""
            return str(self.call("Text", "GetText", 0, min(n, 200)))
        except Exception:
            return ""


def front_window(dbus, bus):
    root = Node(dbus, bus, "org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root")
    best = None
    for app in root.children():
        try:
            app_name = app.label()
            for win in app.children():
                try:
                    st = win.states()
                except Exception:
                    continue
                if has(st, ACTIVE):
                    return app_name, win
                if best is None and has(st, SHOWING):
                    best = (app_name, win)
        except Exception:
            continue
    return best if best else (None, None)


def read():
    started = time.monotonic()
    try:
        dbus, bus = connect()
    except Exception as e:
        out({"found": False, "why": "the screen reader's bus isn't running (%s)" % type(e).__name__, "elements": []})
        return
    try:
        app, win = front_window(dbus, bus)
    except Exception as e:
        out({"found": False, "why": "the app list couldn't be read (%s)" % type(e).__name__, "elements": []})
        return
    if win is None:
        out({"found": False, "why": "no window in front publishes its controls (some apps, games and Hearth's own apps don't)", "elements": []})
        return
    elements, seen, cut = [], 0, False
    stack = [(win, 0)]
    try:
        title = win.label()
    except Exception:
        title = ""
    while stack:
        if time.monotonic() - started > BUDGET or len(elements) >= LIMIT:
            cut = True
            break
        node, depth = stack.pop()
        seen += 1
        try:
            st = node.states()
            if not has(st, SHOWING) and depth > 0:
                continue
            role = node.role()
            if role in INTERESTING and depth > 0:
                name = node.label()
                typed = role in TYPEABLE or has(st, EDITABLE)
                val = node.value() if typed else ""
                if name or val or role in CLICKABLE or typed:
                    elements.append({
                        "id": len(elements) + 1,
                        "role": role,
                        "name": name,
                        "value": val,
                        "box": node.box(),
                        "enabled": has(st, ENABLED) or has(st, SENSITIVE),
                        "focused": has(st, FOCUSED),
                        "checked": has(st, CHECKED),
                        "selected": has(st, SELECTED),
                        "can_press": role in CLICKABLE,
                        "can_type": typed,
                        "secret": role == "password text",
                        "bus": node.name,
                        "path": node.path,
                    })
            if depth < DEPTH:
                kids = node.children()
                for k in reversed(kids[:300]):
                    stack.append((k, depth + 1))
        except Exception:
            continue
    out({"found": True, "app": app or "", "window": title, "elements": elements, "cut": cut,
         "ms": int((time.monotonic() - started) * 1000)})


def act(what, name, path):
    try:
        dbus, bus = connect()
        node = Node(dbus, bus, name, path)
        if what == "focus":
            ok = bool(node.call("Component", "GrabFocus"))
            out({"done": ok, "why": "" if ok else "it wouldn't take the keyboard"})
            return
        n = int(node.prop("Action", "NActions"))
        if n < 1:
            out({"done": False, "why": "it has nothing to press"})
            return
        ok = bool(node.call("Action", "DoAction", 0))
        out({"done": ok, "why": "" if ok else "it said no"})
    except Exception as e:
        out({"done": False, "why": "it couldn't be reached (%s)" % type(e).__name__})


def main(argv):
    if argv[:1] == ["read"]:
        read()
    elif len(argv) == 3 and argv[0] in ("press", "focus"):
        act(argv[0], argv[1], argv[2])
    else:
        out({"found": False, "why": "hearth-pilot runs this itself"})


if __name__ == "__main__":
    main(sys.argv[1:])

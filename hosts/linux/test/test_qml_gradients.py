"""A box with a gradient needs a colour of its own: newer Qt (the one on Hearth OS now) leaves out a box whose colour is
see-through, gradient and all. The ready-made desktops on "How do you want your desktop?" were empty that way
(Dec 26, 2026)."""
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
CLEAR = re.compile(r'"transparent"|"#00[0-9a-fA-F]{6}"|,\s*0(\.0+)?\)')


def boxes(s):
    """(start, inside) of every { } in a QML file, skipping comments and words in quotes."""
    stack, i = [], 0
    while i < len(s):
        c = s[i]
        if s.startswith("//", i):
            i = s.find("\n", i)
            if i < 0:
                return
            continue
        if s.startswith("/*", i):
            i = s.index("*/", i) + 2
            continue
        if c in "\"'`":
            i += 1
            while i < len(s) and s[i] != c:
                i += 2 if s[i] == "\\" else 1
        elif c == "{":
            stack.append(i)
        elif c == "}" and stack:
            a = stack.pop()
            yield a, s[a + 1:i]
        i += 1


def own(inside):
    """What the box itself says, without the boxes inside it."""
    out, deep = [], 0
    for c in inside:
        deep += c == "{"
        if not deep:
            out.append(c)
        if c == "}":
            deep -= 1
            out.append("\n" if not deep else "")
    return "".join(out)


def empty_boxes(s):
    """The lines of boxes that have a gradient and are see-through whenever they show it."""
    found = []
    for a, inside in boxes(s):
        t = own(inside)
        g = re.search(r"(?:^|[\s;])gradient:([^;\n]*)", t)
        c = re.search(r"(?:^|[\s;])color:([^;\n]*)", t)
        if not g or not c:
            continue
        colours = [p for p in re.split(r"[?:]", c[1]) if '"' in p or "(" in p or re.search(r"\w\.\w", p)]
        clear = [p for p in colours if CLEAR.search(p)]
        if clear and len(clear) == len(colours):
            found.append(s.count("\n", 0, a) + 1)
    return found


class Gradients(unittest.TestCase):
    def test_no_gradient_on_a_see_through_box(self):
        files = sorted((ROOT / "hosts/linux/desktop").rglob("*.qml"))
        self.assertGreater(len(files), 50)
        bad = [f"{f.relative_to(ROOT)}:{n}" for f in files for n in empty_boxes(f.read_text(encoding="utf-8"))]
        self.assertEqual(bad, [], "these boxes show nothing on Hearth OS's Qt: give them a colour as well as the gradient")

    def test_the_check_sees_it(self):
        old = 'Rectangle { gradient: nothing ? null : g\n color: nothing ? "transparent" : "transparent"\n Gradient { id: g } }'
        self.assertEqual(empty_boxes(old), [1])
        self.assertEqual(empty_boxes(old.replace(': "transparent"\n', ": tl.from\n")), [])
        self.assertEqual(empty_boxes('Rectangle { color: "transparent"; Rectangle { gradient: g } }'), [])

    def test_the_ready_made_desktops_have_their_colours(self):
        page = (ROOT / "hosts/linux/desktop/shell/FirstStart.qml").read_text(encoding="utf-8")
        self.assertIn('color: nothing ? "transparent" : tl.from', page)


if __name__ == "__main__":
    unittest.main()

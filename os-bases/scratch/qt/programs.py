#!/usr/bin/env python3
"""The programs Mantel and its helpers start, read from their source, held against programs.list.

  programs.py REPO            every program, and where it's called
  programs.py REPO check      1 and the names, when one isn't on programs.list, or what the list says of one isn't so
"""
import ast
import collections
import os
import re
import sys

# The parts that put programs in.
PARTS = ("services", "session", "games", "apps", "devices", "programs", "install")
RUNS = {"run", "Popen", "check_output", "check_call", "call", "sh", "_run", "run_cmd", "out", "execvp", "execvpe", "which", "have", "_which", "has"}
QML = re.compile(r'(?:command\s*[:=]|execDetached\(|exec\()\s*\[\s*"([^"]+)"')
SH = re.compile(r"command -v ([\w.+-]+)")


# Mantel, Settings and Files (in QML and in Rust), Capture and the Task Manager, and root's helpers they ask.
PLACES = ("hosts/linux/desktop/shell", "hosts/linux/desktop/labwc", "hosts/linux/desktop/theme",
          "hosts/hearth-ui/src", "hosts/hearth-ui/apps/settings/src", "hosts/hearth-ui/apps/files/src", "hosts/hearth-ui/apps/capture/src",
          "hosts/hearth-ui/apps/task-manager/src", "os/system_files/usr/libexec/nimbus")
RS = (re.compile(r'Command::new\(\s*"([^"]+)"'), re.compile(r'(?:detached|spawn|run_prog|output|status)\(\s*(?:&|vec!)?\[?\s*"([^"]+)"'),
      re.compile(r'(?:which|on_path|in_path|have_program)\(\s*"([^"]+)"'), re.compile(r'"/usr/bin/([\w.+-]+)"'), re.compile(r"command -v ([\w.+-]+)"))


def rust(text):
    """The programs a Rust file starts or looks for (its tests left out)."""
    text = re.split(r"#\[cfg\(test\)\]\s*mod ", text)[0]
    return [w for r in RS for w in r.findall(text)]


def first_words(call):
    """The program named by a call's first argument: which("x"), run(["x", ...]), run(["sudo", "x"])."""
    if not call.args:
        return
    a = call.args[0]
    if isinstance(a, ast.Constant) and isinstance(a.value, str):
        yield a.value
    elif isinstance(a, (ast.List, ast.Tuple)) and a.elts and isinstance(a.elts[0], ast.Constant) and isinstance(a.elts[0].value, str):
        yield a.elts[0].value


def programs(repo):
    found = collections.defaultdict(set)
    for part in PLACES:
        for folder, _, files in os.walk(os.path.join(repo, part)):
            for name in files:
                path = os.path.join(folder, name)
                try:
                    with open(path, encoding="utf8") as f:
                        text = f.read()
                except (UnicodeDecodeError, OSError):
                    continue
                words = []
                if name.endswith(".rs"):
                    words = rust(text)
                elif part.startswith("os/") and not text.startswith("#!"):
                    continue
                elif name.endswith((".qml", ".js")):
                    words = QML.findall(text) + SH.findall(text)
                elif name.endswith(".py") or "python" in text[:60].split("\n")[0]:
                    try:
                        tree = ast.parse(text)
                    except SyntaxError:
                        continue
                    for n in ast.walk(tree):
                        if isinstance(n, ast.Call):
                            f = n.func
                            fn = f.attr if isinstance(f, ast.Attribute) else getattr(f, "id", "")
                            if fn in RUNS:
                                words += [w for w in first_words(n) if fn in ("which", "have", "_which", "has") or not isinstance(n.args[0], ast.Constant)]
                elif text.startswith("#!") and "sh" in text[:30]:
                    words = SH.findall(text)
                for w in words:
                    w = os.path.basename(w.strip())
                    if re.fullmatch(r"[A-Za-z0-9][\w.+-]*", w):
                        found[w].add(name)
    return found


def listed(path):
    names = {}
    with open(path, encoding="utf8") as f:
        for line in f:
            w = line.split(None, 2)
            if w and not line.startswith("#"):
                names[w[0]] = " ".join(w[1:]).strip()
    return names


def wrong(repo, known):
    """What the list says that isn't so (words that aren't in the file any more, a stand-in that isn't there either)."""
    parts = {"have"} | set(PARTS)
    there = {n for n, k in known.items() if k.split(None, 1)[0] in parts} | {"hearth-browser", "hearth-connect", "hearth-proton-run", "hearth-devices", "lpinfo"}
    bad = []
    for n, k in known.items():
        kind, _, rest = k.partition(" ")
        if kind in ("says", "hidden", "own"):
            m = re.match(r'(\S+) "(.+)"$', rest)
            try:
                with open(os.path.join(repo, m.group(1)), encoding="utf8") as f:
                    ok = m.group(2) in f.read()
            except (OSError, AttributeError):
                ok = False
            if not ok:
                bad.append(f"{n}: the control doesn't say or do that any more: {rest}")
        elif kind == "other":
            if rest.split()[0] not in there:
                bad.append(f"{n}: {rest} isn't in the system either")
        elif kind == "elsewhere":
            if not rest.strip():
                bad.append(f"{n}: elsewhere, but not where")
        elif kind != "word" and kind not in parts:
            bad.append(f"{n}: \"{kind}\" isn't an answer: it has to be there, or the control has to say so")
    return bad


def main(argv):
    found = programs(argv[1])
    if argv[2:] != ["check"]:
        for n in sorted(found):
            print(n, len(found[n]), " ".join(sorted(found[n])[:4]))
        return 0
    here = os.path.dirname(os.path.abspath(__file__))
    known = listed(os.path.join(here, "programs.list"))
    new = [n for n in sorted(found) if n not in known and not n.startswith(("hearth", "nimbus"))]
    for n in new:
        print(f"{n}: called by {', '.join(sorted(found[n])[:3])}, and not on qt/programs.list")
    bad = wrong(argv[1], known)
    for b in bad:
        print(b)
    print(f"{len(found)} programs called, {len(known)} on the list, {len(new)} not on it, {len(bad)} wrong")
    return 1 if new or bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))

#!/usr/bin/env python3
"""The programs Mantel and its helpers start, read from their source, held against programs.list.

  programs.py REPO            every program, and where it's called
  programs.py REPO check      1 and the names, when one isn't on programs.list (have, other part, or missing and why)
"""
import ast
import collections
import os
import re
import sys

RUNS = {"run", "Popen", "check_output", "check_call", "call", "sh", "_run", "run_cmd", "out", "execvp", "execvpe", "which", "have", "_which", "has"}
QML = re.compile(r'(?:command\s*[:=]|execDetached\(|exec\()\s*\[\s*"([^"]+)"')
SH = re.compile(r"command -v ([\w.+-]+)")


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
    for part in ("hosts/linux/desktop/shell", "hosts/linux/desktop/labwc", "hosts/linux/desktop/theme"):
        for folder, _, files in os.walk(os.path.join(repo, part)):
            for name in files:
                path = os.path.join(folder, name)
                try:
                    with open(path, encoding="utf8") as f:
                        text = f.read()
                except (UnicodeDecodeError, OSError):
                    continue
                words = []
                if name.endswith((".qml", ".js")):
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


def main(argv):
    found = programs(argv[1])
    if argv[2:] != ["check"]:
        for n in sorted(found):
            print(n, len(found[n]), " ".join(sorted(found[n])[:4]))
        return 0
    known = listed(os.path.join(os.path.dirname(os.path.abspath(__file__)), "programs.list"))
    new = [n for n in sorted(found) if n not in known and not n.startswith(("hearth", "nimbus"))]
    for n in new:
        print(f"{n}: called by {', '.join(sorted(found[n])[:3])}, and not on qt/programs.list")
    print(f"{len(found)} programs called, {len(known)} on the list, {len(new)} not on it")
    return 1 if new else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))

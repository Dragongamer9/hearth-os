#!/usr/bin/env python3
"""Which systems besides Hearth OS on Debian an update in the Store's list runs on: the mark "runsOn" in its "part"
(os-bases/scratch/OUT.md). {"scratch": 2} is Hearth from scratch, from the second set of promises on (apps/system.json there:
which glibc, which libraries). A Store on Debian doesn't know the mark and goes by "os", as before.

  store-runs-on.py mark LIST [BEFORE]   marks what's new in LIST since BEFORE (each is fetched and looked through). A copy that
                                        can't run there gets no mark, and why is said; that never stops a send. exit 0
  store-runs-on.py look FOLDER ID       one unpacked copy: what stands in its way; exit 1 when something does
  store-runs-on.py system ROOT          a built system: whether it keeps the promises in system.json; exit 1 when not
  store-runs-on.py promise ROOT         what system.json's "glibc" and "libs" would be for that system
"""
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.request

APPS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../os-bases/scratch/apps")
LIBS = ("usr/lib", "lib", "usr/lib64", "lib64")
VERSIONS = ("GLIBC", "GLIBCXX", "CXXABI")


def rules():
    """What the system promises, and what's never for it; None in a tree without Hearth from scratch."""
    try:
        with open(os.path.join(APPS, "system.json"), encoding="utf-8") as f, open(os.path.join(APPS, "also-for.json"), encoding="utf-8") as g:
            return json.load(f), json.load(g)
    except FileNotFoundError:
        return None


def number(v):
    return tuple(int(x) for x in re.findall(r"\d+", v))


def is_elf(path):
    try:
        with open(path, "rb") as f:
            return f.read(4) == b"\x7fELF"
    except OSError:
        return False


def asks(path):
    """The libraries a program asks for, and the newest version of each kind."""
    r = subprocess.run(["readelf", "-hdV", "-W", path], capture_output=True, text=True, errors="replace", env={**os.environ, "LC_ALL": "C"})
    if r.returncode or "ELF Header" not in r.stdout:
        raise RuntimeError("readelf couldn't read " + os.path.basename(path))
    new = {}
    for k, v in re.findall(r"Name: (GLIBC|GLIBCXX|CXXABI)_([0-9.]+)", r.stdout.split("Version needs section", 1)[-1] if "Version needs section" in r.stdout else ""):
        if number(v) > number(new.get(k, "0")):
            new[k] = v
    return re.findall(r"\(NEEDED\).*\[(.+?)\]", r.stdout), new, "X86-64" in r.stdout


def look(top, pid, system, also, entry=""):
    """What stands in the way of the copy unpacked in top, in words; nothing: it runs there."""
    out = []
    not_here = also.get("notHere", {}).get(pid) or also.get("notHere", {}).get(entry)      # (the part's name, or its place in the list)
    if not_here:
        return ["it isn't for Hearth from scratch: " + not_here]
    must = also.get("mustHave", {}).get(pid)
    if must:
        try:
            with open(os.path.join(top, must[0]), "rb") as f:
                known = must[1].encode() in f.read()
        except OSError:
            known = False
        if not known:
            out.append("it doesn't know Hearth from scratch yet (%s doesn't have \"%s\")" % tuple(must))
    files = [os.path.join(b, n) for b, _, names in os.walk(top) for n in names]
    own, has = {os.path.basename(f) for f in files}, set(system["libs"])
    for f in files:
        if os.path.islink(f) or not is_elf(f):
            continue
        name = os.path.relpath(f, top)
        libs, new, x64 = asks(f)
        if not x64:
            out.append(name + " isn't made for this kind of PC")
        out += ["%s asks for %s, which isn't there" % (name, x) for x in libs if x not in own and x not in has]
        out += ["%s asks for %s %s, and it has %s" % (name, k, new[k], system[k.lower()]) for k in VERSIONS if number(new.get(k, "0")) > number(system[k.lower()])]
    return out


def promise(root):
    libs, best = set(), {}
    for d in LIBS:
        p = os.path.join(root, d)
        if os.path.isdir(p):
            libs |= {n for n in os.listdir(p) if re.fullmatch(r"(lib|ld-).+\.so(\.\d+)?", n) and is_elf(os.path.join(p, n))}
    for lib in ("libc.so.6", "libstdc++.so.6"):
        f = next((os.path.join(root, d, lib) for d in LIBS if os.path.exists(os.path.join(root, d, lib))), None)
        t = subprocess.run(["readelf", "-V", "-W", f], capture_output=True, text=True, errors="replace").stdout if f else ""
        for k, v in re.findall(r"Name: (GLIBC|GLIBCXX|CXXABI)_([0-9.]+)", t.split("Version needs section", 1)[0]):
            if number(v) > number(best.get(k, "0")):
                best[k] = v
    return {**{k.lower(): best.get(k, "0") for k in VERSIONS}, "libs": sorted(libs)}


def kept(root, system):
    now = promise(root)
    return ["%s is gone" % x for x in system["libs"] if x not in now["libs"]] + \
        ["%s is %s, not %s any more" % (k, now[k.lower()], system[k.lower()]) for k in VERSIONS if number(now[k.lower()]) < number(system[k.lower()])]


def fetch(url, to):
    with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "hearth-store"}), timeout=300) as r, open(to, "wb") as f:
        shutil.copyfileobj(r, f, 1 << 20)


def mark(lst, before, system, also, get=fetch):
    """Marks what's new; what to say about each."""
    said = []
    old = {(p["id"], p["version"], p["sha256"]) for k in ("apps", "tests") for a in before.get(k, []) if (p := a.get("part"))}
    for a in lst.get("apps", []) + lst.get("tests", []):
        p = a.get("part")
        if not p or (p["id"], p["version"], p["sha256"]) in old:
            continue
        p.pop("runsOn", None)
        with tempfile.TemporaryDirectory() as t:
            try:
                f, top = os.path.join(t, "f"), os.path.join(t, "x")
                get(p["url"], f)
                with open(f, "rb") as b:
                    if hashlib.file_digest(b, "sha256").hexdigest() != p["sha256"]:
                        raise RuntimeError("the download isn't the one in the list")
                os.mkdir(top)
                with tarfile.open(f) as x:
                    x.extractall(top, filter="data")
                why = look(top, p["id"], system, also, a["id"])
            except Exception as e:  # noqa: BLE001 - it isn't marked, and that's said
                why = ["it couldn't be looked through: %s" % e]
        if why:
            said.append("::warning title=Hearth from scratch::%s %s isn't offered there: %s" % (p["id"], p["version"], "; ".join(why[:6])))
        else:
            p["runsOn"] = {"scratch": system["base"]}
            said.append("::notice title=Hearth from scratch::%s %s is offered there too" % (p["id"], p["version"]))
    return said


def main(argv):
    if len(argv) < 3 or argv[1] not in ("mark", "look", "system", "promise"):
        print(__doc__)
        return 2
    if argv[1] == "promise":
        print(json.dumps(promise(argv[2]), indent=1))
        return 0
    r = rules()
    if not r:
        print("this tree has no Hearth from scratch: nothing is marked")
        return 0
    if argv[1] == "mark":
        with open(argv[2], encoding="utf-8") as f:
            lst = json.load(f)
        before = {}
        if len(argv) > 3:
            with open(argv[3], encoding="utf-8") as f:
                before = json.load(f)
        for line in mark(lst, before, *r):
            print(line)
        with open(argv[2] + ".tmp", "w", encoding="utf-8") as f:
            json.dump(lst, f, indent=2, ensure_ascii=False)
            f.write("\n")
        os.replace(argv[2] + ".tmp", argv[2])
        return 0
    bad = look(argv[2], argv[3], *r) if argv[1] == "look" else kept(argv[2], r[0])
    print("\n".join(bad) or "fine")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))

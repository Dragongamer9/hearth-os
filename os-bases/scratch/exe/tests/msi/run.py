"""Installers made of tables (.msi), without a desktop: one of our own that uses what makers use, put in, changed, gone wrong and taken off; then real ones
of free programs, each compared file by file with what msiextract says is in it. run.py RUNNER ACT64 ACT32 SMALL.EXE FOLDER-WITH-REAL-ONES"""
import hashlib, os, re, shutil, subprocess, sys, time

runner, act64, act32, small, real = [os.path.abspath(a) for a in sys.argv[1:6]]
here, work, wrong = os.path.dirname(os.path.abspath(__file__)), "/tmp/msi-work", []
shutil.rmtree(work, ignore_errors=True)
os.makedirs(work)


def check(name, ok, more=""):
    print("ok   " if ok else "WRONG", name, "" if ok else f": {more}", flush=True)
    if not ok:
        wrong.append(name)


class Space:
    def __init__(self, name):
        self.at = f"{work}/{name}"
        self.said = ""

    def run(self, *a, cwd=work, wait=240):
        t = time.time()
        try:
            p = subprocess.run([runner, *a], cwd=cwd, env={**os.environ, "BRACKHORN_SPACE": self.at, "BRACKHORN_EXE_LOG": "1"}, capture_output=True, timeout=wait, stdin=subprocess.DEVNULL)
            code, self.said = p.returncode, (p.stdout + p.stderr).decode(errors="replace")
        except subprocess.TimeoutExpired as e:
            code, self.said = -1, ((e.stdout or b"") + (e.stderr or b"")).decode(errors="replace") + "it didn't end"
        self.took = time.time() - t
        return code

    def msiexec(self, *a):
        """Gives the whole number: cmd's own, because Linux has room for 8 bits only."""
        os.makedirs(f"{self.at}/C/Windows/System32", exist_ok=True)
        with open(f"{work}/go.bat", "w") as f:
            f.write("@msiexec " + " ".join(a) + "\r\n@echo ended %errorlevel%\r\n")
        self.run(f"{work}/go.bat")
        m = re.search(r"ended (-?\d+)", self.said)
        return int(m[1]) if m else None

    def last(self):
        return self.said[-1500:]

    def c(self, p):
        return f"{self.at}/C/{p}"

    def files(self, under=""):
        """Everything in it but what Windows and the registry keep for themselves."""
        out = {}
        for d, ds, fs in os.walk(f"{self.at}/{under}"):
            r = os.path.relpath(d, self.at)
            if re.match(r"C/Windows/(Temp|System32|SysWOW64)|registry|keys|AppData/Local/Temp", r):
                continue
            out[r + "/"] = ""
            for f in fs:
                if f != "lock":
                    out[f"{r}/{f}"] = hashlib.sha256(open(f"{d}/{f}", "rb").read()).hexdigest()
        return out

    def registry(self):
        return "".join(open(f"{self.at}/registry/{f}", errors="replace").read() for f in ("user.reg", "machine.reg") if os.path.exists(f"{self.at}/registry/{f}"))

    def links(self):
        return sorted(f for _, _, fs in os.walk(self.at) for f in fs if f.endswith(".lnk"))


ONE, TWO = "{11111111-2222-3333-4444-555555555555}", "{22222222-2222-3333-4444-555555555555}"


def ours(bits, dll):
    def make(out, version, code, *more):
        r = subprocess.run([sys.executable, f"{here}/make.py", f"{work}/{out}", version, code, dll, small, *more], capture_output=True, text=True)
        if r.returncode:
            print(r.stdout, r.stderr)
            sys.exit(2)
    os.makedirs(f"{work}/loose{bits}", exist_ok=True)
    make(f"one{bits}.msi", "1.0.0", ONE)
    make(f"two{bits}.msi", "2.1.0", TWO)
    make(f"loose{bits}/one.msi", "1.0.0", ONE, "loose")
    s = Space(f"ours{bits}")
    at = s.c("Program Files (x86)/North Star/Sketcher")
    # (the space as it is before anything)
    s.msiexec("/?")
    empty, blank = s.files(), s.registry()
    n = lambda t: f"{bits} bit: {t}"
    check(n("one that isn't there"), s.msiexec("/x", ONE, "/qn") == 1605, s.last())
    check(n("a line that says nothing"), s.msiexec("/qn", "nonsense") == 1639, s.last())
    check(n("it doesn't want to"), s.msiexec(f"/i one{bits}.msi /qn FORBIDDEN=1") == 1603 and "North Sketcher doesn't want to." in s.said and s.files() == empty, s.last())
    check(n("its own words for why"), s.msiexec(f'/i one{bits}.msi /qn WHAT="a ""word"""') == 1603 and 'It was told to say a "word".' in s.said, s.last())
    for how, a in (("gone wrong", "FAILHERE=1"), ("fallen over", "FALLHERE=1")):
        c = s.msiexec(f"/i one{bits}.msi /qn {a}")
        now = s.files()
        back = now.pop("C/ProgramData/went back.txt", None)
        check(n(f"{how}, nothing is left"), c == 1603 and back and now == empty and s.registry() == blank, (c, set(now) ^ set(empty), s.last()))
        if back:
            os.remove(s.c("ProgramData/went back.txt"))
    c = s.msiexec(f"/i one{bits}.msi /qn")
    check(n("it's put in"), c == 0 and "WRONG" not in s.said, (c, s.said[-3000:]))
    r = s.registry()
    for f, t in (("small.exe", None), ("Read me first.txt", "Version 1.0.0"), ("settings.txt", "as it came"), ("More/extra.txt", "more " * 20000), ("old.txt", "only in one of them"), ("twice.txt", "Version 1.0.0"), ("later.txt", "written later"), ("act.dll", None)):
        check(n(f), os.path.isfile(f"{at}/{f}") and (t is None or open(f"{at}/{f}").read() == t), os.listdir(at) if os.path.isdir(at) else "no folder")
    check(n("an empty folder"), os.path.isdir(f"{at}/Drawings"))
    check(n("its .ini"), os.path.exists(f"{at}/sketcher.ini") and "North Sketcher" in open(f"{at}/sketcher.ini").read())
    check(n("its shortcut"), s.links() == ["North Sketcher.lnk"] and os.path.exists(s.c("ProgramData/Microsoft/Windows/Start Menu/Programs/North Star/North Sketcher.lnk")), s.links())
    w = "C:\\\\Program Files (x86)\\\\North Star\\\\Sketcher\\\\"
    for t in (f'"Where"="{w}"', f'"Seen"="{bits} bit"', '"Number"=dword:0000002a', '"Bytes"=hex:01,ff', f'"Run"="\\"{w}small.exe\\" \\"%1\\""', '"More"="from a step"', '"NORTH_STAR"=', f"{w}", '"here"="yes"', '"DisplayName"="North Sketcher"', f'"UninstallString"="MsiExec.exe /X{ONE}"', '"Publisher"="Northfield Software"', "North.Sketch", '"HelpLink"="https://example.com/help"'):
        check(n("registry " + t), t in r, r[-1500:] if t.startswith('"Where') else "")
    check(n("what wasn't to come"), '"Never"' not in r)
    check(n("a program it ran"), "small: from" in s.said, s.last())
    check(n("nothing of the work is left"), not os.path.exists(s.c("Config.Msi")) and os.listdir(s.c("Windows/Temp")) == [], os.listdir(s.c("Windows/Temp")))
    c = s.run(f"{at}/small.exe", "hello")
    check(n("and it runs"), c == 9 and "small: hello" in s.said, (c, s.last()))
    # what somebody changed stays, also when it's put in again
    time.sleep(3)
    open(f"{at}/settings.txt", "w").write("as I want it")
    os.remove(f"{at}/old.txt")
    c = s.msiexec(f"/fa {ONE} /qn")
    check(n("put in again"), c == 0 and open(f"{at}/settings.txt").read() == "as I want it" and os.path.exists(f"{at}/old.txt"), (c, s.last()))
    # one of its parts
    c = s.msiexec(f"/i {ONE} /qn REMOVE=Extra")
    check(n("a part taken off"), c == 0 and not os.path.exists(f"{at}/More") and os.path.exists(f"{at}/small.exe") and '"DisplayName"="North Sketcher"' in s.registry(), (c, s.last()))
    c = s.msiexec(f"/i {ONE} /qn ADDLOCAL=Extra")
    check(n("and put in again"), c == 0 and os.path.exists(f"{at}/More/extra.txt"), (c, s.last()))
    # a newer one that goes wrong leaves the old one as it was; one that doesn't takes its place
    had, reg = s.files(), s.registry()
    c = s.msiexec(f"/i two{bits}.msi /qn FAILHERE=1")
    now = s.files()
    now.pop("C/ProgramData/went back.txt", None)
    lost = {k for k in set(now) | set(had) if now.get(k) != had.get(k)}
    check(n("a newer one gone wrong: the old one is as it was"), c == 1603 and not lost and s.registry() == reg, (c, lost, [l for l in s.registry().splitlines() if l not in reg.splitlines()][:9], [l for l in reg.splitlines() if l not in s.registry().splitlines()][:9], s.last()))
    c = s.msiexec(f"/i two{bits}.msi /qn")
    check(n("a newer one in its place"), c == 0 and os.path.exists(f"{at}/new.txt") and not os.path.exists(f"{at}/old.txt") and open(f"{at}/Read me first.txt").read() == "Version 2.1.0" and ONE not in s.registry() and TWO in s.registry() and not os.path.exists(s.c(f"Windows/Installer/{ONE}")), (c, s.last()))
    check(n("the older one isn't wanted then"), s.msiexec(f"/i one{bits}.msi /qn") == 1603 and "A newer one is here already." in s.said, s.last())
    c = s.msiexec(f"/x {TWO} /qn")
    now = s.files()
    now.pop("C/ProgramData/went back.txt", None)
    left = [l for l in s.registry().splitlines() if "north" in l.lower() or "sketch" in l.lower()]
    check(n("taken off, nothing is left"), c == 0 and set(now) == set(empty) and not left, (c, set(now) ^ set(empty), left, s.last()))
    c = s.msiexec(f"/i loose{bits}\\one.msi /qn INSTALLDIR=C:\\Elsewhere")
    check(n("its files beside it, and another folder"), c == 0 and os.path.exists(s.c("Elsewhere/More/extra.txt")) and '"Where"="C:\\\\Elsewhere\\\\"' in s.registry(), (c, s.last()))
    c = s.msiexec(f"/x loose{bits}\\one.msi /passive")
    check(n("taken off by its file"), c == 0 and not os.path.exists(s.c("Elsewhere")), (c, s.last()))


def compared(name, program, *use, says="", code=0):
    """A real one: what it put there is what's in it, what it put there runs, and it's gone again."""
    f = f"{real}/{name}"
    if not os.path.exists(f):
        print(name, "couldn't be had: not tried")
        return
    s = Space("real-" + name)
    can = subprocess.run([runner, "--can", f], capture_output=True, text=True)
    print(f"{name} asks for what isn't here: {' '.join(can.stdout.split())[:600]}" if can.returncode else f"{name}: everything it asks for is here")
    s.msiexec("/?")
    empty = s.files()
    c = s.msiexec(f'/i "{f.replace("/", chr(92))}" /qn')
    check(f"{name} is put in, {s.took:.1f} seconds", c == 0, (c, s.said[-2500:]))
    if c:
        return
    d = f"{work}/out-{name}"
    subprocess.run(["msiextract", "-C", d, f], capture_output=True)
    want = {hashlib.sha256(open(os.path.join(a, b), "rb").read()).hexdigest(): b for a, _, bs in os.walk(d) for b in bs}
    got = s.files()
    lost = [b for h, b in want.items() if h not in got.values()]
    check(f"{name}: all its {len(want)} files are there and the same", want and not lost, lost[:9])
    print(f"{name}: shortcuts {s.links()}")
    shutil.rmtree(d, ignore_errors=True)
    e = s.c(program)
    c = s.run(e, *use)
    check(f"{name}: {os.path.basename(program)} runs", c == code and re.search(says, s.said), (c, s.last()))
    code_of = re.search(r"UninstallString\"=\"MsiExec.exe /X(\{[^}]*\})", s.registry())
    c = s.msiexec(f"/x {code_of[1]} /qn") if code_of else None
    now = s.files()
    more = sorted(set(now) - set(empty))
    check(f"{name}: and it's gone again", c == 0 and not more, (c, more[:9], s.last()))
    shutil.rmtree(s.at, ignore_errors=True)


for bits, dll in ((64, act64), (32, act32)):
    ours(bits, dll)
compared("7z64.msi", "Program Files/7-Zip/7z.exe", says="7-Zip 24.09")
compared("7z32.msi", "Program Files (x86)/7-Zip/7z.exe", says="7-Zip 24.09")
compared("putty64.msi", "Program Files/PuTTY/plink.exe", "-V", says="plink: Release")
compared("putty32.msi", "Program Files (x86)/PuTTY/plink.exe", "-V", says="plink: Release")
compared("gh.msi", "Program Files/GitHub CLI/gh.exe", "--version", says="gh version 2.63.2")
compared("node.msi", "Program Files/nodejs/node.exe", "-e", "console.log(6*7, process.platform)", says="42 win32")
compared("cmake.msi", "Program Files/CMake/bin/cmake.exe", "--version", says="cmake version 3.31")
print("ALL RIGHT" if not wrong else f"{len(wrong)} WRONG: " + "; ".join(wrong))
sys.exit(1 if wrong else 0)

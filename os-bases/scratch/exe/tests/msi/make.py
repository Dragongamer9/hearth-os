"""A test installer, made of tables. make.py OUT.msi VERSION CODE ACT.DLL SMALL.EXE [loose]   loose: its files lie beside it instead of in it."""
import os, shutil, subprocess, sys, tempfile, uuid

out, version, code, dll, small = [os.path.abspath(a) if i in (0, 3, 4) else a for i, a in enumerate(sys.argv[1:6])]
loose = "loose" in sys.argv
w = tempfile.mkdtemp()
new = version != "1.0.0"
files = {"small.exe": ("App", "small.exe", open(small, "rb").read()), "readme": ("App", "READ~1.TXT|Read me first.txt", b"Version " + version.encode()), "settings": ("App", "settings.txt", b"as it came"),
         "extra": ("More", "extra.txt", b"more " * 20000), "act.dll": ("Itself", "act.dll", open(dll, "rb").read()), ("new" if new else "old"): ("New" if new else "Old", "new.txt" if new else "old.txt", b"only in one of them")}
os.mkdir(f"{w}/files")
for n, f in files.items():
    open(f"{w}/files/{n}", "wb").write(f[2])
if not loose:
    subprocess.run(["gcab", "-c", "-n", "-z", "data.cab", *[f"files/{n}" for n in files]], cwd=w, check=True)
guid = lambda n: "{" + str(uuid.uuid5(uuid.NAMESPACE_DNS, "north." + n)).upper() + "}"
comps = [("App", "INSTALLDIR", 0, "", "small.exe"), ("More", "MOREDIR", 0, "", "extra"), ("Itself", "INSTALLDIR", 0, "", "act.dll"), ("New" if new else "Old", "INSTALLDIR", 0, "", "new" if new else "old"), ("Never", "INSTALLDIR", 0, "NEVER", ""), ("Links", "MENUDIR", 4, "", "links")]
T = {
    "Property": ("Property s72 Value l0", 1, [("ProductName", "North Sketcher"), ("ProductVersion", version), ("ProductCode", code), ("ProductLanguage", "1033"), ("Manufacturer", "Northfield Software"), ("UpgradeCode", guid("upgrade")), ("ALLUSERS", "1"), ("SecureCustomProperties", "OLDER;NEWER"), ("ARPHELPLINK", "https://example.com/help")]),
    "Directory": ("Directory s72 Directory_Parent S72 DefaultDir l255", 1, [("TARGETDIR", "", "SourceDir"), ("ProgramFilesFolder", "TARGETDIR", "."), ("NORTH", "ProgramFilesFolder", "NORTH|North Star"), ("INSTALLDIR", "NORTH", "SKETCH|Sketcher:src"), ("MOREDIR", "INSTALLDIR", "More"), ("EMPTYDIR", "INSTALLDIR", "Drawings"), ("ProgramMenuFolder", "TARGETDIR", "."), ("MENUDIR", "ProgramMenuFolder", "NORTH|North Star")]),
    "Component": ("Component s72 ComponentId S38 Directory_ s72 Attributes i2 Condition S255 KeyPath S72", 1, [(n, guid(n), d, a, c, k) for n, d, a, c, k in comps]),
    "Feature": ("Feature s38 Feature_Parent S38 Title L64 Description L255 Display I2 Level i2 Directory_ S72 Attributes i2", 1, [("Main", "", "Main", "", 1, 1, "INSTALLDIR", 0), ("Extra", "Main", "More", "", 2, 1, "", 0), ("Rare", "Main", "Rare", "", 3, 100, "", 0)]),
    "FeatureComponents": ("Feature_ s38 Component_ s72", 2, [("Extra" if c[0] == "More" else "Main", c[0]) for c in comps]),
    "File": ("File s72 Component_ s72 FileName l255 FileSize i4 Version S72 Language S20 Attributes I2 Sequence i2", 1, [(n, f[0], f[1], len(f[2]), "", "", 0 if loose else 0x4000, i + 1) for i, (n, f) in enumerate(files.items())]),
    "Media": ("DiskId i2 LastSequence i2 DiskPrompt L64 Cabinet S255 VolumeLabel S32 Source S72", 1, [(1, len(files), "", "" if loose else "#data.cab", "", "")]),
    "Registry": ("Registry s72 Root i2 Key l255 Name L255 Value L0 Component_ s72", 1, [("where", 2, "Software\\North\\Sketcher", "Where", "[INSTALLDIR]", "App"), ("seen", 2, "Software\\North\\Sketcher", "Seen", "[SEEN]", "App"), ("number", 2, "Software\\North\\Sketcher", "Number", "#42", "App"), ("bytes", 2, "Software\\North\\Sketcher", "Bytes", "#x01ff", "App"), ("run", 2, "Software\\North\\Sketcher", "Run", "\"[#small.exe]\" \"%1\"", "App"), ("links", 1, "Software\\North\\Sketcher", "Links", "#1", "Links"), ("never", 2, "Software\\North\\Sketcher", "Never", "x", "Never")]),
    "Shortcut": ("Shortcut s72 Directory_ s72 Name l128 Component_ s72 Target s72 Arguments S255 Description L255 Hotkey I2 Icon_ S72 IconIndex I2 ShowCmd I2 WkDir S72", 1, [("link", "MENUDIR", "NORTH|North Sketcher", "Links", "[#small.exe]", "from Start", "Draws", "", "", "", "", "INSTALLDIR")]),
    "Environment": ("Environment s72 Name l255 Value L255 Component_ s72", 1, [("path", "=-*PATH", "[~];[INSTALLDIR]", "App"), ("own", "=-*NORTH_STAR", "[INSTALLDIR]", "App")]),
    "CreateFolder": ("Directory_ s72 Component_ s72", 2, [("EMPTYDIR", "App")]),
    "RemoveFile": ("FileKey s72 Component_ s72 FileName L255 DirProperty s72 InstallMode i2", 1, [("later", "App", "later.txt", "INSTALLDIR", 2), ("menu", "Links", "", "MENUDIR", 2)]),
    "DuplicateFile": ("FileKey s72 Component_ s72 File_ s72 DestName L255 DestFolder S72", 1, [("twice", "App", "readme", "twice.txt", "")]),
    "IniFile": ("IniFile s72 FileName l255 DirProperty S72 Section l96 Key l128 Value l255 Action i2 Component_ s72", 1, [("ini", "sketcher.ini", "INSTALLDIR", "Main", "Name", "[ProductName]", 0, "App")]),
    "Extension": ("Extension s255 Component_ s72 ProgId_ S255 MIME_ S64 Feature_ s38", 2, [("nsk", "App", "North.Sketch", "", "Main")]),
    "ProgId": ("ProgId s255 ProgId_Parent S255 Class_ S38 Description L255 Icon_ S72 IconIndex I2", 1, [("North.Sketch", "", "", "A sketch", "", "")]),
    "Verb": ("Extension_ s255 Verb s32 Sequence I2 Command L255 Argument L255", 2, [("nsk", "open", 1, "&Open", "\"%1\"")]),
    "SelfReg": ("File_ s72 Cost I2", 1, [("act.dll", "")]),
    "Upgrade": ("UpgradeCode s38 VersionMin S20 VersionMax S20 Language S255 Attributes i4 Remove S255 ActionProperty s72", 5, [(guid("upgrade"), "", version, "", 1, "", "OLDER"), (guid("upgrade"), version, "", "", 2, "", "NEWER")]),
    "LaunchCondition": ("Condition s255 Description l255", 1, [("NOT NEWER", "A newer one is here already."), ("NOT FORBIDDEN", "[ProductName] doesn't want to.")]),
    "Binary": ("Name s72 Data v0", 1, [("act", "act"), ("words", "words")]),
    "CustomAction": ("Action s72 Type i2 Source S72 Target S0", 1, [("Note", 51, "NOTE", "[ProductName] in [INSTALLDIR]"), ("Look", 1, "act", "Look"), ("Later", 0x401, "act", "Later"), ("Back", 0x501, "act", "Back"), ("Fails", 0x401, "act", "Fails"), ("Falls", 0x401, "act", "Falls"), ("Run", 0x452, "small.exe", "from the installer"), ("Says", 19, "", "It was told to say [WHAT].")]),
    "InstallExecuteSequence": ("Action s72 Condition S255 Sequence I2", 1, [("FindRelatedProducts", "", 25), ("LaunchConditions", "", 100), ("Says", "WHAT", 110), ("CostInitialize", "", 800), ("FileCost", "", 900), ("CostFinalize", "", 1000), ("Note", "", 1010), ("InstallValidate", "", 1400), ("InstallInitialize", "", 1500), ("RemoveExistingProducts", "", 1501), ("ProcessComponents", "", 1600), ("SelfUnregModules", "", 2200), ("RemoveRegistryValues", "", 2600), ("UnregisterExtensionInfo", "", 2700), ("UnregisterProgIdInfo", "", 2800), ("RemoveIniValues", "", 3100), ("RemoveShortcuts", "", 3200), ("RemoveEnvironmentStrings", "", 3300), ("RemoveDuplicateFiles", "", 3400), ("RemoveFiles", "", 3500), ("RemoveFolders", "", 3600), ("CreateFolders", "", 3700), ("Look", "NOT Installed", 3900), ("InstallFiles", "", 4000), ("DuplicateFiles", "", 4210), ("CreateShortcuts", "", 4500), ("RegisterExtensionInfo", "", 4700), ("RegisterProgIdInfo", "", 4800), ("WriteRegistryValues", "", 5000), ("WriteIniValues", "", 5100), ("WriteEnvironmentStrings", "", 5200), ("SelfRegModules", "", 5600), ("Run", "NOT Installed", 5700), ("RegisterProduct", "", 6100), ("PublishFeatures", "", 6300), ("PublishProduct", "", 6400), ("Fails", "FAILHERE", 6500), ("Falls", "FALLHERE", 6501), ("InstallFinalize", "", 6600)]),
}
os.mkdir(f"{w}/Binary")
shutil.copy(dll, f"{w}/Binary/act")
open(f"{w}/Binary/words", "w").write("small words")
if os.path.exists(out):
    os.remove(out)
a = []
for n, (cols, keys, rows) in T.items():
    c = cols.split()
    with open(f"{w}/{n}.idt", "w", encoding="utf-8", newline="") as f:
        f.write("\t".join(c[::2]) + "\r\n" + "\t".join(c[1::2]) + "\r\n" + "\t".join([n, *c[::2][:keys]]) + "\r\n")
        for r in rows:
            f.write("\t".join(str(x) for x in r) + "\r\n")
    a += ["-i", f"{n}.idt"]
subprocess.run(["msibuild", out, "-s", "Installation Database", "Northfield Software", "Intel;1033", guid("package" + version)], cwd=w, check=True)
subprocess.run(["msibuild", out, *a], cwd=w, check=True)
if loose:
    src = os.path.dirname(out) + "/src"
    shutil.rmtree(src, ignore_errors=True)
    os.makedirs(src + "/More")
    for n, f in files.items():
        shutil.copy(f"{w}/files/{n}", (f"{src}/More/" if f[0] == "More" else f"{src}/") + f[1].split("|")[-1])
else:
    subprocess.run(["msibuild", out, "-a", "data.cab", "data.cab"], cwd=w, check=True)
shutil.rmtree(w)

#!/usr/bin/env python3
"""Hearth's web apps (Tauri: Calculator, Photos, Office...) in the Hearth Store (quick-update.yml; the owner, Dec 22, 2026:
"The edit needs to work in all the hearth apps"). Until then these 20 programs, 34 apps, only changed with a whole Hearth
OS release (red flags 13 and 14).

    web-apps-send.py list                     the programs, as JSON (the build's matrix)
    web-apps-send.py has PROGRAM              exit 0 when it's one of them
    web-apps-send.py send FOLDER CATALOG      each FOLDER/<program>.tar.gz: its release and its entry in the Store's list,
                                              with its next number (MAJOR.SMALL.N: the owner's scheme)
"""
import hashlib
import json
import os
import subprocess
import sys

# program: (the Store entry that carries its update, the entries that update with it)
APPS = {
    "hearth-calculator": ("calculator", []),
    "hearth-camera": ("camera", []),
    "hearth-connect": ("connect", []),
    "hearth-contacts": ("contacts", []),
    "hearth-disks": ("disks", []),
    "hearth-documents": ("documents", []),
    "hearth-emoji": ("emoji", []),
    "hearth-fonts": ("fonts", []),
    "hearth-maps": ("maps", []),
    "hearth-nearby": ("nearby", []),
    "hearth-office": ("write", ["sheets", "slides"]),
    "hearth-paint": ("paint", []),
    "hearth-photos": ("photos", []),
    "hearth-player": ("player", []),
    "hearth-recorder": ("recorder", []),
    "hearth-share": ("share-screen", []),
    "hearth-terminal": ("terminal", []),
    "hearth-text": ("text-editor", []),
    "hearth-time": ("clock", ["calendar", "time-notes", "weather"]),
    "hearth-tools": ("system-info", ["disk-usage", "benchmark", "logs", "network-tools", "keys", "printers", "welcome"]),
}
HOW = " For now it updates with Hearth OS itself; its own updates in the Hearth Store are on the way."


def carry(d, app):
    """The entry that carries a program's update says so; the others of the same program update with it."""
    if app not in APPS:
        return None
    first, others = APPS[app]
    by = {a["id"]: a for a in d["apps"]}
    e = by[first]
    e["partId"] = app
    e["about"] = e.get("about", "").replace(HOW, " It updates from the Hearth Store.")
    for o in others:
        by[o]["with"] = first
        by[o]["about"] = by[o].get("about", "").replace(HOW, f" It updates from the Hearth Store, together with {e['name']}.")
    return e


def next_number(e, os_version):
    """MAJOR.SMALL.N: N counts this app's updates on that Hearth OS (rule 13)."""
    base = ".".join(os_version.split(".")[:2])
    v = str((e.get("part") or {}).get("version") or "")
    return f"{base}.{int(v.rsplit('.', 1)[1]) + 1}" if v.startswith(base + ".") else f"{base}.1"


def send(folder, catalog):
    with open(catalog, encoding="utf-8") as f:
        d = json.load(f)
    osv, repo = os.environ["OS"], os.environ["GITHUB_REPOSITORY"]
    notes = [x.strip() for x in os.environ.get("NOTES", "").split("|") if x.strip()]
    for app in APPS:
        if not os.path.isfile(os.path.join(folder, app + ".tar.gz")):
            raise SystemExit(f"::error title=Web apps::{app} isn't built: nothing was sent")
    sent = []
    for app in APPS:
        e = carry(d, app)
        v = next_number(e, osv)
        name = f"{app}-{v}.tar.gz"
        file = os.path.join(folder, name)
        os.replace(os.path.join(folder, app + ".tar.gz"), file)
        with open(file, "rb") as f:
            data = f.read()
        sha = hashlib.sha256(data).hexdigest()
        text = "\n".join("- " + n for n in notes) + f"\n\nA quick update through the Hearth Store, for Hearth OS {osv}. SHA-256: {sha}\n"
        subprocess.run(["gh", "release", "create", f"part-{app}-{v}", file, "-R", repo, "--target", os.environ["GITHUB_SHA"],
                        "--latest=false", "--title", f"{app} {v} (quick update for Hearth OS {osv})", "--notes", text], check=True)
        e["part"] = {"id": app, "version": v, "os": osv, "path": app,
                     "url": f"https://github.com/{repo}/releases/download/part-{app}-{v}/{name}", "sha256": sha, "size": len(data), "notes": notes}
        sent.append(f"{e['name']} {v}")
    d["serial"] = int(d.get("serial", 0)) + 1
    tmp = catalog + ".tmp"
    with open(tmp, "w", encoding="utf-8") as o:
        json.dump(d, o, indent=2, ensure_ascii=False)
        o.write("\n")
    os.replace(tmp, catalog)
    print(f"::notice title=Web apps::in the Store's list (serial {d['serial']}): {', '.join(sent)}")


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[:1] == ["list"]:
        print(json.dumps(list(APPS)))
    elif a[:1] == ["has"] and len(a) == 2:
        sys.exit(0 if a[1] in APPS else 1)
    elif a[:1] == ["send"] and len(a) == 3:
        send(a[1], a[2])
    else:
        sys.exit(__doc__)

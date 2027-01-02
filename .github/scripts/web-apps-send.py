#!/usr/bin/env python3
"""Hearth's web apps (Tauri: Calculator, Photos, Office...) in the Hearth Store (quick-update.yml; the owner, Dec 22, 2026:
"The edit needs to work in all the hearth apps"). Until then these 20 programs, 34 apps, only changed with a whole Hearth
OS release (red flags 13 and 14).

    web-apps-send.py list                     the programs, as JSON (the build's matrix)
    web-apps-send.py has PROGRAM              exit 0 when it's one of them
    web-apps-send.py crate PROGRAM            the folder under hosts/ it's built from
    web-apps-send.py send FOLDER CATALOG      each FOLDER/<program>.tar.gz: its release and its entry in the Store's list,
                                              with its next number (MAJOR.SMALL.N: the owner's scheme)

And Hearth's pure-Rust apps the Store already has (hosts/hearth-ui builds them all at once, 40 minutes each time, so a
change they share is sent for all of them together):

    web-apps-send.py pack-ui TAR FOLDER CATALOG     FOLDER/<program>.tar.gz of each one in hearth-ui-build.sh's TAR
    web-apps-send.py send-ui FOLDER CATALOG         their releases and entries
    web-apps-send.py adopt CATALOG SHA [PROGRAM...] releases already made from the commit SHA that never reached the list
                                                    (a batch that stopped halfway): into the list, nothing built again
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
import time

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
# Hearth's gaming apps are web apps too, already with Store parts of their own; all from one folder.
GAMING = ["hearth-controller-lab", "hearth-gamestore", "hearth-saves"]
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


def ui_parts(d, have):
    """The Store's parts that hearth-ui-build.sh builds (only ones already in the list: a new app is sent by hand first)."""
    return [p["id"] for a in d["apps"] if (p := a.get("part")) and p["id"] in have and p.get("path") == p["id"] and not p.get("system")]


def pack_ui(tar, folder, catalog):
    """Each one's archive, as quick-update.yml makes one: the program, its menu entry and its icon."""
    with open(catalog, encoding="utf-8") as f:
        d = json.load(f)
    tmp = tempfile.mkdtemp()
    with tarfile.open(tar) as t:
        t.extractall(tmp, filter="data")
    os.makedirs(folder, exist_ok=True)
    apps = "os/system_files/usr/share/applications"
    for app in ui_parts(d, set(os.listdir(tmp))):
        part = tempfile.mkdtemp()
        shutil.copy2(os.path.join(tmp, app), os.path.join(part, app))
        os.chmod(os.path.join(part, app), 0o755)
        if app == "hearth-mods":    # its Whole-game conversions look for Hearth's TTW installer beside it
            shutil.copy2(os.path.join(tmp, "ttw-installer"), os.path.join(part, "ttw-installer"))
        for name in sorted(os.listdir(apps)):
            with open(os.path.join(apps, name), encoding="utf-8", errors="replace") as f:
                text = f.read()
            if not name.endswith(".desktop") or not re.search(rf"^Exec=/usr/bin/{re.escape(app)}( |$)", text, re.M):
                continue
            os.makedirs(f"{part}/share/applications", exist_ok=True)
            shutil.copy(os.path.join(apps, name), f"{part}/share/applications/{name}")
            ic = re.search(r"^Icon=(.+)$", text, re.M)
            for i in ("os/system_files/usr/share/icons/hicolor/scalable/apps", "os/branding/icons") if ic else ():
                if os.path.isfile(f"{i}/{ic.group(1)}.svg"):
                    os.makedirs(f"{part}/share/icons/hicolor/scalable/apps", exist_ok=True)
                    shutil.copy(f"{i}/{ic.group(1)}.svg", f"{part}/share/icons/hicolor/scalable/apps/")
                    break
        # the menu entry a second time, with Brackhorn's words (as quick-update.yml does for one app)
        own = "os-bases/scratch/brand-part.py"
        if os.path.isfile(own) and subprocess.run(["python3", own, part]).returncode:
            shutil.rmtree(f"{part}/brackhorn", ignore_errors=True)
        subprocess.run(["tar", "-C", part, "-czf", os.path.join(folder, app + ".tar.gz"), "--owner=0", "--group=0", "."], check=True)


def send_ui(folder, catalog):
    have = {f[:-7] for f in os.listdir(folder) if f.endswith(".tar.gz")}
    only = set(os.environ.get("ONLY", "").replace("|", " ").replace(",", " ").split())      # just these (all of them when empty)
    if only - have:
        raise SystemExit(f"::error title=Store apps::not built here: {', '.join(sorted(only - have))}")
    send(folder, catalog, lambda d: [p for p in ui_parts(d, have) if not only or p in only])


def made(repo, tag):
    """A published release with this tag: its words and its file's address and size, or None."""
    r = subprocess.run(["gh", "api", f"repos/{repo}/releases/tags/{tag}"], capture_output=True, text=True)
    if r.returncode != 0:
        return None
    try:
        return json.loads(r.stdout)
    except ValueError:
        return None


def release(repo, app, v, file, title, text):
    """Its release: True when it's out. GitHub refuses a branch commit's tag now and then (403): the next tries put the
    tag on main (the owner's yes, Dec 22; the commit it's built from is in its words), its own half-made draft taken away
    first (never a published one)."""
    tag = f"part-{app}-{v}"
    for n in range(1, 7):
        at = os.environ["GITHUB_SHA"] if n == 1 else "main"
        if subprocess.run(["gh", "release", "create", tag, file, "-R", repo, "--target", at, "--latest=false", "--title", title, "--notes", text]).returncode == 0:
            return True
        if n < 6:
            print(f"::warning title=Its release::GitHub refused {app} {v}, try {n} of 6", flush=True)
            time.sleep(n * 15)
            r = subprocess.run(["gh", "api", f"repos/{repo}/releases?per_page=20", "--jq", f'.[]|select(.draft and .tag_name=="{tag}")|.id'], capture_output=True, text=True)
            for i in r.stdout.split():
                subprocess.run(["gh", "api", "-X", "DELETE", f"repos/{repo}/releases/{i}"])
    print(f"::error title=Store apps::{app} {v}'s release couldn't be made; it stays as it was in the Store's list", flush=True)
    return False


def fits(rel, app, v, sha):
    """The part's file in a release made from the commit `sha`, as the list needs it: (address, SHA-256, size), or None."""
    text = str((rel or {}).get("body") or "")
    dig = re.search(r"SHA-256: ([0-9a-f]{64})", text)
    if not dig or f"Built from {sha}." not in text:
        return None
    a = next((a for a in rel.get("assets") or [] if a.get("name") == f"{app}-{v}.tar.gz" and a.get("state", "uploaded") == "uploaded"), None)
    return (a["browser_download_url"], dig.group(1), a["size"]) if a else None


def bump(v):
    a, b = v.rsplit(".", 1)
    return f"{a}.{int(b) + 1}"


def save(d, catalog, sent):
    d["serial"] = int(d.get("serial", 0)) + 1
    tmp = catalog + ".tmp"
    with open(tmp, "w", encoding="utf-8") as o:
        json.dump(d, o, indent=2, ensure_ascii=False)
        o.write("\n")
    os.replace(tmp, catalog)
    print(f"::notice title=Store apps::in the Store's list (serial {d['serial']}): {', '.join(sent)}")


def adopt(catalog, sha, only):
    with open(catalog, encoding="utf-8") as f:
        d = json.load(f)
    osv, repo, sent = os.environ["OS"], os.environ["GITHUB_REPOSITORY"], []
    ids = only or [p["id"] for a in d["apps"] if (p := a.get("part")) and p.get("path") == p["id"] and not p.get("system")] + list(APPS)
    for app in dict.fromkeys(ids):
        e = entry(d, app)
        v = next_number(e, osv)
        rel = made(repo, f"part-{app}-{v}")
        got = fits(rel, app, v, sha)
        if not got:
            continue
        notes = [l[2:].strip() for l in rel["body"].split("\n\nA quick update")[0].splitlines() if l.startswith("- ")]
        e["part"] = {"id": app, "version": v, "os": osv, "path": app, "url": got[0], "sha256": got[1], "size": got[2], "notes": notes}
        sent.append(f"{e['name']} {v}")
    if not sent:
        raise SystemExit("::error title=Store apps::no release made from that commit is waiting")
    save(d, catalog, sent)


def entry(d, app):
    return carry(d, app) or next(a for a in d["apps"] if (a.get("part") or {}).get("id") == app)


def notes_for(app, every):
    """What's new for one app: a note that starts with "app: " (its id) is only for that app, the others are for all."""
    out = []
    for n in every:
        m = re.match(r"(hearth-[a-z0-9-]+): (.+)", n)
        if not m:
            out.append(n)
        elif m[1] == app:
            out.append(m[2])
    return out


def send(folder, catalog, which=lambda d: list(APPS) + GAMING):
    with open(catalog, encoding="utf-8") as f:
        d = json.load(f)
    todo = which(d)
    if not todo:
        raise SystemExit("::error title=Store apps::nothing to send")
    osv, repo = os.environ["OS"], os.environ["GITHUB_REPOSITORY"]
    every = [x.strip() for x in os.environ.get("NOTES", "").split("|") if x.strip()]
    for app in todo:
        if not os.path.isfile(os.path.join(folder, app + ".tar.gz")):
            raise SystemExit(f"::error title=Web apps::{app} isn't built: nothing was sent")
    sent, left = [], []
    for app in todo:
        notes = notes_for(app, every)
        e = entry(d, app)
        v = next_number(e, osv)
        rel = made(repo, f"part-{app}-{v}")
        while rel and not fits(rel, app, v, os.environ["GITHUB_SHA"]):
            v = bump(v)     # that number is out already (a release the list never got): never used twice
            rel = made(repo, f"part-{app}-{v}")
        if rel:             # this very commit's, from a run that stopped: the same one goes in the list
            url, sha, size = fits(rel, app, v, os.environ["GITHUB_SHA"])
        else:
            name = f"{app}-{v}.tar.gz"
            file = os.path.join(folder, name)
            shutil.copy2(os.path.join(folder, app + ".tar.gz"), file)
            with open(file, "rb") as f:
                data = f.read()
            sha, size = hashlib.sha256(data).hexdigest(), len(data)
            url = f"https://github.com/{repo}/releases/download/part-{app}-{v}/{name}"
            text = "\n".join("- " + n for n in notes) + f"\n\nA quick update through the Hearth Store, for Hearth OS {osv}. SHA-256: {sha}\n"
            text += f"Built from {os.environ['GITHUB_SHA']}.\n"
            if not release(repo, app, v, file, f"{app} {v} (quick update for Hearth OS {osv})", text):
                left.append(app)
                continue
        e["part"] = {"id": app, "version": v, "os": osv, "path": app, "url": url, "sha256": sha, "size": size, "notes": notes}
        sent.append(f"{e['name']} {v}")
    if not sent:
        raise SystemExit("::error title=Store apps::none of them could be released; the Store's list wasn't changed")
    save(d, catalog, sent)
    if left:                # the ones that went out are for everyone now; these are said, never lost in the log
        print(f"::error title=Store apps::not sent: {', '.join(left)}. Run it again for them")


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[:1] == ["list"]:
        print(json.dumps(list(APPS) + GAMING))
    elif a[:1] == ["crate"] and len(a) == 2:
        print("hearth-gaming" if a[1] in GAMING else a[1])
    elif a[:1] == ["pack-ui"] and len(a) == 4:
        pack_ui(a[1], a[2], a[3])
    elif a[:1] == ["send-ui"] and len(a) == 3:
        send_ui(a[1], a[2])
    elif a[:1] == ["adopt"] and len(a) >= 3:
        adopt(a[1], a[2], a[3:])
    elif a[:1] == ["has"] and len(a) == 2:
        sys.exit(0 if a[1] in APPS else 1)
    elif a[:1] == ["send"] and len(a) == 3:
        send(a[1], a[2])
    else:
        sys.exit(__doc__)

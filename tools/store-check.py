#!/usr/bin/env python3
"""Checks a Hearth Store list before it's signed and published (docs/HEARTH-STORE.md).

    python3 tools/store-check.py <list.json> [<built-in list.json>]

Fails (exit 1, with ::error lines for GitHub) when the list isn't valid JSON, has no whole-number serial, has a
serial lower than the built-in list's (devices would ignore it), or an app without an id, a name and somewhere to get
it from that isn't whole (a GitHub repo without its asset, a pinned version without its SHA-256; an app with
neither is shown as Coming), or a .deb app whose `asset` isn't still the AppImage's name (older Stores). Two apps with the same id also fail.
"""
import json
import re
import sys


def whole_file(f):
    """Whether this says a file's address, size and SHA-256."""
    return (isinstance(f, dict) and isinstance(f.get("url"), str) and f["url"].startswith("https://") and isinstance(f.get("size"), int) and f["size"] > 0
            and isinstance(f.get("sha256"), str) and re.fullmatch(r"[0-9a-f]{64}", f["sha256"]) is not None)


def system_updates(lst):
    """What's wrong with the updates for Hearth from scratch: its parts ("layers") and whole systems ("systems"), made by
    os-bases/scratch/publish/publish.py. init/src/update.rs reads them: one that a PC would refuse or couldn't get fails here."""
    out, seen = [], set()
    name = re.compile(r"[A-Za-z0-9][A-Za-z0-9._+-]{0,63}")
    for kind in ("layers", "systems"):
        v = lst.get(kind, [])
        if not isinstance(v, list):
            out.append(f"{kind} isn't a list")
            continue
        for e in v:
            e = e if isinstance(e, dict) else {}
            who = f"the system part {e.get('id')}" if kind == "layers" else f"the whole system {e.get('version')}"
            if not all(isinstance(e.get(k), str) and name.fullmatch(e[k]) for k in (("id", "version", "os") if kind == "layers" else ("version", "os"))):
                out.append(f"{who} needs a version, and which Hearth OS it's for")
            key = (kind, e.get("id"), e.get("os"))
            if key in seen:
                out.append(f"{who} is in the list twice")
            seen.add(key)
            if kind == "layers":
                if not whole_file(e):
                    out.append(f"{who} needs an https link, its size and its SHA-256")
                for n, need in (e.get("needs") or {}).items():
                    if not any(isinstance(x, dict) and x.get("id") == n and x.get("os") == e.get("os") for x in v):
                        out.append(f"{who} needs {n} {need}, which isn't in the list")
                continue
            files = e.get("files") if isinstance(e.get("files"), dict) else {}
            if not {"system.sqfs", "linux.efi"} <= set(files) <= {"system.sqfs", "linux.efi", "ucode.img", "start.efi"}:
                out.append(f"{who} needs its system.sqfs and linux.efi (and may have a ucode.img, and a start.efi for PCs that come from Hearth OS)")
            for n, f in files.items():
                pieces = f.get("pieces") if isinstance(f, dict) else None
                if not isinstance(pieces, list) or not pieces or not all(whole_file(p) for p in pieces) or not whole_file({**f, "url": "https://"}) or sum(p["size"] for p in pieces) != f["size"]:
                    out.append(f"{who}: {n}'s pieces aren't the whole file")
    return out


def problems(lst, built=None):
    out = []
    if not isinstance(lst, dict):
        return ["the list isn't a JSON object"]
    serial = lst.get("serial")
    if not isinstance(serial, int) or isinstance(serial, bool):
        out.append("the list has no whole-number serial")
    elif built is not None and isinstance(built.get("serial"), int) and serial < built["serial"]:
        out.append(f"serial {serial} is lower than the one built into Hearth OS ({built['serial']}): devices would ignore it")
    apps = lst.get("apps")
    if not isinstance(apps, list) or not apps:
        return out + ["the list has no apps"]
    seen = set()
    for i, a in enumerate(apps):
        who = a.get("id") or f"app {i + 1}" if isinstance(a, dict) else f"app {i + 1}"
        if not isinstance(a, dict):
            out.append(f"{who} isn't a JSON object")
            continue
        for k in ("id", "name"):
            if not isinstance(a.get(k), str) or not a.get(k).strip():
                out.append(f"{who} has no {k}")
        if a.get("id") in seen:
            out.append(f"{who} is in the list twice")
        seen.add(a.get("id"))
        part = a.get("part")
        if part is not None:
            import re
            ok = isinstance(part, dict) and all(isinstance(part.get(k), str) and part.get(k) for k in ("id", "version", "os", "path", "url", "sha256"))
            if not ok:
                out.append(f"{who}'s quick update needs an id, version, os, path, url and sha256")
            elif not (part["url"].startswith("https://") and re.fullmatch(r"[0-9a-f]{64}", part["sha256"]) and ".." not in part["path"].split("/")):
                out.append(f"{who}'s quick update needs an https link, a 64-character SHA-256 and a path inside it")
            elif "runsOn" in part and not (isinstance(part["runsOn"], dict) and part["runsOn"] and all(re.fullmatch(r"[a-z][a-z0-9-]{0,31}", k) and isinstance(n, int) and not isinstance(n, bool) and n > 0 for k, n in part["runsOn"].items())):
                out.append(f"{who}'s \"runsOn\" has to say which systems, each with a whole number (tools/store-runs-on.py writes it)")
        deb = a.get("deb")
        if deb is not None:
            import re
            ok = isinstance(deb, dict) and all(isinstance(deb.get(k), str) for k in ("package", "asset", "exe"))
            if not (ok and re.fullmatch(r"[a-z0-9][a-z0-9+.-]{1,99}", deb["package"]) and deb["asset"].endswith(".deb") and "/" not in deb["asset"]
                    and re.fullmatch(r"/(opt|usr)/.*[^/]", deb["exe"]) and ".." not in deb["exe"].split("/")):
                out.append(f"{who}'s .deb needs its package, its name in the release (ending in .deb) and the program it installs (in /opt or /usr)")
            if str(a.get("asset", "")).endswith(".deb") or not str(a.get("asset", "")).endswith(".AppImage"):
                out.append(f"{who}'s asset has to go on naming the AppImage beside its .deb: a Store from before would put the .deb in place of the app")
        elif str(a.get("asset", "")).endswith(".deb"):
            out.append(f"{who}'s .deb goes in \"deb\", never in asset: a Store would run it as an AppImage")
        pin = a.get("pin")
        if pin is not None:
            if not (isinstance(pin, dict) and all(isinstance(pin.get(k), str) and pin.get(k) for k in ("version", "url", "sha256"))):
                out.append(f"{who}'s pinned version needs a version, a url and a sha256")
        elif "github" in a and not (isinstance(a["github"], str) and a["github"].count("/") == 1 and a.get("asset")):
            out.append(f"{who}'s GitHub repo needs to be owner/name, with the asset to download")
    return out + system_updates(lst)


def main(argv):
    if len(argv) < 2:
        print(__doc__)
        return 2
    try:
        lst = json.load(open(argv[1], encoding="utf-8"))
    except (OSError, ValueError) as e:
        print(f"::error title=Hearth Store list::{argv[1]} can't be read as JSON: {e}")
        return 1
    built = None
    if len(argv) > 2:
        try:
            built = json.load(open(argv[2], encoding="utf-8"))
        except (OSError, ValueError):
            built = None
    bad = problems(lst, built)
    for p in bad:
        print(f"::error title=Hearth Store list::{p}")
    if bad:
        return 1
    print(f"::notice title=Hearth Store list::fine: serial {lst['serial']}, {len(lst['apps'])} apps")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))

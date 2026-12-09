#!/usr/bin/env python3
"""Adds the apps built into Hearth OS that the Hearth Store's list didn't have (the owner, Dec 8, 2026: 44 of his
PC's 59 Hearth menu entries had no entry, so the Store couldn't show them), and gives every built-in entry a group.

    python3 tools/store-builtin-apps.py <catalog.json> [more catalogs…]

It only adds what's missing and fills what's empty; an entry that is there keeps everything it has (its update, its
words). The list's serial goes up by one when anything changed. Run it on the repo's own list
(os/system_files/usr/share/hearth/store/catalog.json) and on the `store` branch's (the live one, signed when pushed).

These apps are part of the Hearth OS image and have no Store update of their own yet: their words say so plainly.
hosts/linux/test/test_store_lists_every_app.py holds the list to the app menu."""
import json
import sys

HOW = "It's part of Hearth OS. For now it updates with Hearth OS itself; its own updates in the Hearth Store are on the way."

# id, name, short, what it opens, one line, letters, colour from, colour to
APPS = [
    ("calculator", "Calculator", "Calculator", "hearth-calculator", "Everyday sums, scientific and programmer maths, unit conversion", "=", "#fbbf24", "#b45309"),
    ("calendar", "Calendar", "Calendar", "hearth-calendar", "Your events and reminders, and .ics calendars", "Ca", "#f87171", "#b91c1c"),
    ("camera", "Camera", "Camera", "hearth-camera", "Photos and videos with your webcam", "Cm", "#94a3b8", "#475569"),
    ("clock", "Clock", "Clock", "hearth-clock", "Alarms, timers, a stopwatch and world clocks", "Ck", "#60a5fa", "#1d4ed8"),
    ("contacts", "Contacts", "Contacts", "hearth-contacts", "Names, numbers, emails and addresses, in step with your accounts", "Co", "#34d399", "#047857"),
    ("disk-usage", "Disk Usage", "Disk Usage", "hearth-tools --app disk-usage", "See what's filling your drives", "DU", "#f59e0b", "#b45309"),
    ("disks", "Disks", "Disks", "hearth-disks", "Your drives and their health, formatting, drives for games", "Dk", "#6fd34f", "#2e9a3a"),
    ("documents", "Documents", "Documents", "hearth-documents", "Read PDFs, e-books and comic books", "Dc", "#f472b6", "#be185d"),
    ("emoji", "Emoji & Symbols", "Emoji", "hearth-emoji", "Type emoji and symbols into any app (Super+.)", ":)", "#fde047", "#ca8a04"),
    ("fonts", "Fonts", "Fonts", "hearth-fonts", "See, install and remove fonts", "Aa", "#c4b5fd", "#6d28d9"),
    ("benchmark", "Hearth Benchmark", "Benchmark", "hearth-tools --app benchmark", "How fast this device is, with scores and history", "Bm", "#fb923c", "#c2410c"),
    ("browser", "Hearth Browser", "Browser", "hearth-browser", "Browse the web: Firefox with Hearth's settings", "Br", "#38bdf8", "#0369a1"),
    ("connect", "Hearth Connect", "Connect", "hearth-connect", "Link your phone: files, notifications, clipboard, touchpad", "Cn", "#2dd4bf", "#0f766e"),
    ("player", "Hearth Player", "Player", "hearth-player", "Videos, music, podcasts, internet radio and discs", "▶", "#a78bfa", "#5b21b6"),
    ("sheets", "Hearth Sheets", "Sheets", "hearth-sheets", "Budgets, lists and numbers with formulas; opens Excel files", "Sh", "#4ade80", "#15803d"),
    ("slides", "Hearth Slides", "Slides", "hearth-slides", "Make and present slides; opens PowerPoint files", "Sl", "#fb923c", "#c2410c"),
    ("write", "Hearth Write", "Write", "hearth-write", "Letters, reports and documents; opens Word files", "Wr", "#60a5fa", "#1d4ed8"),
    ("logs", "Logs", "Logs", "hearth-tools --app logs", "Read the system's and Hearth's logs, and send them", "Lg", "#a3acb9", "#5b6472"),
    ("maps", "Maps", "Maps", "hearth-maps", "OpenStreetMap maps: find places and get directions", "Mp", "#34d399", "#047857"),
    ("nearby", "Nearby Share", "Nearby Share", "hearth-nearby", "Send and receive files on the same network (works with LocalSend)", "NS", "#22d3ee", "#0e7490"),
    ("network-tools", "Network Tools", "Network Tools", "hearth-tools --app network", "Speed test, Wi-Fi signal, ping, traceroute and DNS", "Nt", "#38bdf8", "#0369a1"),
    ("time-notes", "Notes", "Notes", "hearth-notes", "Quick notes and checklists, kept as plain files in Documents/Notes", "No", "#fde047", "#ca8a04"),
    ("paint", "Paint", "Paint", "hearth-paint", "Draw, and mark up pictures and screenshots", "Pt", "#f472b6", "#be185d"),
    ("keys", "Passwords & Keys", "Passwords & Keys", "hearth-tools --app passwords", "Passwords saved in your keyring and your saved Wi-Fi passwords", "PK", "#a3acb9", "#5b6472"),
    ("photos", "Photos", "Photos", "hearth-photos", "Look through your pictures; crop, straighten and brighten", "Ph", "#f87171", "#b91c1c"),
    ("printers", "Printers & Scanner", "Printers", "hearth-tools --app printers", "Print queue, adding a printer, scanning to PDF or PNG", "Pr", "#94a3b8", "#475569"),
    ("recorder", "Recorder", "Recorder", "hearth-recorder", "Record the screen, a game or your voice; instant replays", "Rc", "#ef4444", "#991b1b"),
    ("share-screen", "Share Screen", "Share Screen", "hearth-share", "Show this screen on a TV, phone or another computer", "SS", "#2dd4bf", "#0f766e"),
    ("system-info", "System Info", "System Info", "hearth-tools --app system-info", "Your device, its parts, battery health and Hearth version", "Si", "#60a5fa", "#1d4ed8"),
    ("terminal", "Terminal", "Terminal", "hearth-terminal", "Type commands into your system's shell", ">_", "#4b5563", "#111827"),
    ("text-editor", "Text Editor", "Text Editor", "hearth-text", "Read and change text files, scripts and settings files", "Tx", "#c4b5fd", "#6d28d9"),
    ("theater", "Theater", "Theater", "hearth-theater", "Your own wall of video sites, full screen and controller-ready", "Th", "#a78bfa", "#5b21b6"),
    ("weather", "Weather", "Weather", "hearth-weather", "The forecast for a place you choose", "We", "#38bdf8", "#0369a1"),
    ("accessibility", "Accessibility", "Accessibility", "hearth-settings accessibility", "Magnifier, colour filters, screen reader, bigger text", "Ac", "#60a5fa", "#1d4ed8"),
    ("reader", "Reader", "Reader", "okular", "Read and mark up PDFs, e-books and comic books", "Rd", "#f472b6", "#be185d"),
    ("windows-app", "Windows App", "Windows App", "hearth-winapps", "Opens Windows programs (.exe, .msi) with the Proton built into Hearth OS", "Wn", "#38bdf8", "#0369a1"),
    ("welcome", "Welcome & Tips", "Welcome", "hearth-tools --app welcome", "A short tour of Hearth OS and answers to \"How do I…\"", "Hi", "#ffb347", "#e8590c"),
]

# How these three update, said as it is (the owner's second check, Dec 9, 2026, found them still missing).
HOW_FOR = {
    "accessibility": "It's a page of Hearth Settings, and updates with Hearth Settings in the Hearth Store.",
    "reader": "It's KDE's Okular under a Hearth name. It's part of Hearth OS and updates with Hearth OS.",
    "windows-app": "It opens when you open a .exe or .msi file. It's part of Hearth OS. For now it updates with Hearth OS itself; its own updates in the Hearth Store are on the way.",
}
WITH = {"accessibility": "settings"}

# Built-in entries that had no group: where each sits on the Hearth parts page.
GROUPS = {"controller": "desktop", "file-chooser": "desktop"}


def fix(cat):
    changed = False
    by_id = {a["id"]: a for a in cat["apps"]}
    opens = {a.get("open") for a in cat["apps"]}
    for aid, name, short, opn, line, icon, c1, c2 in APPS:
        if aid in by_id or (opn in opens and aid not in HOW_FOR):
            continue
        entry = {"id": aid, "name": name, "short": short, "card": line, "tagline": line, "about": f"{line}. {HOW_FOR.get(aid, HOW)}", "icon": icon, "from": c1, "to": c2,
                 "kind": "builtin", "group": "apps", "open": opn, "inImage": True}
        if aid in WITH and WITH[aid] in by_id:
            entry["with"] = WITH[aid]
        cat["apps"].append(entry)
        changed = True
    for a in cat["apps"]:
        if a.get("kind") != "builtin":
            continue
        if not a.get("group"):
            a["group"] = GROUPS.get(a["id"], "apps")
            changed = True
        for k, v in (("short", a.get("name", "")), ("tagline", a.get("card", "")), ("card", a.get("tagline", "")), ("about", (a.get("tagline") or a.get("card") or a.get("name", "")) + "."), ("icon", a.get("name", "?")[:1])):
            if not a.get(k) and v:
                a[k] = v
                changed = True
    if changed:
        cat["serial"] = int(cat.get("serial", 0)) + 1
    return changed


if __name__ == "__main__":
    for path in sys.argv[1:]:
        cat = json.load(open(path))
        if fix(cat):
            with open(path, "w") as f:
                json.dump(cat, f, indent=2, ensure_ascii=False)
                f.write("\n")
            print(f"{path}: updated, serial {cat['serial']}, {len(cat['apps'])} entries")
        else:
            print(f"{path}: nothing to add")

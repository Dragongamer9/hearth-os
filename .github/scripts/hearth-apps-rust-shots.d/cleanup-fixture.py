#!/usr/bin/env python3
"""Made-up things for Hearth Cleanup's pictures (docs/mockups/hearth-cleanup, the boards' own words and numbers): a look
(scan.json, as the app keeps it) for the PC (boards 01-03) and one for the ROG Xbox Ally (board 04), and its settings.

  cleanup-fixture.py HOME PC.json ALLY.json      make them (HOME: the made-up home folder, its settings in HOME/.config)
  cleanup-fixture.py --check HOME                 the settings are as they were made (opening the app wrote nothing)
"""
import json, os, sys, time, calendar

G = 1024 ** 3
T = 1024 ** 4


def ts(y, m, d):
    return calendar.timegm((y, m, d, 12, 0, 0))


def settings_body(home):
    return {"auto": True, "often": "low", "lowPct": 15, "trashDays": 7, "notGaming": True,
            "leaveOut": ["~/Projects/noclip-protocol", "/mnt/games/SteamLibrary"]}


def item(id, group, label, size, ticked, how="Remove", **kw):
    d = {"id": id, "group": group, "label": label, "size": int(size), "ticked": ticked, "how": how, "paths": [], "saves": [], "up_to": False}
    d.update(kw)
    return d


def pc(home):
    h = home
    drives = [
        {"name": "This PC", "mount": "/", "kind": "2 TB NVMe", "total": int(1.86 * T), "free": int(222 * G), "writable": True},
        {"name": "Games", "mount": "/mnt/games", "kind": "/mnt/games", "total": int(3.6 * T), "free": int(1.3 * T), "writable": True},
        {"name": "USB · BACKUP", "mount": "/run/media/me/BACKUP", "kind": "USB", "total": int(931 * G), "free": int(640 * G), "writable": True},
    ]
    blocks = [
        {"id": "games", "name": "Games", "size": 712 * G, "parts": [["Steam", 588 * G], ["Epic", 74 * G], ["GOG", 31 * G], ["Beacon", 19 * G]], "note": ""},
        {"id": "files", "name": "Your files", "size": 401 * G, "parts": [["Videos", 212 * G], ["Pictures", 96 * G], ["Projects", 61 * G], ["Downloads", 32 * G]], "note": ""},
        {"id": "ai", "name": "AI models", "size": 148 * G, "parts": [["Ollama", 92 * G], ["Colibri", 41 * G], ["Forge", 15 * G]], "note": ""},
        {"id": "other", "name": "Other", "size": 120 * G, "parts": [["logs", int(2.1 * G)], ["Docker", 18 * G], ["…", 100 * G]], "note": ""},
        {"id": "apps", "name": "Apps", "size": 96 * G, "parts": [["Flatpak", 58 * G], ["Store", 22 * G], ["Bottles", 16 * G]], "note": ""},
        {"id": "proton", "name": "Proton and Wine", "size": 72 * G, "parts": [["prefixes", 72 * G]], "note": "4.6 GB left from removed games"},
        {"id": "caches", "name": "Caches", "size": int(38.4 * G), "parts": [["can go", int(38.4 * G)]], "note": "can go"},
        {"id": "os", "name": "Hearth OS", "size": 31 * G, "parts": [["system", 31 * G]], "note": "this and the last version"},
        {"id": "trash", "name": "Trash", "size": int(8.4 * G), "parts": [["Trash", int(8.4 * G)]], "note": "can go"},
    ]
    items = [
        item("shader", "Caches", "Shader caches of games you haven't played in 60 days", 14.1 * G, True),
        item("steam-dl", "Caches", "Steam's download leftovers", 6.8 * G, True),
        item("app-caches", "Caches", "App caches (browser, Discord, Spotify…)", 7.3 * G, True),
        item("debs", "Caches", "Debian's downloaded packages", 3.9 * G, True, {"Run": {"argv": ["apt-get", "clean"], "admin": True}}),
        item("flatpak", "Caches", "Unused Flatpak runtimes", 4.6 * G, True, {"Run": {"argv": ["flatpak", "uninstall", "--unused"], "admin": False}}),
        item("thumbs", "Caches", "Picture thumbnails", 0.9 * G, True),
        item("logs", "Caches", "System logs older than 2 weeks (kept for Send logs till then)", 0.8 * G, True, {"Run": {"argv": ["journalctl", "--vacuum-time=2weeks"], "admin": True}}),
        item("trash", "Trash", "142 files, the oldest from Oct 3", 8.4 * G, True, "EmptyTrash"),
        item("prefix-1245620", "Left", "Proton prefix of Elden Ring (last used Oct 30) · has saves", 3.2 * G, False, "Trash", saves=[h + "/x/saves"]),
        item("prefixes", "Left", "Proton prefixes of 4 other removed games · no saves", 1.4 * G, True, "Trash"),
        item("data-studio", "Left", "Hearth Studio's data (the app isn't here any more)", 2.1 * G, False, "Trash"),
        item("old-versions", "Left", "Old Store app versions kept as a fallback (each app keeps the last one)", 3.0 * G, True),
        item("docker", "Bigger", "Docker images not used in 90 days", 11.6 * G, False, {"Run": {"argv": ["docker"], "admin": False}}),
        item("ollama-llama3:70b", "Bigger", "Ollama model not used in 60 days (llama3:70b)", 39.0 * G, False, {"Run": {"argv": ["ollama"], "admin": False}}),
        item("bottles", "Bigger", "Bottles snapshots older than 30 days", 5.2 * G, False, "Trash"),
    ]
    big = [
        {"path": h + "/Downloads/TRS2010EE.iso", "size": int(7.9 * G), "opened": ts(2025, 3, 9), "is_dir": False, "files": 1},
        {"path": h + "/Downloads/Win11_24H2_English_x64.iso", "size": int(5.8 * G), "opened": ts(2025, 10, 2), "is_dir": False, "files": 1},
        {"path": h + "/Videos/Raw/truck-console-build.mp4", "size": int(18.4 * G), "opened": ts(2025, 9, 14), "is_dir": False, "files": 1},
        {"path": h + "/Projects/gravesleep-old-godot", "size": int(12.2 * G), "opened": ts(2025, 8, 3), "is_dir": True, "files": 4211},
        {"path": h + "/Videos/Capture/2025-recordings", "size": int(31.0 * G), "opened": ts(2025, 7, 20), "is_dir": True, "files": 64},
        {"path": h + "/Downloads/hearth-os-1.9.iso", "size": int(3.1 * G), "opened": ts(2025, 11, 1), "is_dir": False, "files": 1},
        {"path": h + "/Projects/Forge tests/blender-cache", "size": int(4.6 * G), "opened": ts(2025, 10, 22), "is_dir": True, "files": 812},
    ]
    dups = [
        {"name": "IMG_4021.MOV", "size": int(2.4 * G), "keep": h + "/Pictures/iCloud/2024/IMG_4021.MOV", "others": [h + "/Downloads/IMG_4021.MOV", h + "/Videos/Phone/IMG_4021.MOV"], "link": False},
        {"name": "qwen-32b.gguf", "size": 19 * G, "keep": h + "/.ollama/qwen-32b.gguf", "others": [h + "/Projects/Ithil/qwen-32b.gguf"], "link": True},
        {"name": "Photo exports (212 pictures)", "size": int(2.1 * G), "keep": h + "/Pictures/x", "others": [h + "/Pictures/Export (old)/x"], "link": False},
        {"name": "Game installers", "size": int(0.2 * G), "keep": h + "/Games/x", "others": [h + "/Downloads/x"] * 6, "link": False},
    ]
    lately = [
        {"name": "Cyberpunk 2077 update", "grew": 38 * G, "mark": "CP"},
        {"name": "A new Ollama model", "grew": 19 * G, "mark": "OL"},
        {"name": "Capture recordings", "grew": 12 * G, "mark": "CA"},
        {"name": "Shader caches", "grew": 6 * G, "mark": "SH"},
    ]
    ideas = [
        {"title": "Move 3 games to Games", "frees": 162 * G, "line": "Games has 1.3 TB free", "what": "games:/mnt/games", "ids": ["steam:1", "steam:2", "steam:3"]},
        {"title": "Recordings older than 30 days", "frees": 41 * G, "line": "Move to USB · BACKUP, or to Hearth Storage on chris-hearth", "what": "folder:" + h + "/Videos/Capture", "ids": []},
    ]
    last = {"when": ts(2026, 11, 24), "freed": int(21.6 * G), "auto": True, "in_trash": int(1.2 * G), "trash_until": ts(2026, 12, 1), "trashed": ["a", "b", "c"]}
    return {"when": int(time.time()), "device": "chris-hearth", "drives": drives, "blocks": blocks, "items": items, "big": big, "dups": dups,
            "lately": lately, "week_grew": 75 * G, "days_left": 21, "ideas": ideas, "last": last}


def ally(home):
    s = pc(home)
    s["device"] = "ROG Xbox Ally"
    s["drives"] = [{"name": "This PC", "mount": "/", "kind": "1 TB SSD", "total": 931 * G, "free": 84 * G, "writable": True},
                   {"name": "microSD", "mount": "/run/media/me/SD", "kind": "microSD card", "total": 476 * G, "free": 300 * G, "writable": True}]
    s["blocks"] = [{"id": "games", "name": "Games", "size": 540 * G, "parts": [["Steam", 540 * G]], "note": ""},
                   {"id": "files", "name": "Your files", "size": 110 * G, "parts": [["Videos", 110 * G]], "note": ""},
                   {"id": "caches", "name": "Caches", "size": int(21.3 * G), "parts": [["can go", int(21.3 * G)]], "note": "can go"},
                   {"id": "trash", "name": "Trash", "size": int(2.4 * G), "parts": [["Trash", int(2.4 * G)]], "note": "can go"}]
    s["items"] = [
        item("shader", "Caches", "Shader caches of games not played in 60 days", 9.8 * G, True),
        item("steam-dl", "Caches", "Steam's download leftovers", 4.1 * G, True),
        item("app-caches", "Caches", "App caches", 3.6 * G, True),
        item("flatpak", "Caches", "Unused Flatpak runtimes", 3.8 * G, True, {"Run": {"argv": ["flatpak"], "admin": False}}),
        item("trash", "Trash", "38 files, the oldest from Nov 2", 2.4 * G, True, "EmptyTrash"),
        item("prefix-1716740", "Left", "Starfield's Proton prefix · has saves", 3.2 * G, False, "Trash", saves=[home + "/x"]),
        item("prefixes", "Left", "3 other removed games · no saves", 1.1 * G, True, "Trash"),
    ]
    s["ideas"] = [{"title": "Move 2 games to the microSD card", "frees": 96 * G, "line": "", "what": "games:/run/media/me/SD", "ids": []}]
    return s


def main():
    if sys.argv[1] == "--check":
        home = sys.argv[2]
        f = os.path.join(home, ".config/nimbus/cleanup.json")
        got = json.load(open(f))
        if got != settings_body(home):
            print("::error title=cleanup::opening Hearth Cleanup changed its settings: %s" % json.dumps(got)[:400])
            return 1
        for p in [".config/systemd/user/hearth-cleanup.timer", ".local/share/hearth/cleanup/scan.json"]:
            if os.path.exists(os.path.join(home, p)):
                print("::error title=cleanup::opening it for a picture wrote %s" % p)
                return 1
        return 0
    home, pcf, allyf = sys.argv[1:4]
    os.makedirs(os.path.join(home, ".config/nimbus"), exist_ok=True)
    json.dump(settings_body(home), open(os.path.join(home, ".config/nimbus/cleanup.json"), "w"))
    json.dump(pc(home), open(pcf, "w"))
    json.dump(ally(home), open(allyf, "w"))
    return 0


if __name__ == "__main__":
    sys.exit(main())

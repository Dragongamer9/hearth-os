#!/usr/bin/python3
"""Hearth Memory's pictures (hosts/hearth-ui/apps/memory; boards docs/mockups/hearth-memory): the boards' numbers as
the app's own Look (look.rs), shown through HEARTH_MEMORY_FIXTURE, with the boards' settings in two made-up homes.

  memory-fixture.py PC_HOME ALLY_HOME PC.json ALLY.json   write them
  memory-fixture.py --check PC_HOME ALLY_HOME             the settings are still exactly as written (opening it saved
                                                          nothing)
"""
import json
import math
import os
import sys

GB = 1024 ** 3


def g(x):
    return int(x * GB)


DEVICES = [
    {"id": "nv", "name": "chris-hearth", "letters": "NV", "sub": "RTX 5070 · its own 12 GB", "own_card": True, "ram": g(32), "ram_used": g(20), "vram": g(12),
     "online": True, "link": "2.5 Gb Ethernet", "role": "home server", "doing": "LENDING", "note": "Lends up to 8 of its 32 GB to your devices", "lent": g(6), "every": "the card and RAM lend"},
    {"id": "al", "name": "ROG Xbox Ally", "letters": "AL", "sub": "built-in Radeon · shared 16 GB", "own_card": False, "ram": g(16), "ram_used": g(9.9),
     "online": True, "link": "Wi-Fi 6E", "note": "Its caches kept on chris-hearth: 1.9 GB", "every": "up to 10 of 16 GB"},
    {"id": "lg", "name": "Legion Go S", "letters": "LG", "sub": "built-in Radeon · shared", "own_card": False, "ram": g(16), "ram_used": g(5), "online": False, "every": "up to 10 of 16 GB"},
    {"id": "lp", "name": "chris-hearth-laptop", "letters": "LP", "sub": "Intel UHD · shared 8 GB", "own_card": False, "ram": g(8), "ram_used": g(6.4),
     "online": True, "link": "Wi-Fi 6 · at work, through Tailscale", "doing": "BORROWING", "note": "Its caches kept on chris-hearth: 4.1 GB", "every": "up to 3 of 8 GB"},
]

LAN = [["RAM in the device", "60,000+ MB/s"], ["The device's own SSD", "3,000–7,000 MB/s"], ["2.5 Gb Ethernet", "~290 MB/s"], ["Wi-Fi", "~50–150 MB/s"], ["A microSD card", "~100 MB/s"]]


def speeds(rows):
    return [{"what": a, "how": b} for a, b in rows]


def history():
    out = []
    for i in range(120):
        x = i / 119
        a = 1.4 + 0.5 * math.sin(x * 9) + 0.9 * math.exp(-((x - 0.62) ** 2) / 0.02) + 0.15 * math.sin(x * 37)
        b = 1.6 + 0.4 * math.sin(x * 7 + 1) + 1.2 * math.exp(-((x - 0.55) ** 2) / 0.03) + 0.12 * math.cos(x * 41)
        out.append([round(a, 3), round(b, 3)])
    return out


def pc():
    devs = [dict(d, this=(d["id"] == "nv")) for d in DEVICES]
    return {
        "device": "chris-hearth", "kind": "Card",
        "ram": {"total": g(32), "apps": g(14.1), "cache": g(4.2), "lent": g(3.1), "free": g(10.6)},
        "card": {"name": "RTX 5070", "vendor": "nvidia", "total": g(12), "used": g(9.2), "games": g(8.8), "desktop": g(0.4), "lent": g(2.8), "knows_overflow": True},
        "speeds": speeds([["Card's own memory", "672 GB/s"], ["The PC's RAM", "~80 GB/s"], ["Through the card's slot", "~55 GB/s"], ["The SSD (swap)", "~7 GB/s"]]),
        "slot": "55", "ram_to_card": g(2.8), "card_to_ram": g(3.1), "running": "Cyberpunk 2077",
        "events": [
            {"title": "Cyberpunk 2077 wanted 13.6 GB on a 12 GB card", "line": "3.1 GB of the textures it uses least went to RAM instead. It kept running at 71 fps instead of stuttering. Hearth gave the card back the 2.8 GB of RAM overflow first."},
            {"title": "Forge's model didn't fit on the card", "line": "At 4:12 AM, 22 GB model: 11 GB on the card, 11 GB in RAM. Slower than all on the card, but it ran instead of stopping."},
        ],
        "devices": devs, "lan": speeds(LAN), "helper": {"installed": True, "on": True}, "limit_support": False, "history": history(),
        # Hearth Memory's helper's own status (hearth-memory-root status) on an Nvidia PC
        "sys_installed": True, "nvidia_driver": "595.58",
        "sys": {"ok": True, "rev": 1, "nvidiaDriver": "595.58",
                "card": {"supported": True, "backend": "cuda", "on": True, "gb": 4, "running": True, "size": g(4), "used": g(2.8), "paused": ""},
                "limit": {"supported": False, "kind": None, "why": "Nvidia's driver decides how much RAM a game may borrow (driver 595 or newer does it by itself); Hearth can't set it."}},
    }


def pc_radeon():
    """The same PC with a Radeon card: games may borrow RAM up to a limit (a start-up setting)."""
    p = pc()
    p["card"] = {"name": "RX 7800 XT", "vendor": "amd", "total": g(16), "used": g(13.1), "games": g(12.2), "desktop": g(0.9), "lent": g(2.1), "knows_overflow": True}
    p["speeds"][0] = {"what": "Card's own memory", "how": "624 GB/s"}
    p["nvidia_driver"] = ""
    p["sys"] = {"ok": True, "rev": 1, "nvidiaDriver": "",
                "card": {"supported": True, "backend": "opencl", "on": True, "gb": 4, "running": True, "size": g(4), "used": g(2.1), "paused": ""},
                "limit": {"supported": True, "kind": "card", "lo": 2, "hi": 28, "gb": 8, "nowGb": 8, "gttNow": g(8)}}
    p["limit_support"] = True
    return p


def ally():
    devs = [dict(d, this=(d["id"] == "al")) for d in DEVICES]
    return {
        "device": "ROG Xbox Ally", "kind": "Shared",
        "ram": {"total": g(16), "apps": g(4.8), "cache": g(1.2), "free": g(2.2)},
        "shared": {"gpu": "built-in Radeon", "bios": g(1), "graphics": g(7.6), "processor": g(4.8), "cache": g(1.2), "free": g(2.2), "limit": g(8), "linux_limit": g(8)},
        "speeds": speeds([["The shared memory", "~90 GB/s"], ["The SSD (swap)", "~7 GB/s"]]),
        "running": "Elden Ring",
        "games": [
            {"appid": "1245620", "name": "Elden Ring", "letters": "ER", "exe": "eldenring.exe", "before": "saw 1 GB of VRAM, picked Low", "now": "now sees 10 GB", "fixed": True},
            {"appid": "990080", "name": "Hogwarts Legacy", "letters": "HL", "exe": "HogwartsLegacy.exe", "before": "refused to start under 4 GB", "now": "starts now", "fixed": True},
            {"appid": "1716740", "name": "Starfield", "letters": "SF", "exe": "Starfield.exe", "before": "", "now": "", "fixed": False, "fine": True},
        ],
        "devices": devs,
        "link_now": {"to": "chris-hearth", "speed": "142 MB/s", "rtt": "3 ms", "faster": "the Ally's microSD card", "slower": "the Ally's own SSD and RAM"},
        "net": [{"name": "Shader caches", "size": "1.2 GB", "ok": True}, {"name": "Texture and download caches", "size": "0.7 GB", "ok": True}, {"name": "AI model files (Ithil, Forge)", "size": "4.1 GB", "ok": True},
                {"name": "Running programs' memory", "size": "never: Wi-Fi drops would freeze the device", "ok": False}],
        "heavy": [{"letters": "FO", "name": "Forge · a 3D model from a picture", "line": "done on chris-hearth's RTX 5070 in 41 s · it would take 9 min here", "tag": "SENT"},
                  # Ithil's row only once her own app can be sent there (her code isn't reachable from hearth-os)
                  {"letters": "ST", "name": "Shader caches for new games", "line": "built on your devices with the same graphics, kept on chris-hearth, copied here overnight", "tag": "TONIGHT"}],
        "lan": speeds(LAN), "limit_support": True,
        "sys_installed": True,
        # Hearth Link's memory.status "ai" (Ithil's model sent to chris-hearth, with a Compare done)
        "hl": {"ai": {"wanted": True, "using": True, "model": "qwen3:32b", "routes": {"last": "there", "why": ""},
                      "compare": {"model": "qwen3:32b", "to": "chris-hearth", "thereS": 41.0, "hereS": 540.0}}},
        "sys": {"ok": True, "rev": 1,
                "card": {"supported": False, "why": "This device has no graphics card of its own: its graphics already share the RAM."},
                "limit": {"supported": True, "kind": "apu", "lo": 2, "hi": 11, "bios": g(1), "gb": 9, "nowGb": 7, "gttNow": g(7), "trial": ""}},
    }


SETTINGS_PC = {"on": True, "ramFromCard": True, "ramFromCardGb": 4, "gamesBorrow": True, "gamesBorrowGb": 8, "aiBoth": True}
SETTINGS_ALLY = {"on": True, "limitGb": 10, "cachesOnOthers": True, "lend": False, "lendGb": 4, "sendTo": "chris-hearth", "mobile": "never", "heavySent": True, "ithilThere": True}


def settings_file(home):
    return os.path.join(home, ".config", "nimbus", "memory.json")


def write(home, data):
    os.makedirs(os.path.dirname(settings_file(home)), exist_ok=True)
    with open(settings_file(home), "w") as f:
        json.dump(data, f)


def main(argv):
    if argv[:1] == ["--check"]:
        bad = []
        for home, want in ((argv[1], SETTINGS_PC), (argv[2], SETTINGS_ALLY)):
            try:
                if json.load(open(settings_file(home))) != want:
                    bad.append(home)
            except (OSError, ValueError):
                bad.append(home)
        if bad:
            print("::error title=memory::its settings changed by themselves in " + ", ".join(bad))
            return 1
        return 0
    pc_home, ally_home, pc_json, ally_json = argv[:4]
    write(pc_home, SETTINGS_PC)
    write(ally_home, SETTINGS_ALLY)
    json.dump(pc(), open(pc_json, "w"))
    json.dump(ally(), open(ally_json, "w"))
    if len(argv) > 4:
        json.dump(pc_radeon(), open(argv[4], "w"))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

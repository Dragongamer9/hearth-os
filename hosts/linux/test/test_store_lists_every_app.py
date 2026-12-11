"""Every Hearth app in the app menu has an entry in the Hearth Store's list (the owner, Dec 8, 2026: "most Hearth apps
are missing from the Store's list": 44 of his PC's 59 Hearth menu entries had none, so the Store couldn't show them).
A menu entry is matched to a list entry by what it opens (the entry's "open"). Menu entries that aren't apps of their
own (a shortcut into Settings, a link handler, a hidden helper) are on the short skip list below, each with why."""
import glob
import json
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]

# Menu entries that are not apps to list on their own: name -> why.
NOT_APPS = {
    "Get Claude": "a shortcut to Settings › AI (Settings is listed)",
    "Game Mode": "the switch back to Game Mode (Game Mode host and Session are listed)",
    "Hearth Launcher": "the archived COSMIC desktop's helper",
    "Hearth Link": "the archived COSMIC desktop's helper (Hearth Link is listed as a service)",
    "Hearth Quick Access": "the archived COSMIC desktop's helper",
    "Hearth Storage": "the archived COSMIC desktop's helper",
}

# The image's own start for an app the list opens by its Store name: what the menu opens -> the list's id.
SAME_APP = {
    "hearth-filemanager": "files", "hearth-settings": "settings", "hearth-capture": "capture", "hearth-store-app": "store",
    "hearth-reliability": "reliability", "hearth-resmon": "resmon", "hearth-restore": "system-restore", "hearth-taskmanager": "task-manager",
    "hearth-forge-app": "part-hearth-forge-app",
}


def program(line):
    """What a command opens, as the list writes it: the program's name, plus hearth-tools' own app."""
    words = line.replace('"', " ").split()
    if not words:
        return ""
    name = words[0].rsplit("/", 1)[-1]
    if name == "hearth-tools" and "--app" in words:
        return f"hearth-tools --app {words[words.index('--app') + 1]}"
    if name == "hearth-disks" and "--usb" in words:
        return "hearth-disks --usb"
    return name


def menu_entries():
    """(name, what it opens, where it's written) for every Hearth menu entry the Debian image gets that people see."""
    out = {}

    def take(text, src):
        for blk in re.split(r"\[Desktop Entry\]", text)[1:]:
            blk = blk.split("\nDESKTOP")[0].split("\nEOF")[0]
            get = lambda k: (re.search(rf"^{k}=(.*)$", blk, re.M) or [None, ""])[1].strip()
            if get("Name") and not get("Name").startswith("$") and get("Exec") and get("NoDisplay").lower() != "true" and get("Type") in ("", "Application"):
                out.setdefault(get("Name"), (program(get("Exec")), src))

    files = glob.glob(str(ROOT / "os/system_files/usr/share/applications/hearth-*.desktop")) + glob.glob(str(ROOT / "hosts/hearth-tools/desktop/*.desktop"))
    for f in sorted(files):
        take(Path(f).read_text(errors="ignore"), Path(f).name)
    take((ROOT / "os-bases/peppermint/build.sh").read_text(), "build.sh")
    take((ROOT / "hosts/hearth-office/linux/install.sh").read_text(), "hearth-office")
    build = (ROOT / "os-bases/peppermint/build.sh").read_text()
    # build.sh's own templates: hearth_time_entry clock Clock "…", gaming_entry hearth-saves "Saves" …
    for m in re.finditer(r'^\s*hearth_time_entry (\S+) (\S+|"[^"]+") ', build, re.M):
        out.setdefault(m.group(2).strip('"'), (f"hearth-{m.group(1)}", "build.sh"))
    for m in re.finditer(r'^\s*gaming_entry (hearth-\S+) "([^"]+)"', build, re.M):
        out.setdefault(m.group(2), (m.group(1), "build.sh"))
    return {n: v for n, v in out.items() if "hearth" in v[0] or n.startswith("Hearth") or v[1].startswith("hearth-")}


class StoreListsEveryApp(unittest.TestCase):
    def setUp(self):
        self.cat = json.loads((ROOT / "os/system_files/usr/share/hearth/store/catalog.json").read_text())
        self.opens = {program(a.get("open", "")): a["id"] for a in self.cat["apps"] if a.get("open")}
        self.ids = {a["id"] for a in self.cat["apps"]}

    def test_every_menu_app_is_in_the_stores_list(self):
        missing = []
        for name, (opens, src) in sorted(menu_entries().items()):
            if name in NOT_APPS:
                continue
            if opens not in self.opens and SAME_APP.get(opens) not in self.ids:
                missing.append(f"{name} (opens {opens}; from {src})")
        self.assertFalse(missing, "these Hearth apps have no entry in the Hearth Store's list (add one with \"open\", or put it in NOT_APPS with why): " + "; ".join(missing))

    def test_the_tool_that_adds_them_has_nothing_left_to_add(self):
        import importlib.util
        spec = importlib.util.spec_from_file_location("sba", ROOT / "tools/store-builtin-apps.py")
        tool = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(tool)
        cat = json.loads(json.dumps(self.cat))
        self.assertFalse(tool.fix(cat), "run python3 tools/store-builtin-apps.py on the Store's list")

    def test_the_three_the_second_check_found_are_listed(self):
        # The owner's second check, Dec 9, 2026: Accessibility, Reader and Windows App still had no entry.
        for aid in ("accessibility", "reader", "windows-app"):
            self.assertIn(aid, self.ids)

    def test_the_skip_list_is_only_for_entries_that_exist(self):
        names = set(menu_entries())
        gone = sorted(n for n in NOT_APPS if n not in names)
        self.assertFalse(gone, f"{gone} aren't menu entries any more: take them off NOT_APPS")

    def test_every_built_in_entry_says_where_it_goes_and_how_it_updates(self):
        for a in self.cat["apps"]:
            if a.get("kind") != "builtin":
                continue
            self.assertIn(a.get("group"), ("apps", "desktop", "gamemode", "looks", "services"), f"{a['id']} has no group")
            for k in ("name", "short", "tagline", "card", "about", "icon"):
                self.assertTrue(a.get(k), f"{a['id']} has no {k}")


if __name__ == "__main__":
    unittest.main()

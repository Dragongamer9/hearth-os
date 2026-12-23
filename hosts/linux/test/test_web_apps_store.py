"""Hearth's web apps update from the Hearth Store (red flags 13 and 14). Dec 22, 2026: Calculator, Photos, Office and 31 more
only changed with a whole Hearth OS release, so the new Edit layout couldn't reach anyone."""
import json
import re
import runpy
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
WEB = runpy.run_path(str(ROOT / ".github/scripts/web-apps-send.py"))
QU = (ROOT / ".github/workflows/quick-update.yml").read_text()


class WebApps(unittest.TestCase):
    def setUp(self):
        self.cat = json.loads((ROOT / "os/system_files/usr/share/hearth/store/catalog.json").read_text())

    def test_every_web_app_in_the_image_can_update(self):
        opts = {x.strip() for x in re.search(r"options: \[([^\]]*)\]", QU, re.S).group(1).replace("\n", " ").split(",")}
        parts = (ROOT / "hosts/hearth-ui/apps/store/src/parts.rs").read_text()
        for c in sorted((ROOT / "hosts").glob("*/tauri.conf.json")):
            n = c.parent.name
            if n in ("hearth-rs", "hearth-gaming"):
                continue    # the older Game Mode; Hearth Games, Saves, Mods and Controller Lab have parts of their own
            self.assertIn(n, opts, f"{n} can't be sent to the Store")
            if n != "hearth-trivet":    # a Store app, not in the image
                self.assertIn(n, WEB["APPS"])
                self.assertIn(f'("{n}", "{n}", "/usr/bin/{n}")', parts, f"{n}'s Store copy would never run")

    def test_their_entries(self):
        ids = {a["id"] for a in self.cat["apps"]}
        named = [x for first, others in WEB["APPS"].values() for x in [first] + others]
        self.assertEqual(len(named), len(set(named)))
        self.assertEqual(set(named) - ids, set())
        for app in WEB["APPS"]:
            WEB["carry"](self.cat, app)
        by = {a["id"]: a for a in self.cat["apps"]}
        self.assertEqual(by["calendar"]["with"], "clock")
        self.assertIn("together with Clock", by["calendar"]["about"])
        self.assertEqual(by["clock"]["partId"], "hearth-time")
        for i in named:
            self.assertNotIn("on the way", by[i]["about"], i)

    def test_numbers(self):
        n = WEB["next_number"]
        self.assertEqual(n({}, "1.18"), "1.18.1")
        self.assertEqual(n({"part": {"version": "1.18.9"}}, "1.18"), "1.18.10")
        self.assertEqual(n({"part": {"version": "1.18.9"}}, "1.19"), "1.19.1")


if __name__ == "__main__":
    unittest.main()

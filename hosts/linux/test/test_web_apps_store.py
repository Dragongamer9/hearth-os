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

    def test_the_rust_apps_go_together(self):
        """One build makes them all, so a change they share is one send; only apps the Store already has."""
        d = {"apps": [{"part": {"id": "hearth-files-app", "path": "hearth-files-app"}}, {"part": {"id": "mantel", "path": "shell"}}, {"part": {"id": "hearth-trivet", "path": "hearth-trivet"}}, {}]}
        self.assertEqual(WEB["ui_parts"](d, {"hearth-files-app", "hearth-studio-app", "mantel"}), ["hearth-files-app"])
        self.assertIn("web-apps-send.py send-ui", QU)

    def test_a_refused_release_is_tried_again(self):
        """GitHub's 403 lost three 40-minute builds (Settings 1.18.33 twice, Mantel 1.18.37)."""
        self.assertIn('for n in 1 2 3 4 5 6; do', QU)
        g = WEB["release"].__globals__
        did, was = [], (g["subprocess"], g["time"])

        def run(c, **k):
            did.append(c)
            return type("R", (), {"returncode": int("create" in c and "main" not in c), "stdout": "7\n"})
        g["subprocess"] = type("S", (), {"run": staticmethod(run)})
        g["time"] = type("T", (), {"sleep": staticmethod(lambda s: None)})
        try:
            import os
            os.environ.setdefault("GITHUB_SHA", "abc")
            self.assertTrue(WEB["release"]("o/r", "x", "1.18.1", "f", "t", "n"))
        finally:
            g["subprocess"], g["time"] = was
        made = [c for c in did if "create" in c]
        self.assertEqual(len(made), 2, "main right after the first refusal: waiting it out took 10 minutes an app")
        self.assertIn("main", made[-1])
        self.assertNotIn("main", made[0])

    def test_a_batch_that_stopped_halfway_is_picked_up(self):
        """Dec 23, 2026: 21 apps were released, then one number was already taken: the run stopped, the Store's list never
        got any of them and the 90-minute build was gone."""
        sha = "a" * 40
        rel = {"body": f"- x\n\nA quick update through the Hearth Store, for Hearth OS 1.18. SHA-256: {'b' * 64}\nBuilt from {sha}.\n",
               "assets": [{"name": "app-1.18.3.tar.gz", "browser_download_url": "https://github.com/f", "size": 5}]}
        self.assertEqual(WEB["fits"](rel, "app", "1.18.3", sha), ("https://github.com/f", "b" * 64, 5))
        self.assertIsNone(WEB["fits"](rel, "app", "1.18.3", "c" * 40), "another commit's release is never taken for this one")
        self.assertIsNone(WEB["fits"](None, "app", "1.18.3", sha))
        self.assertEqual(WEB["bump"]("1.18.9"), "1.18.10")
        self.assertIn("web-apps-send.py adopt", QU)
        self.assertIn("name: ui-apps", QU, "the build is kept, so only the send runs again")

    def test_a_note_for_one_app_is_only_on_that_app(self):
        every = ["The new editor", "hearth-forge-app: Hero build"]
        self.assertEqual(WEB["notes_for"]("hearth-forge-app", every), ["The new editor", "Hero build"])
        self.assertEqual(WEB["notes_for"]("hearth-overlay", every), ["The new editor"])

    def test_numbers(self):
        n = WEB["next_number"]
        self.assertEqual(n({}, "1.18"), "1.18.1")
        self.assertEqual(n({"part": {"version": "1.18.9"}}, "1.18"), "1.18.10")
        self.assertEqual(n({"part": {"version": "1.18.9"}}, "1.19"), "1.19.1")


if __name__ == "__main__":
    unittest.main()

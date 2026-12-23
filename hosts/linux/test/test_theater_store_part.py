"""Red flag 13 for Hearth Theater (hosts/hearth-theater): it updates from the Hearth Store (main and test), and every
place that opens it finds the Store's copy, with the built-in /usr/bin/hearth-theater whenever that copy is missing or
fails (red flag 2). The image installs /usr/bin/hearth-theater as the program itself (no two-line start), so the Store
writes a start of its own (parts.rs APP_PARTS) and Mantel, Settings and Game Mode go through hearth-part themselves."""
import os
import pathlib
import re
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
LINE = ('[ -n "$HOME" ] && [ -e "$HOME/.local/share/hearth/parts/hearth-theater/part.json" ] && [ -x /usr/libexec/hearth/hearth-part ] '
        '&& exec /usr/libexec/hearth/hearth-part run hearth-theater /usr/bin/hearth-theater "$@"; exec /usr/bin/hearth-theater "$@"')


def read(p):
    return (ROOT / p).read_text(encoding="utf-8")


def options():
    q = read(".github/workflows/quick-update.yml")
    return {x.strip() for x in re.search(r"options: \[([^\]]*)\]", q, re.S).group(1).replace("\n", " ").split(",")}


class TheaterStorePart(unittest.TestCase):
    def test_it_is_a_quick_update_with_its_window_app(self):
        self.assertIn("hearth-theater", options())
        q = read(".github/workflows/quick-update.yml")
        branch = q.split('elif [ "$APP" = hearth-theater ]; then', 1)[1].split("\n          elif ", 1)[0]
        self.assertIn("cargo-part-build.sh hearth-theater hearth-theater", branch)
        for f in ("theater/electron/main.js", "theater/electron/preload.js", "theater/ui/index.html", "theater/src/reader.js"):
            self.assertIn(f, branch, f"{f} must be in the part (laid out as Hearth's Electron carries it)")
        self.assertIn("share/applications/hearth-theater.desktop", branch)
        self.assertIn('echo "INNER=hearth-theater"', branch)
        self.assertNotIn("hearth-electron/", branch.split("never shipped here")[1], "the image's Chromium is used, never shipped")
        self.assertIn('"hearth-theater": "Theater"', q)
        # the catalog's own entry (id "theater") is the one that gets the part: found by what it opens
        self.assertRegex(read("os/system_files/usr/share/hearth/store/catalog.json"), r'"open": "hearth-theater"')
        # its menu entry (as the image writes it) comes with it
        d = read("hosts/hearth-theater/share/applications/hearth-theater.desktop")
        self.assertIn("Exec=/usr/bin/hearth-theater", d)
        self.assertIn("StartupWMClass=hearth-theater", d)
        # Electron's own lists of what it carries match what the part carries
        pkg = read("hosts/electron/package.json")
        for frm, to in (("../hearth-theater/electron", "theater/electron"), ("../hearth-theater/ui", "theater/ui"), ("../hearth-theater/src", "theater/src")):
            self.assertIn(f'"from": "{frm}", "to": "{to}"', pkg)

    def test_every_place_that_opens_theater_goes_through_hearth_part(self):
        q = read("hosts/linux/desktop/shell/SetGames.qml")
        self.assertIn("page.app(page.theaterStart", q)
        self.assertNotIn('page.app(["hearth-theater"]', q)
        mantel = re.search(r'theaterStart: \["/bin/sh", "-c", "((?:[^"\\]|\\.)*)", "hearth-theater"\]', q).group(1).replace('\\"', '"')
        self.assertEqual(mantel, LINE)
        g = read("hosts/hearth-ui/apps/settings/src/cats/gaming/games.rs")
        self.assertIn("app(THEATER_START.to_vec()", g)
        self.assertNotIn('vec!["hearth-theater"]', g)
        settings = re.search(r'THEATER_START: \[&str; 4\] = \["/bin/sh", "-c", "((?:[^"\\]|\\.)*)", "hearth-theater"\]', g).group(1).replace('\\"', '"')
        self.assertEqual(settings, LINE)
        parts = read("hosts/hearth-ui/apps/store/src/parts.rs")
        self.assertIn('exec /usr/libexec/hearth/hearth-part run {id} {builtin} {tell}\\"$@\\"; exec {builtin} {tell}\\"$@\\"', parts)
        self.assertIn("place_app_start(&p.id)", parts)
        self.assertIn("remove_app_start(id)", parts)
        store = read("hosts/hearth-ui/apps/store/src/main.rs")
        self.assertIn("parts::app_open_command(&e.open)", store, "the Store's Open runs the start")
        core = read("hosts/hearth-core/src/theater.rs")
        self.assertIn('"run".into(), PART.into()', core)
        self.assertRegex(core, r"let \(bin, mut args\) = command\(\)")
        # nothing else starts Theater by its built-in path or by name
        for p in ROOT.joinpath("hosts").rglob("*"):
            if p.suffix not in (".qml", ".js", ".rs", ".py", ".sh", ".kt") or "hearth-theater" in p.parts or "node_modules" in p.parts or "target" in p.parts:
                continue
            if "/test" in str(p) or p.name.endswith(".test.js"):
                continue
            t = p.read_text(encoding="utf-8", errors="ignore")
            for bad in ('["hearth-theater"', 'vec!["hearth-theater"', 'Command::new("hearth-theater")', 'Command::new("/usr/bin/hearth-theater")'):
                self.assertNotIn(bad, t, f"{p.relative_to(ROOT)} starts Theater without hearth-part")

    def test_the_start_runs_the_copy_and_falls_back(self):
        """The start line itself, run by sh with the helper and the built-in program stood in for."""
        with tempfile.TemporaryDirectory() as d:
            d = pathlib.Path(d)
            out = d / "out"
            helper, builtin = d / "hearth-part", d / "hearth-theater"
            helper.write_text(f'#!/bin/sh\necho "part $*" > {out}\n')
            builtin.write_text(f'#!/bin/sh\necho "builtin $*" > {out}\n')
            for f in (helper, builtin):
                f.chmod(0o755)
            line = LINE.replace("/usr/libexec/hearth/hearth-part", str(helper)).replace("/usr/bin/hearth-theater", str(builtin))
            home = d / "home"
            env = dict(os.environ, HOME=str(home))

            def run():
                subprocess.run(["/bin/sh", "-c", line, "hearth-theater", "--fullscreen"], env=env, check=True)
                return out.read_text().strip()

            self.assertEqual(run(), "builtin --fullscreen", "no copy: the built-in one")
            pj = home / ".local/share/hearth/parts/hearth-theater/part.json"
            pj.parent.mkdir(parents=True)
            pj.write_text("{}")
            self.assertEqual(run(), f"part run hearth-theater {builtin} --fullscreen", "a copy: through hearth-part")
            helper.chmod(0o644)
            self.assertEqual(run(), "builtin --fullscreen", "no helper: the built-in one")

    def test_the_window_app_and_its_fallback(self):
        main = read("hosts/hearth-theater/src/main.rs")
        self.assertIn('cmd.env("HEARTH_THEATER_MAIN", m)', main)
        self.assertIn('cmd.env_remove("HEARTH_THEATER_MAIN")', main, "never inherited")
        self.assertIn("electron_has_theater", main, "an Electron without Theater would open Hearth's own window")
        start = read("hosts/electron/src/start.js")
        self.assertIn("require('./theater-pick')", start)
        self.assertRegex(start, r"try \{\s*require\(own\)")
        self.assertIn("require(builtInTheater(app))", start)
        self.assertIn('"to": "theater-store-copy"', read("hosts/electron/package.json"))
        self.assertTrue((ROOT / "hosts/electron/theater-store-copy").is_file())
        self.assertTrue((ROOT / "hosts/electron/test/theater-pick.test.js").is_file())

    def test_theater_sync_reads_the_same_folder_whichever_copy_runs(self):
        """Hearth Link's Theater sync (phase 1) never starts Theater: it reads and writes Theater's own folder, which
        the Store's copy and the built-in one share."""
        sync = read("hosts/hearth-link/src/sync.rs")
        self.assertIn('.join("hearth-theater")', sync)
        self.assertIn('"HEARTH_THEATER_DIR"', sync)
        lib = read("hosts/hearth-theater/src/lib.rs")
        self.assertIn('"HEARTH_THEATER_DIR"', lib)
        self.assertRegex(lib, r'home\(\)\.join\("\.local/share"\)\)\.join\("hearth-theater"\)')
        for f in (ROOT / "hosts/hearth-link/src").glob("*.rs"):
            self.assertNotIn("/usr/bin/hearth-theater", f.read_text(encoding="utf-8"), f.name)


if __name__ == "__main__":
    unittest.main()

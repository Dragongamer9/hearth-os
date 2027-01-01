"""Red flag 13 (the owner, Nov 22): every app Hearth makes, Mantel included, can be updated from the Hearth Store. Every
pure-Rust app's program and Mantel are choices in Actions › Quick update (quick-update.yml), and Hearth's shortcuts never
call Mantel only at its built-in folder (a Store copy runs from the home folder: hearth-mantel-ipc)."""
import pathlib, re, unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
# helpers that are part of another app's quick update, not apps of their own
NOT_APPS = {"hearth-lightsd", "hearth-g15"}


class StoreParts(unittest.TestCase):
    def test_every_app_can_have_a_quick_update(self):
        q = (ROOT / ".github/workflows/quick-update.yml").read_text()
        m = re.search(r"options: \[([^\]]*)\]", q, re.S)
        opts = {x.strip() for x in m.group(1).replace("\n", " ").split(",")}
        self.assertIn("mantel", opts)
        for cargo in sorted((ROOT / "hosts/hearth-ui/apps").glob("*/Cargo.toml")):
            for name in re.findall(r'\[\[bin\]\]\s*name = "([^"]+)"', cargo.read_text()):
                if name not in NOT_APPS:
                    self.assertIn(name, opts, f"{name} ({cargo.parent.name}) can't get a quick update: add it to quick-update.yml")

    def test_a_service_runs_the_stores_copy(self):
        """The owner's Dec 5 bug: Hearth Link 1.18.4 was installed from the Store but its user service kept starting the
        built-in 1.18.0 (/usr/bin/hearth-link is the program itself, not a hearth-part start). Every user service in the
        image that starts a Store part directly must be in the Store's SERVICE_PARTS (its drop-in starts the copy)."""
        q = (ROOT / ".github/workflows/quick-update.yml").read_text()
        opts = {x.strip() for x in re.search(r"options: \[([^\]]*)\]", q, re.S).group(1).replace("\n", " ").split(",")}
        build = (ROOT / "os-bases/peppermint/build.sh").read_text()
        parts = (ROOT / "hosts/hearth-ui/apps/store/src/parts.rs").read_text()
        listed = set(re.findall(r'\("([a-z0-9-]+)", "[a-z0-9-]+\.service", "', parts))
        self.assertIn("hearth-link", listed)
        for prog in set(re.findall(r"^ExecStart=/usr/bin/([a-z0-9-]+)", build, re.M)):
            # /usr/bin/<prog> made as a hearth-part start: hearth_part_start, or one of the loops that write one
            wrapped = re.search(r'hearth_part_start "?%s\b' % re.escape(prog), build) or re.search(r"^for \w+ in [^\n]*\b%s\b[^\n]*; do\n(?:(?!^done)[^\n]*\n)*?[^\n]*hearth.part" % re.escape(prog), build, re.M)
            if prog in opts and not wrapped:
                self.assertIn(prog, listed, f"{prog}'s user service starts the built-in program, so its Store copy never runs: add it to SERVICE_PARTS in the Store's parts.rs")

    def test_raw_programs_in_the_image_have_a_store_start(self):
        """Any Store part whose /usr/bin program the image installs as the program itself needs a start that runs the
        Store's copy: APP_PARTS (an app) or SERVICE_PARTS (a service), else its copy never runs (Hearth Link, Dec 5)."""
        build = (ROOT / "os-bases/peppermint/build.sh").read_text()
        parts = (ROOT / "hosts/hearth-ui/apps/store/src/parts.rs").read_text()
        listed = set(re.findall(r'\("([a-z0-9-]+)", "[a-z0-9.-]+", "/usr/bin/', parts))
        self.assertIn("hearth-theater", listed)
        q = (ROOT / ".github/workflows/quick-update.yml").read_text()
        opts = {x.strip() for x in re.search(r"options: \[([^\]]*)\]", q, re.S).group(1).replace("\n", " ").split(",")}
        raw = set()
        for m in re.finditer(r"^for app in ([^;\n]+); do\n((?:(?!^done).*\n)*?)done", build, re.M):
            if 'install -Dm755 "/ctx/nimbus-app/$app" "/usr/bin/$app"' in m.group(2):
                raw |= set(m.group(1).split())
        self.assertIn("hearth-theater", raw, "the test reads build.sh's loop")
        for prog in sorted(raw & opts):
            wrapped = re.search(r"hearth_part_start %s\b" % re.escape(prog), build)
            self.assertTrue(wrapped or prog in listed, f"/usr/bin/{prog} is the program itself: its Store copy never runs (add it to APP_PARTS in the Store's parts.rs)")

    def test_shortcuts_find_the_mantel_thats_running(self):
        rc = (ROOT / "hosts/linux/desktop/labwc/rc.xml").read_text()
        self.assertNotIn("quickshell ipc -p $NIMBUS_SHARE/desktop/shell", rc)
        self.assertTrue((ROOT / "os/system_files/usr/bin/hearth-mantel-ipc").is_file())
        self.assertTrue((ROOT / "hosts/linux/desktop/shell/hearth-mantel-answer").is_file())


if __name__ == "__main__":
    unittest.main()

"""Server mode on a PC that still runs the Hearth OS 1.18.0 image's files, with the Home server helper's Store copy.

The owner's NVIDIA PC (Dec 16 and Dec 20, 2026: "server mode still busted opens but dosnt show anything on services and
just says starting"): the 1.18.0 image's hearth-home-server-helper hands its whole process over to the Store's copy
(through the image's hearth-system-part) whenever it is merely loaded for its checks, by the image's hearth-server-mode
(through hearth-home-server) or by hearth-home-server, with that program's command (`dash`). The image can't change, so
the Store's copy passes such a call on to the program it was meant for.

These tests run the REAL 1.18.0 files (the release commit's hearth-server-mode, hearth-home-server, hearth-system-part
and helper; only the helper's two fixed paths are pointed into a temporary folder) against this tree's helper as the
installed Store copy, and check `dash` gives the dashboard its status.
"""
import json
import os
import pathlib
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest

REPO = pathlib.Path(__file__).resolve().parents[3]
HELPER = REPO / "os/system_files/usr/libexec/nimbus/hearth-home-server-helper"
# The 1.18 release (main, Nov 24, 2026): the image ghcr.io/dragongamer9/hearth-peppermint the owner's PC runs.
IMAGE_118 = "6a674e8b715b275cbf6de859523256987fb8c5e8"
# What was on the owner's PC: the Store's Home server helper 1.18.3 (built Dec 12 from 4f7aa28, before Dec 16's fix).
STORE_1183 = "4f7aa28fa20c6a801c78c5a30c170886453a7983"


def git(*a, **kw):
    return subprocess.run(["git", "-C", str(REPO)] + list(a), capture_output=True, **kw)


def have_commit(c):
    if git("cat-file", "-e", c + "^{commit}").returncode == 0:
        return True
    # CI checks out one commit: fetch the release's alone (its files only, not the history).
    git("fetch", "-q", "--depth", "1", "origin", IMAGE_118, timeout=300)
    return git("cat-file", "-e", c + "^{commit}").returncode == 0


def need_image():
    if not have_commit(IMAGE_118):
        if os.environ.get("CI"):
            raise AssertionError("::error title=test_helper_pass_on::the 1.18 release commit %s couldn't be fetched" % IMAGE_118)
        raise unittest.SkipTest("the 1.18 release commit isn't in this clone")


def show(c, path):
    r = git("show", "%s:%s" % (c, path))
    if r.returncode != 0:
        raise AssertionError("git show %s:%s: %s" % (c, path, r.stderr.decode()))
    return r.stdout


def dash_ok(v):
    """ServerDash.qml's own check (dashOk) and what the 1.18.0 dashboard reads."""
    return (isinstance(v, dict) and isinstance(v.get("host"), str) and isinstance(v.get("status"), dict)
            and isinstance(v.get("facts"), list) and len(v["facts"]) >= 3 and isinstance(v.get("alerts"), list))


def last_json(text):
    lines = [l for l in text.strip().splitlines() if l.startswith("{")]
    return json.loads(lines[-1]) if lines else None


class OldImage(unittest.TestCase):
    """A 1.18.0 image (its shell folder, root helpers and hearth-system-part) with a Store copy of the helper."""

    def setUp(self):
        need_image()
        old_umask = os.umask(0o022)     # the parts folder is never group-writable (hearth-system-part's check)
        self.addCleanup(os.umask, old_umask)
        self.t = pathlib.Path(tempfile.mkdtemp(prefix="pass-on-"))
        self.addCleanup(shutil.rmtree, self.t, True)
        t = self.t
        os.chmod(t, 0o755)
        for d in ("image", "libexec", "home", "run", "sys/parts/hearth-home-server-helper/1.18.4"):
            (t / d).mkdir(parents=True)
        tar = git("archive", IMAGE_118, "hosts/linux/desktop/shell").stdout
        subprocess.run(["tar", "-x", "-C", str(t / "image")], input=tar, check=True)
        self.shell = t / "image/hosts/linux/desktop/shell"
        (t / "hearth-system-part").write_bytes(show(IMAGE_118, "os/system_files/usr/libexec/hearth/hearth-system-part"))
        (t / "libexec/hearth-storage-helper").write_bytes(show(IMAGE_118, "os/system_files/usr/libexec/nimbus/hearth-storage-helper"))
        old = show(IMAGE_118, "os/system_files/usr/libexec/nimbus/hearth-home-server-helper").decode()
        self.assertIn('"/var/lib/hearth/system-parts/hearth-home-server-helper/part.json"', old)
        self.assertNotIn('if __name__ == "__main__" and _hsp_os.environ', old, "the 1.18.0 helper hands over when loaded")
        old = old.replace('"/var/lib/hearth/system-parts/', '"%s/sys/parts/' % t)
        old = old.replace('"/usr/libexec/hearth/hearth-system-part"', '"%s"' % (t / "hearth-system-part"))
        (t / "libexec/hearth-home-server-helper").write_text(old)
        for f in ("hearth-system-part", "libexec/hearth-storage-helper", "libexec/hearth-home-server-helper"):
            os.chmod(t / f, 0o755)
        self.install_store_copy(HELPER.read_bytes())
        (t / "allowed.json").write_text(json.dumps({"parts": {"hearth-home-server-helper": {
            "name": "Home server helper", "builtin": str(t / "libexec/hearth-home-server-helper"), "services": []}}}))
        (t / "version").write_text("1.18.0\n")

    def install_store_copy(self, data):
        d = self.t / "sys/parts/hearth-home-server-helper"
        p = d / "1.18.4/hearth-home-server-helper"
        p.write_bytes(data)
        os.chmod(p, 0o755)
        for x in (self.t / "sys", self.t / "sys/parts", d, d / "1.18.4"):
            os.chmod(x, 0o755)
        (d / "part.json").write_text(json.dumps({"id": "hearth-home-server-helper", "version": "1.18.4", "os": "1.18",
                                                 "path": "hearth-home-server-helper"}))

    def env(self, **kw):
        t = self.t
        e = {k: v for k, v in os.environ.items() if k not in ("HEARTH_SYSTEM_PART", "HEARTH_HELPER_PASSED_ON")}
        e.update(HOME=str(t / "home"), XDG_RUNTIME_DIR=str(t / "run"), HEARTH_SYSTEM_PARTS=str(t / "sys/parts"),
                 HEARTH_SYSTEM_PARTS_ALLOWED=str(t / "allowed.json"), HEARTH_VERSION_FILE=str(t / "version"),
                 HEARTH_SYSTEM_PARTS_OWNER=str(os.geteuid()), HEARTH_HOME_SERVER_ROOT=str(t / "libexec/hearth-home-server-helper"),
                 HEARTH_IMAGE_SHELL_DIR=str(self.shell), HEARTH_PART_TOOL=str(t / "no-hearth-part"), HEARTH_SERVER_MODE="1")
        e.update(kw)
        return e

    def run_image(self, program, *args, **env):
        """The 1.18.0 image's program, as its own dashboard / Settings start it (python3 PATH ARGS)."""
        return subprocess.run([sys.executable, str(self.shell / program)] + list(args), capture_output=True, text=True,
                              env=self.env(**env), timeout=180, stdin=subprocess.DEVNULL)

    def store_mantel(self, dash_body=None):
        """A Store Mantel copy (its shell folder) and a hearth-part that picks it, as on the owner's PC (1.18.33)."""
        store = self.t / "home/.local/share/hearth/parts/mantel/1.18.33/shell"
        shutil.copytree(self.shell, store)
        if dash_body is not None:
            (store / "hearth-server-mode").write_text(dash_body)
        part = self.t / "hearth-part"
        part.write_text('#!/bin/sh\n[ "$1" = path ] && [ "$2" = mantel ] && { echo "%s"; exit 0; }\necho "$3"\n' % store)
        part.chmod(0o755)
        return store, str(part)


class PassOn(OldImage):
    def test_the_old_store_copy_was_the_bug(self):
        # Proof the setup is the owner's: the Store copy he had (1.18.3) answers the dashboard with its usage message.
        if git("cat-file", "-e", STORE_1183 + "^{commit}").returncode != 0:
            git("fetch", "-q", "--depth", "1", "origin", STORE_1183, timeout=300)
        if git("cat-file", "-e", STORE_1183 + "^{commit}").returncode != 0:
            if os.environ.get("CI"):
                self.fail("::error title=test_helper_pass_on::commit %s couldn't be fetched" % STORE_1183)
            self.skipTest("the Store helper 1.18.3's commit isn't in this clone")
        self.install_store_copy(show(STORE_1183, "os/system_files/usr/libexec/nimbus/hearth-home-server-helper"))
        r = self.run_image("hearth-server-mode", "dash")
        v = last_json(r.stdout)
        self.assertFalse(dash_ok(v), r.stdout[:300])
        self.assertIn("usage: hearth-home-server-helper", r.stdout)

    def test_dash_gives_the_old_dashboard_its_status(self):
        r = self.run_image("hearth-server-mode", "dash")
        v = last_json(r.stdout)
        self.assertTrue(dash_ok(v), "::error title=Server mode dash::%s | %s" % (r.stdout[:400], r.stderr[-600:]))
        self.assertNotIn("unavailable", v)
        self.assertNotIn("usage:", r.stdout)
        self.assertIsInstance(v.get("tiles"), list)   # the services the dashboard shows
        # The image's hearth-system-part never counted the Store copy as broken for it.
        st = self.t / "sys/parts/hearth-home-server-helper"
        self.assertFalse(any("bad" in json.loads(p.read_text()) for p in st.glob("*.json") if p.name != "part.json"))

    def test_the_hand_over_really_happened(self):
        # The helper the image loads would otherwise never reach the Store copy: a stand-in copy that leaves a mark and
        # then does what the real one does.
        mark = self.t / "store-copy-ran"
        body = HELPER.read_text().replace("def main(argv):\n", "def main(argv):\n    open(%r, 'a').write(' '.join(argv[1:]) + '\\n')\n" % str(mark), 1)
        self.install_store_copy(body.encode())
        r = self.run_image("hearth-server-mode", "dash")
        self.assertTrue(dash_ok(last_json(r.stdout)), r.stderr[-600:])
        self.assertIn("dash", mark.read_text())

    @unittest.skipIf(os.geteuid() == 0, "as root the Store's Mantel copy is never used (CI runs as a normal user)")
    def test_the_stores_mantel_copy_answers_first(self):
        store, part = self.store_mantel()
        mark = self.t / "store-mantel-ran"
        src = (store / "hearth-server-mode").read_text()
        (store / "hearth-server-mode").write_text(src.replace("\nimport ", "\nopen(%r, 'a').write('x')\nimport " % str(mark), 1))
        r = self.run_image("hearth-server-mode", "dash", HEARTH_PART_TOOL=part)
        self.assertTrue(dash_ok(last_json(r.stdout)), r.stderr[-600:])
        self.assertTrue(mark.exists(), "the Store's Mantel copy of hearth-server-mode wasn't used")

    def test_a_broken_store_mantel_copy_falls_back_to_the_image(self):
        store, part = self.store_mantel('import sys\nprint("{\\"ok\\": false, \\"error\\": \\"broken\\"}")\nsys.exit(1)\n')
        r = self.run_image("hearth-server-mode", "dash", HEARTH_PART_TOOL=part)
        v = last_json(r.stdout)
        self.assertTrue(dash_ok(v), r.stderr[-600:])
        self.assertNotIn("unavailable", v)

    def test_when_nothing_answers_the_dashboard_says_so(self):
        # Red flags 18 and 20: never "Starting…" for ever; the 1.18.0 dashboard shows this status and alert.
        store, part = self.store_mantel('print("not json")\n')
        os.rename(self.shell / "hearth-server-mode", self.shell / "hearth-server-mode.real")
        # (the image's own copy is what the dashboard ran; here only its pass-on target is gone)
        r = subprocess.run([sys.executable, str(self.shell / "hearth-server-mode.real"), "dash"], capture_output=True,
                           text=True, env=self.env(HEARTH_PART_TOOL=part), timeout=180, stdin=subprocess.DEVNULL)
        v = last_json(r.stdout)
        self.assertTrue(dash_ok(v), r.stdout[:300])
        self.assertTrue(v.get("unavailable"))
        self.assertEqual(v["status"]["title"], "Status unavailable")
        self.assertIn("couldn't read the server's status", v["alerts"][0]["text"])
        self.assertIn("hearth-server-mode", v["why"])
        # Shaped for the 1.18.0 dashboard: everything it reads without a guard is there.
        for k in ("devices", "uptime", "sinceText", "tiles", "pills", "cores", "web", "idle", "vramTotal", "vramUsed"):
            self.assertIn(k, v)

    def test_settings_home_server_status_is_its_own(self):
        # The image's hearth-home-server (Settings › Home server, outside Server mode) gets its own status back.
        r = self.run_image("hearth-home-server", "status", HEARTH_SERVER_MODE="")
        v = last_json(r.stdout)
        self.assertIsInstance(v, dict, r.stderr[-600:])
        self.assertNotIn("usage: hearth-home-server-helper", r.stdout)
        self.assertNotIn("host", v if "facts" in v else {})

    def test_the_server_mode_commands_go_to_hearth_server_mode(self):
        src = (self.shell / "hearth-server-mode").read_text()
        import re
        main = src[src.index("\ndef main"):]
        cmds = set(re.findall(r"a(?:\[0\])? == \[?'([a-z0-9-]+)'", main))
        home = (self.shell / "hearth-home-server").read_text()
        home_main = home[home.index("\ndef main"):]
        home_cmds = set(re.findall(r"a(?:\[0\])? == \[?'([a-z0-9-]+)'", home_main))
        helper = HELPER.read_text()
        start = helper.index("SERVER_MODE_COMMANDS = frozenset((")
        listed = set(re.findall(r"'([a-z0-9-]+)'", helper[start:helper.index("))", start)]))
        self.assertEqual(cmds - home_cmds - listed, set(), "a 1.18.0 hearth-server-mode command the Store copy wouldn't pass on to it")


class PassOnRules(unittest.TestCase):
    """The pass-on itself, without the image: when it happens and where it goes."""

    def load(self):
        import importlib.machinery
        import importlib.util
        env = {k: os.environ.pop(k) for k in ("HEARTH_SYSTEM_PART", "HEARTH_HELPER_PASSED_ON") if k in os.environ}
        self.addCleanup(os.environ.update, env)
        loader = importlib.machinery.SourceFileLoader("hhsh_pass_on", str(HELPER))
        spec = importlib.util.spec_from_loader("hhsh_pass_on", loader)
        m = importlib.util.module_from_spec(spec)
        loader.exec_module(m)
        return m

    def test_only_hearth_system_parts_runs_and_only_once(self):
        m = self.load()
        self.assertFalse(m.handed_over())
        os.environ["HEARTH_SYSTEM_PART"] = "1"
        self.addCleanup(os.environ.pop, "HEARTH_SYSTEM_PART", None)
        self.assertTrue(m.handed_over())
        os.environ["HEARTH_HELPER_PASSED_ON"] = "1"
        self.addCleanup(os.environ.pop, "HEARTH_HELPER_PASSED_ON", None)
        self.assertFalse(m.handed_over())

    def test_which_program(self):
        m = self.load()
        self.assertEqual(m.pass_on_program(["dash"]), "hearth-server-mode")
        self.assertEqual(m.pass_on_program(["ithil-brain", "24"]), "hearth-server-mode")
        self.assertEqual(m.pass_on_program(["drives"]), "hearth-home-server")
        os.environ.pop("HEARTH_SERVER_MODE", None)
        self.assertEqual(m.pass_on_program(["status"]), "hearth-home-server")
        os.environ["HEARTH_SERVER_MODE"] = "1"
        self.addCleanup(os.environ.pop, "HEARTH_SERVER_MODE", None)
        self.assertEqual(m.pass_on_program(["status"]), "hearth-server-mode")

    def test_never_a_home_folder_copy_as_root(self):
        src = HELPER.read_text()
        body = src[src.index("def store_shell"):src.index("def pass_on_targets")]
        self.assertIn("os.geteuid() == 0", body)
        # The root case is reached only for a call that isn't the helper's own (the usage branch).
        main = src[src.index("\ndef main(argv):"):]
        self.assertIn("if handed_over() and os.geteuid() != 0:\n        return pass_on(a)", main)
        self.assertLess(main.index("elif handed_over():"), main.index("raise Fail('usage: hearth-home-server-helper"))

    def test_the_passed_on_programs_error_lines_never_look_broken(self):
        m = self.load()
        for line in ("Traceback (most recent call last):", "ImportError: x"):
            self.assertFalse(m._labelled("hearth-server-mode", line).lstrip().startswith(m._BROKEN_LINES))


if __name__ == "__main__":
    unittest.main()

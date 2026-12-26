"""Settings › Wi-Fi: the network you're on is found even on a mesh, and backed by NetworkManager's active link."""
import json, os, pathlib, re, shutil, subprocess, tempfile, time, unittest

QML = pathlib.Path(__file__).resolve().parents[1] / "desktop/shell/SetWifi.qml"


class WifiStatus(unittest.TestCase):
    def setUp(self):
        self.s = QML.read_text()

    def test_mesh_rows_keep_the_one_in_use(self):
        self.assertIn("else if (n.inUse && !out[seen[n.ssid]].inUse) out[seen[n.ssid]] = n;", self.s)
        self.assertNotIn("seen[f[1]] = true", self.s)

    def test_active_connection_backs_up_the_scan(self):
        self.assertIn("property string activeSsid", self.s)
        self.assertIn("GENERAL.CONNECTION", self.s)
        self.assertIn("page.activeSsid = l[2]", self.s)
        self.assertIn("nets.find(n => n.inUse) || (activeSsid", self.s)

    def test_every_saved_network_can_be_forgotten(self):
        """Forget was only there for the network you're on: one saved with a wrong password stayed for good (Dec 26, 2026)."""
        self.assertIn("readonly property var away: saved.filter(", self.s)
        self.assertIn("model: page.on ? page.away : []", self.s)
        self.assertEqual(self.s.count('icon: "trash"; text: "Forget"'), 3)      # the one you're on, the ones nearby, the others
        rust = (QML.parents[3] / "hearth-ui/apps/settings/src/cats/net.rs").read_text()
        self.assertIn("for s in away {", rust)
        self.assertIn("if saved && !n.in_use && st.busy != n.ssid {", rust)

    @unittest.skipUnless(shutil.which("node"), "no node")
    def test_why_joining_failed_is_said_in_plain_words(self):
        fn = re.search(r"    function joinFailed\(said, typed\) \{.*?\n    \}\n", self.s, re.S).group(0)
        cases = [["\x1b[32m|\r\x1b[K", True], ["Error: Connection activation failed: Secrets were required, but not provided.", True],
                 ["Error: No network with SSID 'x' found.", True], ["asking\nError: It was busy.", False], ["", False]]
        out = json.loads(subprocess.run(["node", "-e", fn + "console.log(JSON.stringify(%s.map(c => joinFailed(c[0], c[1]))))" % json.dumps(cases)],
                                        capture_output=True, text=True, check=True).stdout)
        self.assertEqual([o["again"] for o in out], [True, True, False, False, False])
        self.assertIn("password didn't work", out[1]["why"])
        self.assertEqual(out[3]["why"], "It was busy.")
        self.assertTrue(all(o["why"].isprintable() and o["why"] for o in out))

    def test_a_wrong_password_is_noticed_in_seconds(self):
        with tempfile.TemporaryDirectory() as d:
            p = pathlib.Path(d, "nmcli")
            p.write_text("""#!/bin/sh
if [ "$2" = edit ]; then cat > %(d)s/edit; exit; fi
if [ "$2" = up ]; then echo "up $4"; exit; fi
read pw; echo "Password (802-11-wireless-security.psk): *****"
case "$pw" in right) echo "Passwords or encryption keys are required to access"; echo "joined $5 $6" ;; far) echo "Error: No network with SSID 'x' found." >&2; exit 10 ;;
*) for i in 1 2 3 4 5 6 7 8 9; do echo "Passwords or encryption keys are required to access"; echo "Password (802-11-wireless-security.psk): *****"; sleep 3; done ;; esac
""" % {"d": d})
            p.chmod(0o755)
            go = lambda pw: subprocess.run(["sh", str(QML.parent / "hearth-wifi-join"), 'My "net" $x', "hidden", "yes"], input=pw + "\n",
                                           capture_output=True, text=True, env=dict(os.environ, PATH=d + ":" + os.environ["PATH"]))
            r = go("right")
            self.assertEqual((r.returncode, r.stdout), (0, 'joined My "net" $x hidden\n'))
            # one that's saved gets the new password (never on a command line), then it's joined
            r = subprocess.run(["sh", str(QML.parent / "hearth-wifi-join"), "--saved", "11-aa"], input="new %s \\\\ pass\n", capture_output=True, text=True,
                               env=dict(os.environ, PATH=d + ":" + os.environ["PATH"]))
            self.assertEqual((r.returncode, r.stdout), (0, "up 11-aa\n"))
            self.assertEqual(pathlib.Path(d, "edit").read_text(), "set 802-11-wireless-security.psk new %s \\\\ pass\nsave persistent\nquit\n")
            t = time.time()
            r = go("wrong")
            self.assertTrue(r.returncode != 0 and r.stdout == "Error: Secrets were required, but not provided.\n" and time.time() - t < 10, r)
            r = go("far")
            self.assertEqual((r.returncode, r.stdout), (10, "Error: No network with SSID 'x' found.\n"))


if __name__ == "__main__":
    unittest.main()

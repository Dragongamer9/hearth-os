#!/usr/bin/env python3
"""The owner's report of Dec 9, 2026 (chris-hearth, log ZKNU-GB63-JA): Steam Game Mode's gamescope crashed within a
second (code 139) and nothing in Send logs said why, nor which session or desktop the PC was running. The session
keeps gamescope's own messages, says its last words when it ends at once, and Send logs has them and the Store parts."""
import pathlib
import re
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SESSION = (ROOT / 'hosts/linux/session/nimbus-session').read_text()
LOGS = (ROOT / 'hosts/hearth-core/src/logs.rs').read_text()


class GamescopeLog(unittest.TestCase):
    def test_steam_game_modes_gamescope_writes_to_its_log(self):
        line = next(l for l in SESSION.splitlines() if l.strip().startswith('exec gamescope -e -f --xwayland-count 2 $sextra'))
        self.assertTrue(line.rstrip().endswith('2>>"$GS_LOG"'), line)
        self.assertIn('GS_LOG="$(dirname "$LOG")/gamescope.log"', SESSION)

    def test_last_words_are_said_when_it_ends_at_once(self):
        # the session's own lines, run with a gamescope log as the crash left it
        block = SESSION.split('  rc=$?\n  if [ "$rc" -ne 0 ] && [ $(( $(date +%s) - started )) -lt "$STEAM_MODE_MIN_SECS" ]; then\n')[1].split('\n  fi\n')[0]
        with tempfile.TemporaryDirectory() as d:
            p = pathlib.Path(d, 'gamescope.log')
            p.write_text('--- 2026-12-09 18:50:01 Steam Game Mode: gamescope -e -f\n[gamescope] drm: no connectors\nSegmentation fault\n')
            r = subprocess.run(['sh', '-c', 'log() { echo "$*"; }\nGS_LOG=%s\n%s' % (p, block)], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("gamescope's last words: [gamescope] drm: no connectors Segmentation fault", r.stdout)
        self.assertNotIn('--- 2026', r.stdout)

    def test_hearths_own_gamescope_says_its_last_words_too(self):
        # Hearth's gamescope (the cooler in Game Mode) falls back with `continue`: its last words are logged first
        tail = SESSION[SESSION.index("gamescope's last words"):]
        self.assertIn('cooler_gs_failed "$rc" "ended right after starting"; continue', tail)

    def test_send_logs_has_the_messages_and_the_store_parts(self):
        self.assertIn('data.join("gamescope.log")', LOGS)
        self.assertIn('nimbus/gamescope.log', LOGS, "the screen section reads the kept messages too")
        self.assertIn('"Hearth Store parts installed"', LOGS)
        self.assertTrue(re.search(r'\.local/share/hearth/parts', LOGS))


if __name__ == '__main__':
    unittest.main()

"""Settings › Sound › the microphone test says what's wrong in plain words. An HP Chromebook with no sound hardware found
(Dec 24, 2026) showed "wave.Error: fmt chunk and/or data chunk missing"."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

TOOL = Path(__file__).resolve().parents[3] / 'hosts/linux/desktop/shell/hearth-sound'


class MicTest(unittest.TestCase):
    def go(self, sources, record):
        with tempfile.TemporaryDirectory() as d:
            for name, text in (('pactl', "printf '%s'" % sources), ('pw-record', record)):
                p = Path(d, name)
                p.write_text('#!/bin/sh\n%s\n' % text)
                p.chmod(0o755)
            r = subprocess.run(['python3', str(TOOL), 'mic-test', '2'], capture_output=True, text=True,
                               env=dict(os.environ, PATH=d + ':' + os.environ['PATH'], XDG_RUNTIME_DIR=d))
            return r.stdout + r.stderr

    def test_no_microphone_at_all(self):
        out = self.go(r'35\tauto_null.monitor\tPipeWire\n', 'exit 0')
        self.assertIn("can't find a microphone", out)

    def test_a_recording_with_nothing_in_it(self):
        out = self.go(r'35\talsa_input.usb\tPipeWire\n', 'for f; do :; done; { printf "RIFF\\310\\000\\000\\000WAVE"; head -c 200 /dev/zero; } > "$f"')
        self.assertIn('nothing came from the microphone', out)
        self.assertNotIn('chunk', out)
        self.assertNotIn('Traceback', out)


if __name__ == '__main__':
    unittest.main()

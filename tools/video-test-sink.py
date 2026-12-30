#!/usr/bin/env python3
"""Private regression replacement for pw-cat; consumes PCM without audio output."""
import os
from pathlib import Path
import sys
import time

root = Path(os.environ.get("XDG_STATE_HOME", ""))
if not str(root).startswith("/tmp/lumen-test-"):
    raise SystemExit("Use tools/test-nested.py")
total = 0
start = time.monotonic()
while True:
    data = sys.stdin.buffer.read(7680)  # 40 ms of stereo s16 at 48 kHz
    if not data:
        break
    if total == 0:
        with (root / "audio-sink.log").open("a") as log:
            log.write(f"first PCM pid={os.getpid()} bytes={len(data)}\n")
    total += len(data)
    time.sleep(max(0, start + total / 192000 - time.monotonic()))

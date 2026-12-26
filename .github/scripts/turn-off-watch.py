#!/usr/bin/env python3
"""How long a virtual PC takes to turn off, and what it was waiting for (debian-turn-off-vm.sh).
  turn-off-watch.py LOG LIMIT QEMU...   starts QEMU with its serial line on standard output, keeps each line in LOG with its time, and
                                        prints one JSON line: {"took", "gap", "before", "after", "slow"}
took: seconds from the job's "TURN-OFF" to the PC being off (or restarting: QEMU's -no-reboot ends it there); None when it never got
there. gap: the longest quiet in between, with the lines on both sides of it. slow: what systemd itself says didn't stop in time."""
import json
import os
import re
import subprocess
import sys
import threading
import time

MARK = 'HCI| TURN-OFF'
SLOW = re.compile(r'timed out|A stop job is running|with signal SIGKILL|Killing process')


def read(lines, end):
    """lines: [(seconds, text)], end: when the PC was off."""
    at = next((i for i, l in enumerate(lines) if MARK in l[1]), None)
    if at is None or end is None:
        return {'took': None, 'last': [t for _, t in lines[-6:]]}
    after = lines[at:] + [(end, '(off)')]
    k = max(range(1, len(after)), key=lambda i: after[i][0] - after[i - 1][0])
    return {'took': round(end - after[0][0], 1), 'gap': round(after[k][0] - after[k - 1][0], 1), 'before': [t for _, t in after[max(0, k - 3):k]],
            'after': [t for _, t in after[k:k + 3]], 'slow': [t for _, t in after if SLOW.search(t)][:8]}


def main():
    log, limit, cmd = sys.argv[1], float(sys.argv[2]), sys.argv[3:]
    p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stdin=subprocess.DEVNULL)
    t0, lines, killed = time.time(), [], []

    def stop():
        killed.append(1)
        p.kill()
    w = threading.Timer(limit, stop)
    w.start()
    with open(log, 'w') as f:
        for raw in p.stdout:
            t = re.sub(r'\x1b\[[0-9;?=]*[A-Za-z]|\r', '', raw.decode(errors='replace')).rstrip()
            if t:
                lines.append((time.time() - t0, t[:300]))
                f.write('%8.2f %s\n' % lines[-1])
                f.flush()
    p.wait()
    end = time.time() - t0
    w.cancel()
    print(json.dumps(read(lines, None if killed else end)))


if __name__ == '__main__':
    main()

#!/usr/bin/env python3
"""Measure release Files launch to first-buffer mapping in nested Lumen.

Run on an existing Wayland display (or a private virtual compositor). This
does not clear filesystem caches or measure final physical scanout latency.
"""
import os
from pathlib import Path
import queue
import re
import statistics
import subprocess
import threading
import time


def main():
    repo = Path(__file__).resolve().parents[1]
    binary = repo / "target/release"
    events = queue.Queue()
    env = dict(os.environ, LUMEN_DEV_SPAWN="", LUMEN_LOG="info,smithay=warn")
    for key in ("LUMEN_TEST_RESIZE", "LUMEN_TEST_CAPTURE_DIR", "LUMEN_TEST_EXIT"):
        env.pop(key, None)
    compositor = subprocess.Popen([str(binary / "lumen"), "--nested"], cwd=repo,
                                  env=env, stdout=subprocess.PIPE,
                                  stderr=subprocess.STDOUT, text=True)

    def collect():
        for line in compositor.stdout:
            events.put((time.perf_counter_ns(), line))

    threading.Thread(target=collect, daemon=True).start()

    def await_line(predicate, timeout=10):
        deadline = time.monotonic() + timeout
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise TimeoutError("Expected compositor event did not arrive")
            stamp, line = events.get(timeout=remaining)
            if predicate(line):
                return stamp, line

    app = None
    try:
        _, line = await_line(lambda line: "listening on wayland socket" in line)
        socket = re.search(r'socket="([^"]+)"', line).group(1)
        app_env = dict(env, WAYLAND_DISPLAY=socket)
        time.sleep(1)
        timings = []
        for run in range(10):
            while not events.empty():
                events.get_nowait()
            start = time.perf_counter_ns()
            app = subprocess.Popen([str(binary / "lumen-files")], cwd=repo,
                                   env=app_env, stdout=subprocess.DEVNULL,
                                   stderr=subprocess.DEVNULL)
            mapped, _ = await_line(lambda line: "window mapped" in line and "Files" in line)
            elapsed = (mapped - start) / 1_000_000
            timings.append(elapsed)
            print(f"run {run + 1:02}: {elapsed:.2f} ms", flush=True)
            app.terminate()
            app.wait(timeout=3)
            app = None
            time.sleep(0.2)
        warm = timings[1:]
        print(f"first observed: {timings[0]:.2f} ms (caches not cleared)")
        print(f"repeat median: {statistics.median(warm):.2f} ms; "
              f"range: {min(warm):.2f}–{max(warm):.2f} ms")
        print("Metric: process launch → first buffer mapped; not physical scanout.")
    finally:
        for process in (app, compositor):
            if process is not None and process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()


if __name__ == "__main__":
    main()

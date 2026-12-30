#!/usr/bin/env python3
"""Live Flatpak routing/cancellation smoke; no input injection or user profile.

Shows a disposable browser and native picker briefly. Does not select a file.
For file-read/document-export assertions use integration.py with LUMEN_TEST_FLATPAK=1.
"""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
import urllib.request

from browser import CDP


def main():
    name = "org.freedesktop.impl.portal.desktop.lumen"
    owner = subprocess.check_output([
        "busctl", "--user", "call", "org.freedesktop.DBus", "/org/freedesktop/DBus",
        "org.freedesktop.DBus", "GetConnectionUnixProcessID", "s", name], text=True)
    backend = int(owner.split()[1])
    def children():
        result = subprocess.run(["pgrep", "-P", str(backend), "-x", "lumen-picker"], capture_output=True, text=True)
        return set(result.stdout.split())
    before = children()
    with tempfile.TemporaryDirectory(prefix="lumen-live-flatpak-") as temp:
        root = Path(temp)
        profile = root / "profile"
        profile.mkdir()
        client = None
        with (root / "browser.log").open("w") as log:
            child = subprocess.Popen([
                "flatpak", "run", "--system", "--filesystem=" + temp,
                "--command=/app/chromium/chrome", "org.chromium.Chromium",
                "--no-first-run", "--no-default-browser-check", "--ozone-platform=wayland",
                "--remote-debugging-port=0", "--user-data-dir=" + str(profile),
                'data:text/html,<input id="upload" type="file">'], stdout=log, stderr=log)
            try:
                end = time.monotonic() + 15
                while not (profile / "DevToolsActivePort").exists() and time.monotonic() < end:
                    assert child.poll() is None, (root / "browser.log").read_text()
                    time.sleep(.1)
                port = (profile / "DevToolsActivePort").read_text().splitlines()[0]
                targets = json.load(urllib.request.urlopen("http://127.0.0.1:" + port + "/json"))
                client = CDP(next(t["webSocketDebuggerUrl"] for t in targets if t["type"] == "page"))
                time.sleep(1)
                result = client.call("Runtime.evaluate", {
                    "expression": 'document.getElementById("upload").click()', "userGesture": True})
                assert "exceptionDetails" not in result, result
                end = time.monotonic() + 8
                while not children() - before and time.monotonic() < end:
                    time.sleep(.1)
                assert children() - before, (root / "browser.log").read_text()
                print("PASS live Flatpak Chromium -> backend", backend, "-> native picker", children() - before)
            finally:
                if client:
                    try:
                        client.call("Browser.close")
                    except (OSError, AssertionError):
                        pass
                else:
                    child.terminate()
                child.wait(timeout=15)
        end = time.monotonic() + 5
        while children() - before and time.monotonic() < end:
            time.sleep(.1)
        assert not children() - before, "Disposable browser left its picker running"
        print("PASS closing disposable browser cancels its native picker")


if __name__ == "__main__":
    main()

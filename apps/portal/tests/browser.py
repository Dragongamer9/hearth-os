"""Optional real Chromium upload smoke test; standard library CDP client."""
import base64
import json
import os
from pathlib import Path
import socket
import struct
import subprocess
import time
import urllib.request


class CDP:
    def __init__(self, url):
        from urllib.parse import urlparse
        address = urlparse(url)
        self.socket = socket.create_connection((address.hostname, address.port))
        self.socket.settimeout(10)
        key = base64.b64encode(os.urandom(16)).decode()
        self.socket.sendall((f"GET {address.path} HTTP/1.1\r\nHost: {address.netloc}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n").encode())
        header = b""
        while not header.endswith(b"\r\n\r\n"):
            header += self.socket.recv(1)
        assert b" 101 " in header, header
        self.sequence = 0

    def read(self, length):
        data = b""
        while len(data) < length:
            part = self.socket.recv(length - len(data))
            assert part, "CDP disconnected"
            data += part
        return data

    def call(self, method, params=None):
        self.sequence += 1
        data = json.dumps(dict(id=self.sequence, method=method, params=params or {})).encode()
        mask = os.urandom(4)
        header = bytes([0x81, 0x80 | len(data)]) if len(data) < 126 else bytes([0x81, 0xFE]) + struct.pack(">H", len(data))
        self.socket.sendall(header + mask + bytes(c ^ mask[i % 4] for i, c in enumerate(data)))
        while True:
            opcode, length = self.read(2)
            length &= 127
            if length == 126:
                length = struct.unpack(">H", self.read(2))[0]
            elif length == 127:
                length = struct.unpack(">Q", self.read(8))[0]
            response = json.loads(self.read(length))
            if response.get("id") == self.sequence:
                assert "error" not in response, response
                return response["result"]


def smoke(root, driver, pump):
    chrome = os.environ.get("LUMEN_TEST_CHROMIUM", "/var/lib/flatpak/app/org.chromium.Chromium/current/active/files/chromium/chrome")
    profile = root / "browser-profile"
    page_dir = root / "browser-page"
    page_dir.mkdir()
    page = page_dir / "upload.html"
    page.write_text('<input id="upload" type="file"><p id="result"></p><script>upload.onchange=async()=>result.textContent=upload.files[0].name+":"+await upload.files[0].text();</script>')
    (Path(os.environ["HOME"]) / "upload.txt").write_text("Chromium upload through Lumen portal")
    log = open(root / "chromium.log", "w")
    flatpak = bool(os.environ.get("LUMEN_TEST_FLATPAK"))
    profile.mkdir()
    command = [chrome, "--no-sandbox"]
    if flatpak:
        # Only expose the disposable profile and HTML page. The selected file
        # in the host test HOME must be exported through the document portal.
        command = ["flatpak", "run", "--system", "--nofilesystem=host:reset",
                   "--filesystem=" + str(profile), "--filesystem=" + str(page_dir) + ":ro",
                   "--command=/app/chromium/chrome", "org.chromium.Chromium"]
    child = subprocess.Popen(command + ["--disable-gpu", "--disable-dev-shm-usage", "--no-first-run", "--no-default-browser-check",
                              "--ozone-platform=wayland", "--remote-debugging-port=0", "--user-data-dir=" + str(profile), page.as_uri()], stdout=log, stderr=log)
    try:
        end = time.monotonic() + 15
        while not (profile / "DevToolsActivePort").exists() and time.monotonic() < end:
            pump(0.1)
        assert child.poll() is None, (root / "chromium.log").read_text()
        port = (profile / "DevToolsActivePort").read_text().splitlines()[0]
        targets = json.load(urllib.request.urlopen("http://127.0.0.1:" + port + "/json"))
        client = CDP(next(t["webSocketDebuggerUrl"] for t in targets if t["type"] == "page"))
        pump(1)
        client.call("Runtime.evaluate", {"expression": "document.getElementById('upload').click()", "userGesture": True})
        pump(1)
        pickers = subprocess.run(["pgrep", "-x", "lumen-picker"], capture_output=True, text=True)
        assert pickers.returncode == 0, "Chromium did not launch the native Lumen picker"
        if flatpak:
            # Flatpak supplies its own HOME/current_folder. Navigate the native
            # host picker to the isolated fixture, outside the browser's grants.
            driver.ctrl(38)
            driver.text(os.environ["HOME"])
            driver.tap(28)
            pump(.3)
        driver.tap(106)
        driver.tap(28)
        end = time.monotonic() + 8
        name = None
        while time.monotonic() < end:
            pump(0.1)
            name = client.call("Runtime.evaluate", {"expression": "document.getElementById('result').textContent", "returnByValue": True})["result"].get("value")
            if name == "upload.txt:Chromium upload through Lumen portal":
                break
        assert name == "upload.txt:Chromium upload through Lumen portal", name
        print("PASS real Chromium" + (" Flatpak sandbox" if flatpak else " native") + " file input -> native Lumen picker -> read upload.txt contents", flush=True)
    finally:
        # Browser.close reaches the disposable instance even when flatpak's
        # process is a sandbox wrapper; never target the user's browser by name.
        if 'client' in locals():
            try:
                client.call("Browser.close")
            except (OSError, AssertionError):
                pass
        else:
            child.terminate()
        child.wait(timeout=10)
        log.close()

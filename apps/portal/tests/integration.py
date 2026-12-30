#!/usr/bin/env python3
"""Real portal + native picker test, isolated from the host bus/display.

Requires KWin with --virtual, libei, Python GI (Gio), and built debug binaries.
Run: python3 apps/portal/tests/integration.py
Uses tools/install.sh --portal-only --no-build in a disposable XDG user tree.
"""
import ctypes as C
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import struct
import urllib.parse
import zlib

from gi.repository import Gio, GLib


def pump(seconds=0.1):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        while GLib.MainContext.default().iteration(False):
            pass
        time.sleep(0.01)


class Input:
    """Send actual keyboard events through the private compositor's EIS."""
    def __init__(self, bus):
        self.ei = C.CDLL("libei.so.1")
        for name, result, args in [
            ("ei_new_sender", C.c_void_p, [C.c_void_p]),
            ("ei_setup_backend_fd", C.c_int, [C.c_void_p, C.c_int]),
            ("ei_dispatch", None, [C.c_void_p]),
            ("ei_get_event", C.c_void_p, [C.c_void_p]),
            ("ei_event_get_type", C.c_int, [C.c_void_p]),
            ("ei_event_get_seat", C.c_void_p, [C.c_void_p]),
            ("ei_event_get_device", C.c_void_p, [C.c_void_p]),
            ("ei_device_ref", C.c_void_p, [C.c_void_p]),
            ("ei_device_has_capability", C.c_bool, [C.c_void_p, C.c_int]),
            ("ei_event_unref", C.c_void_p, [C.c_void_p]),
            ("ei_device_start_emulating", None, [C.c_void_p, C.c_uint]),
            ("ei_device_keyboard_key", None, [C.c_void_p, C.c_uint, C.c_bool]),
            ("ei_device_frame", None, [C.c_void_p, C.c_uint64]),
        ]:
            function = getattr(self.ei, name)
            function.restype, function.argtypes = result, args
        self.ei.ei_seat_bind_capabilities.argtypes = [C.c_void_p]
        reply, fds = bus.call_with_unix_fd_list_sync(
            "org.kde.KWin", "/org/kde/KWin/EIS/RemoteDesktop",
            "org.kde.KWin.EIS.RemoteDesktop", "connectToEIS", GLib.Variant("(i)", (1,)),
            None, Gio.DBusCallFlags.NONE, 5000, None, None)
        self.context = self.ei.ei_new_sender(None)
        assert self.ei.ei_setup_backend_fd(self.context, fds.get(reply.unpack()[0])) == 0
        self.keyboard = None
        end = time.monotonic() + 5
        while not self.keyboard and time.monotonic() < end:
            self.ei.ei_dispatch(self.context)
            while event := self.ei.ei_get_event(self.context):
                kind = self.ei.ei_event_get_type(event)
                if kind == 3:  # EI_EVENT_SEAT_ADDED
                    self.ei.ei_seat_bind_capabilities(self.ei.ei_event_get_seat(event), C.c_int(4), C.c_void_p())
                if kind == 8:  # EI_EVENT_DEVICE_RESUMED
                    device = self.ei.ei_event_get_device(event)
                    if self.ei.ei_device_has_capability(device, 4):
                        self.keyboard = self.ei.ei_device_ref(device)
                        self.ei.ei_device_start_emulating(self.keyboard, 1)
                self.ei.ei_event_unref(event)
            pump(0.02)
        assert self.keyboard, "No EIS keyboard"

    def key(self, code, pressed):
        self.ei.ei_device_keyboard_key(self.keyboard, code, pressed)
        self.ei.ei_device_frame(self.keyboard, time.monotonic_ns() // 1000)
        self.ei.ei_dispatch(self.context)
        pump(0.07)

    def tap(self, code):
        self.key(code, True)
        self.key(code, False)

    def ctrl(self, code):
        self.key(29, True)
        self.tap(code)
        self.key(29, False)

    def text(self, value):
        keys = dict(zip("qwertyuiopasdfghjklzxcvbnm", [16,17,18,19,20,21,22,23,24,25,30,31,32,33,34,35,36,37,38,44,45,46,47,48,49,50]))
        keys.update(dict(zip("1234567890", range(2, 12))))
        keys.update({"/":53, ".":52, "-":12, " ":57})
        for char in value:
            shift = char.isupper() or char == "_"
            if shift:
                self.key(42, True)
            self.tap(keys["-" if char == "_" else char.lower()])
            if shift:
                self.key(42, False)


def inside(root):
    log = open(root / "compositor.log", "w")
    kwin = subprocess.Popen(["kwin_wayland", "--virtual", "--width", "1000", "--height", "800", "--no-lockscreen", "--no-global-shortcuts", "--no-kactivities", "--socket", "portal-test"], stdout=log, stderr=log)
    try:
        end = time.monotonic() + 10
        while not (root / "runtime/portal-test").exists() and time.monotonic() < end:
            pump(0.1)
        assert kwin.poll() is None, (root / "compositor.log").read_text()
        bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
        end = time.monotonic() + 10
        while time.monotonic() < end:
            owned = bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "NameHasOwner",
                                  GLib.Variant("(s)", ("org.kde.KWin",)), None, Gio.DBusCallFlags.NONE, 5000, None).unpack()[0]
            if owned:
                break
            pump(0.1)
        assert owned, "Private KWin did not acquire its bus name"
        driver = Input(bus)
        if os.environ.get("LUMEN_TEST_DIRECT_START"):
            helper = Path(os.environ["XDG_DATA_HOME"]) / "lumen/bin/lumen-portal"
            # Match the session's exact helper invocation. The activation service
            # in this test is /bin/false, emulating failed systemd activation.
            launcher = subprocess.Popen([sys.executable, "-c",
                "import subprocess,sys; child=subprocess.Popen(sys.argv[1:]); sys.stdin.buffer.read();",
                "setpriv", "--pdeathsig", "TERM", str(helper), "--start-frontend"], stdin=subprocess.PIPE)
            pump(1)
        results = {}
        bus.signal_subscribe(None, "org.freedesktop.portal.Request", "Response", None, None, Gio.DBusSignalFlags.NONE,
                             lambda c, s, path, i, n, args: results.__setitem__(path, args.unpack()))
        fixtures = root / "fixtures"
        fixtures.mkdir()
        def chunk(kind, payload):
            return struct.pack(">I", len(payload)) + kind + payload + struct.pack(">I", zlib.crc32(kind + payload))
        png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">2I5B", 40, 160, 8, 6, 0, 0, 0))
        png += chunk(b"IDAT", zlib.compress((b"\0" + bytes([200, 100, 50, 128]) * 40) * 160)) + chunk(b"IEND", b"")
        (fixtures / "a space #.png").write_bytes(png)
        (fixtures / "b.txt").write_text("portal integration fixture")
        (fixtures / "subfolder").mkdir()
        (fixtures / "subfolder/inside.txt").write_text("nested")

        def request(title, options=None, method="OpenFile"):
            opts = {"current_folder": GLib.Variant("ay", os.fsencode(fixtures) + b"\0")}
            opts.update(options or {})
            reply = bus.call_sync("org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", "org.freedesktop.portal.FileChooser", method,
                                  GLib.Variant("(ssa{sv})", ("", title, opts)), None, Gio.DBusCallFlags.NONE, 20000, None)
            pump(0.8)
            return reply.unpack()[0]

        def response(handle, code=0):
            end = time.monotonic() + 8
            while handle not in results and time.monotonic() < end:
                pump(0.1)
            assert handle in results, f"No response for {handle}"
            result = results.pop(handle)
            assert result[0] == code, result
            print("PASS", handle.rsplit("/", 1)[-1], result, flush=True)
            return result[1]

        handle = request("Single file")
        driver.tap(106)  # Right: first item (folder)
        driver.tap(106)  # next item (a space #.png)
        driver.tap(28)   # Return
        assert response(handle)["uris"] == [(fixtures / "a space #.png").as_uri()]

        handle = request("Multiple files", {"multiple": GLib.Variant("b", True)})
        driver.ctrl(30)  # Ctrl+A excludes directories
        driver.ctrl(28)  # Ctrl+Return accepts the selected set
        assert set(response(handle)["uris"]) == {(fixtures / "a space #.png").as_uri(), (fixtures / "b.txt").as_uri()}

        handle = request("Folder", {"directory": GLib.Variant("b", True)})
        driver.ctrl(28)
        assert response(handle)["uris"] == [fixtures.as_uri()]

        handle = request("Navigate into folder")
        driver.tap(106)
        driver.tap(28)
        driver.tap(106)
        driver.tap(28)
        assert response(handle)["uris"] == [(fixtures / "subfolder/inside.txt").as_uri()]

        filters = [("Text", [(0, "*.txt")]), ("PNG", [(0, "*.[pP][nN][gG]")])]
        handle = request("Filtered", {"filters": GLib.Variant("a(sa(us))", filters), "current_filter": GLib.Variant("(sa(us))", filters[1])})
        driver.tap(106)
        driver.tap(106)
        driver.tap(28)
        result = response(handle)
        assert result["uris"] == [(fixtures / "a space #.png").as_uri()]
        assert result["current_filter"] == filters[1]

        handle = request("MIME filtered", {"filters": GLib.Variant("a(sa(us))", [("Images", [(1, "image/*")])])})
        driver.tap(106)
        driver.tap(106)
        driver.tap(28)
        assert response(handle)["uris"] == [(fixtures / "a space #.png").as_uri()]

        handle = request("Location navigation")
        driver.ctrl(38)  # Ctrl+L, then type relative directory name
        for key in [31, 22, 48, 33, 24, 38, 32, 18, 19]:  # subfolder
            driver.tap(key)
        driver.tap(28)
        driver.tap(106)
        driver.tap(28)
        assert response(handle)["uris"] == [(fixtures / "subfolder/inside.txt").as_uri()]

        (fixtures / "other-folder").mkdir()
        handle = request("Multiple directories", {"multiple": GLib.Variant("b", True), "directory": GLib.Variant("b", True)})
        driver.ctrl(30)
        driver.ctrl(28)
        assert set(response(handle)["uris"]) == {(fixtures / "subfolder").as_uri(), (fixtures / "other-folder").as_uri()}

        for i in range(30):
            (fixtures / f"scroll-{i:02}.txt").write_text("scroll fixture")
        raw_path = os.fsencode(fixtures) + b"/z raw #\n\xff.txt"
        with open(raw_path, "wb") as stream:
            stream.write(b"raw filename fixture")
        handle = request("Scroll and byte-safe filename")
        driver.tap(107)  # End brings final item into view
        driver.tap(28)
        assert response(handle)["uris"] == ["file://" + urllib.parse.quote_from_bytes(raw_path)]

        handle = request("Cancel")
        driver.tap(1)
        response(handle, 1)

        # Two outstanding requests must not share output or block Close.
        first = request("Concurrent first")
        second = request("Concurrent second", {"directory": GLib.Variant("b", True)})
        driver.ctrl(28)
        assert response(second)["uris"] == [fixtures.as_uri()]
        assert first not in results
        bus.call_sync("org.freedesktop.portal.Desktop", first, "org.freedesktop.portal.Request", "Close", None, None, Gio.DBusCallFlags.NONE, 5000, None)
        pump(0.5)
        # A frontend Close deliberately suppresses Response; backend request must disappear.
        try:
            bus.call_sync("org.freedesktop.impl.portal.desktop.lumen", first, "org.freedesktop.impl.portal.Request", "Close", None, None, Gio.DBusCallFlags.NONE, 5000, None)
            raise AssertionError("Backend request remained after Close")
        except GLib.Error as error:
            assert "UnknownObject" in str(error), error
        print("PASS concurrent isolation and frontend Request.Close", flush=True)

        handle = request("GTK save fallback", {"current_name": GLib.Variant("s", "new-output.txt")}, method="SaveFile")
        driver.tap(28)
        assert response(handle)["uris"] == [(fixtures / "new-output.txt").as_uri()]
        assert not (fixtures / "new-output.txt").exists(), "Chooser must not write the file"

        handle = request("GTK custom choices", {"choices": GLib.Variant("a(ssa(ss)s)", [("readonly", "Read only", [], "true")])})
        driver.ctrl(38)
        driver.ctrl(30)
        driver.text(str(fixtures / "b.txt"))
        driver.tap(28)
        pump(0.2)
        if handle not in results:
            driver.tap(28)
        result = response(handle)
        assert result["uris"] == [(fixtures / "b.txt").as_uri()]
        assert result["choices"] == [("readonly", "true")]

        for method, opts in [("SaveFile", {"current_name": GLib.Variant("s", "b.txt")}),
                             ("SaveFiles", {"files": GLib.Variant("aay", [b"new.txt\0"])})]:
            handle = request("Cancel GTK " + method, opts, method=method)
            # Confirm GTK owns the delegated request, then close via the frontend.
            bus.call_sync("org.freedesktop.impl.portal.desktop.gtk", handle, "org.freedesktop.DBus.Introspectable", "Introspect", None, None, Gio.DBusCallFlags.NONE, 5000, None)
            bus.call_sync("org.freedesktop.portal.Desktop", handle, "org.freedesktop.portal.Request", "Close", None, None, Gio.DBusCallFlags.NONE, 5000, None)
            pump(0.3)
            for backend in ["lumen", "gtk"]:
                try:
                    bus.call_sync("org.freedesktop.impl.portal.desktop." + backend, handle, "org.freedesktop.impl.portal.Request", "Close", None, None, Gio.DBusCallFlags.NONE, 5000, None)
                    raise AssertionError("Delegated request remained after Close: " + backend)
                except GLib.Error as error:
                    assert "Unknown" in str(error), error
            print("PASS GTK", method, "Request.Close lifecycle", flush=True)
        assert (fixtures / "b.txt").read_text() == "portal integration fixture"
        print("PASS installed user discovery, frontend activation, native picker interaction", flush=True)
        if os.environ.get("LUMEN_TEST_BROWSER") or os.environ.get("LUMEN_TEST_FLATPAK"):
            import browser
            browser.smoke(root, driver, pump)
            if os.environ.get("LUMEN_TEST_FLATPAK"):
                exported = [uri for code, result in results.values() if code == 0 for uri in result.get("uris", [])]
                assert any("/doc/" in uri and uri.endswith("/upload.txt") for uri in exported), exported
                print("PASS Flatpak response exports upload.txt through document portal", flush=True)
        if os.environ.get("LUMEN_TEST_DIRECT_START"):
            launcher.stdin.close()
            launcher.wait(timeout=5)
            pump(0.5)
            owned = bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "NameHasOwner",
                                  GLib.Variant("(s)", ("org.freedesktop.portal.Desktop",)), None, Gio.DBusCallFlags.NONE, 5000, None).unpack()[0]
            assert not owned, "Direct frontend survived its session parent"
            print("PASS failed activation fallback and session parent-death cleanup", flush=True)
    finally:
        kwin.terminate()
        kwin.wait(timeout=10)
        log.close()
    end = time.monotonic() + 5
    while time.monotonic() < end:
        owned = bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "NameHasOwner",
                              GLib.Variant("(s)", ("org.freedesktop.impl.portal.desktop.lumen",)), None, Gio.DBusCallFlags.NONE, 5000, None).unpack()[0]
        if not owned:
            break
        pump(0.1)
    assert not owned, "Lumen backend survived its display"
    print("PASS D-Bus activated backend releases its name when display exits", flush=True)


def main():
    if len(sys.argv) == 3 and sys.argv[1] == "--inside":
        inside(Path(sys.argv[2]))
        return
    repo = Path(__file__).resolve().parents[3]
    # Flatpak's PKCS#11 helper adds its own suffix to XDG_RUNTIME_DIR; keep
    # AF_UNIX paths below 108 bytes even when the caller has a long TMPDIR.
    with tempfile.TemporaryDirectory(prefix="lumen portal-", dir="/tmp") as temp:
        root = Path(temp)
        for directory in ["home", "data", "config", "runtime"]:
            (root / directory).mkdir(mode=0o700)
        env = dict(os.environ, HOME=str(root / "home"), XDG_DATA_HOME=str(root / "data"), XDG_CONFIG_HOME=str(root / "config"),
                   XDG_RUNTIME_DIR=str(root / "runtime"), XDG_CURRENT_DESKTOP="Lumen", XDG_SESSION_TYPE="wayland", WAYLAND_DISPLAY="portal-test",
                   QT_QPA_PLATFORM="offscreen", LUMEN_BUILD_DIR=os.environ.get("LUMEN_TEST_BUILD_DIR", str(repo / "target/debug")), PATH="/usr/bin:/bin", GIO_USE_VFS="local", GIO_USE_VOLUME_MONITOR="unix")
        for key in ["DISPLAY", "DBUS_SESSION_BUS_ADDRESS", "XDG_DESKTOP_PORTAL_DIR", "WAYLAND_SOCKET"]:
            env.pop(key, None)
        config = root / "config/xdg-desktop-portal"
        config.mkdir()
        sentinel = "[preferred]\ndefault=kde;\n"
        (config / "portals.conf").write_text(sentinel)
        (config / "kde-portals.conf").write_text(sentinel)
        subprocess.run(["sh", str(repo / "tools/install.sh"), "--portal-only", "--no-build"], env=env, check=True)
        assert (config / "portals.conf").read_text() == sentinel
        assert (config / "kde-portals.conf").read_text() == sentinel
        if os.environ.get("LUMEN_TEST_DIRECT_START"):
            (root / "data/dbus-1/services/org.freedesktop.portal.Desktop.service").write_text(
                "[D-BUS Service]\nName=org.freedesktop.portal.Desktop\nExec=/bin/false\n")
        result = subprocess.run(["dbus-run-session", "--", "python3", str(Path(__file__).resolve()), "--inside", str(root)], env=env)
        if result.returncode:
            print((root / "compositor.log").read_text(), file=sys.stderr)
        # The private document portal can leave a disconnected FUSE mount while
        # its bus shuts down. Unmount only this test's unique runtime directory.
        subprocess.run(["fusermount3", "-u", str(root / "runtime/doc")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        assert result.returncode == 0


if __name__ == "__main__":
    main()

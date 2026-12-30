#!/usr/bin/env python3
"""Run nested GPU regressions on a private virtual display, never the host seat.

Example: python3 tools/test-nested.py --scale 2 -- sh tools/test-resize.sh
Requires kwin_wayland, kscreen-doctor and dbus-run-session as test dependencies only.
"""
import argparse
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time


def stop_group(process):
    if process.poll() is None:
        os.killpg(process.pid, signal.SIGTERM)
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, signal.SIGKILL)
            process.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scale", type=float, default=1)
    parser.add_argument("--inside", type=Path, help=argparse.SUPPRESS)
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not command or not 0.5 <= args.scale <= 4:
        parser.error("provide a command after -- and a scale between 0.5 and 4")
    if args.inside is None:
        # Short path also fits AF_UNIX's 108-byte socket path limit.
        root = Path(tempfile.mkdtemp(prefix="lumen-test-", dir="/tmp"))
        env = os.environ.copy()
        for variable, folder in [("XDG_RUNTIME_DIR", "run"), ("XDG_CONFIG_HOME", "config"),
                                 ("XDG_DATA_HOME", "data"), ("XDG_CACHE_HOME", "cache"),
                                 ("XDG_STATE_HOME", "state")]:
            path = root / folder
            path.mkdir(mode=0o700)
            env[variable] = str(path)
        for variable in ["DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET", "SESSION_MANAGER"]:
            env.pop(variable, None)
        print(f"Private nested test directory: {root}", flush=True)
        return subprocess.call(["dbus-run-session", "--", sys.executable, str(Path(__file__).resolve()),
                                "--inside", str(root), "--scale", str(args.scale), "--", *command], env=env)

    root = args.inside
    with (root / "host.log").open("w") as log:
        host = subprocess.Popen(["kwin_wayland", "--virtual", "--width", "1920", "--height", "1080",
                                 "--scale", str(args.scale), "--socket", "lumen-test-host",
                                 "--no-lockscreen", "--no-global-shortcuts", "--no-kactivities"],
                                stdout=log, stderr=log, start_new_session=True)
        child = None
        try:
            deadline = time.monotonic() + 15
            socket = root / "run/lumen-test-host"
            while not socket.exists():
                if host.poll() is not None or time.monotonic() > deadline:
                    raise RuntimeError(f"Virtual test host failed; see {root / 'host.log'}")
                time.sleep(0.05)
            env = os.environ.copy()
            env["WAYLAND_DISPLAY"] = "lumen-test-host"
            # KWin's virtual backend uses --scale to size the framebuffer but
            # initially advertises scale 1. Configure the actual output scale
            # before starting clients; this bus/display is wholly private.
            screen_env = dict(env, QT_QPA_PLATFORM="wayland", QT_QPA_PLATFORMTHEME="generic",
                              QT_NO_XDG_DESKTOP_PORTAL="1")
            subprocess.run(["kscreen-doctor", f"output.Virtual-0.scale.{args.scale}"],
                           env=screen_env, stdout=log, stderr=log, check=True, timeout=15)
            configuration = subprocess.check_output(["kscreen-doctor", "-j"], env=screen_env,
                                                    stderr=log, timeout=15, text=True)
            log.write(configuration)
            log.flush()
            output = next(o for o in json.loads(configuration)["outputs"] if o["name"] == "Virtual-0")
            if abs(output["scale"] - args.scale) > 0.001:
                raise RuntimeError(f"Virtual output scale is {output['scale']}, expected {args.scale}")
            print(f"Verified virtual output scale: {output['scale']}", flush=True)
            child = subprocess.Popen(command, env=env, start_new_session=True)
            return child.wait()
        finally:
            if child is not None:
                stop_group(child)
            stop_group(host)


if __name__ == "__main__":
    sys.exit(main())

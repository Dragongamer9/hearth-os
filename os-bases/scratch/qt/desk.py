#!/usr/bin/env python3
"""Runs a command on a Wayland desktop with nobody at it, for the build machines' checks (checks.d/10-qt.sh).

  desk.py SECONDS COMMAND...

labwc without a screen when it's there; otherwise (until it is) Firehold on the test PC's screen. Prints which one, runs the
command with WAYLAND_DISPLAY set (QT_DESK=Firehold: only on that one), stops everything, and ends with the command's own code (3: no desktop came up, and its log)."""
import os
import shutil
import signal
import subprocess
import sys
import time

MARK = "/tmp/qt-desk"
SAY = "echo $WAYLAND_DISPLAY > %s.new; mv %s.new %s; exec sleep 900" % (MARK, MARK, MARK)


def start(cmd, log, **env):
    return subprocess.Popen(cmd, stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT, env={**os.environ, **env}, start_new_session=True)


def ways():
    if shutil.which("labwc"):
        os.makedirs("/tmp/qt-labwc", exist_ok=True)
        with open("/tmp/qt-labwc/rc.xml", "w") as f:
            f.write("<labwc_config/>\n")
        with open("/tmp/qt-labwc/mark.sh", "w") as f:
            f.write(SAY + "\n")
        yield "labwc", lambda log: [start(["labwc", "-C", "/tmp/qt-labwc", "-s", "sh /tmp/qt-labwc/mark.sh"], log, WLR_BACKENDS="headless", WLR_HEADLESS_OUTPUTS="1", WLR_RENDERER="pixman", WLR_LIBINPUT_NO_DEVICES="1")]
    if shutil.which("firehold-comp"):
        def firehold(log):
            seat = start(["seatd", "-u", "root", "-g", "root"], log)
            time.sleep(1)
            return [start(["firehold-comp", "--tty-udev", "--no-xwayland", "--", "/bin/sh", "-c", SAY], log, LIBSEAT_BACKEND="seatd", MESA_LOADER_DRIVER_OVERRIDE="kms_swrast", RUST_LOG="info", FIREHOLD_LOG="info", NO_COLOR="1"), seat]
        yield "Firehold", firehold


def stop(procs):
    for p in procs:
        for sig in (signal.SIGTERM, signal.SIGKILL):
            try:
                os.killpg(p.pid, sig)
            except OSError:
                break
            try:
                p.wait(5)
                break
            except subprocess.TimeoutExpired:
                pass


def main(argv):
    seconds, cmd = int(argv[1]), argv[2:]
    found = False
    for name, begin in ways():
        if os.environ.get("QT_DESK", name) != name:
            continue
        found = True
        if os.path.exists(MARK):
            os.remove(MARK)
        with open("/tmp/qt-comp.log", "w") as log:
            procs = begin(log)
            try:
                for _ in range(60):
                    if os.path.exists(MARK) or procs[0].poll() is not None:
                        break
                    time.sleep(0.5)
                if not os.path.exists(MARK):
                    print(f"{name} didn't come up (ended with {procs[0].poll()}):")
                    print("".join(open("/tmp/qt-comp.log", errors="replace").readlines()[-10:])[-1800:])
                    continue
                display = open(MARK).read().strip()
                print(f"on {name}, {display}", flush=True)
                try:
                    return subprocess.run(cmd, env={**os.environ, "WAYLAND_DISPLAY": display}, timeout=seconds, stdin=subprocess.DEVNULL).returncode
                except subprocess.TimeoutExpired:
                    print(f"not done after {seconds} seconds")
                    return 124
            finally:
                stop(procs)
    if not found:
        print("neither labwc nor Firehold is in the system")
    return 3


if __name__ == "__main__":
    sys.exit(main(sys.argv))

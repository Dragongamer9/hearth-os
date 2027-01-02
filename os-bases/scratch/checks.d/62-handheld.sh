# Handheld Daemon can run: its parts load and it finds its plugins (the ROG Ally's among them).
[ -x /bin/hhd ] || { echo "not in this system (there's no Python)"; exit 0; }
/bin/python3 - <<'P' || exit 1
import sys
sys.path.insert(0, '/usr/lib/hhd/site')
import hhd, adjustor, evdev, yaml, rich, Xlib, serial, pyroute2, gi, dbus  # noqa: F401, E401
from importlib.metadata import entry_points
names = sorted(e.name for e in entry_points(group='hhd.plugins'))
print('plugins:', ' '.join(names))
sys.exit(0 if any('rog_ally' in n for n in names) else 1)
P
# A pretend ROG Ally's sticks and buttons reach the controller games see.
/bin/python3 -B /usr/share/hearth/checks.d/handheld/test_ally_pad.py || exit 1
# The Legion Go's power modes and limits through Linux's own drivers, on made-up files that answer as the kernel's do.
/bin/python3 -B /usr/share/hearth/checks.d/handheld/test_lenovo_power.py

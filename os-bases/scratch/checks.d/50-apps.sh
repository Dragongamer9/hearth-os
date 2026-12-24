#!/bin/sh
# The apps part (apps/README.md): every program has its libraries, the menu, what opens what, sound and video, Flatpak and
# FUSE. Every app's window, the browser, an AppImage and a Flatpak app: tests.d/50-apps.sh.
c=/usr/share/hearth/checks/apps_check.py
[ -x /usr/bin/python3 ] || { echo "BAD  there is no Python (the qt part): the apps can't be checked"; exit 1; }
exec python3 $c quick

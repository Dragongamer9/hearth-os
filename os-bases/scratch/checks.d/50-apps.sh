#!/bin/sh
# The apps part (apps/README.md): every program has its libraries, the menu, what opens what, sound and video, Flatpak and
# FUSE. With hearth.test.apps=DEVICE (tests.d/50-apps.sh) also every app's window, the browser, an AppImage and a Flatpak app.
c=/usr/share/hearth/checks/apps_check.py
[ -x /usr/bin/python3 ] || { echo "BAD  there is no Python (the qt part): the apps can't be checked"; exit 1; }
python3 $c quick || bad=1
for w in $(cat /proc/cmdline); do case "$w" in hearth.test.apps=*) python3 $c full "${w#hearth.test.apps=}" > /run/apps-full.log 2>&1 || bad=1
  grep -E '^(BAD|all right|[0-9]+ wrong)' /run/apps-full.log; [ -d /run/apps-check ] && cp /run/apps-full.log /run/apps-check/ && sync ;; esac; done
exit ${bad:-0}

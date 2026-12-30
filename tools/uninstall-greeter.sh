#!/bin/sh
# Restores the login manager that was active before install-greeter.sh.
# Works from a text console (Ctrl+Alt+F3) too.
set -e
PREV=$(cat /var/lib/lumen/previous-display-manager 2>/dev/null || true)
UNIT=$(basename "${PREV:-/usr/lib/systemd/system/plasmalogin.service}")
ROOT="systemctl disable greetd.service; systemctl enable --force '$UNIT'"
echo "Restoring $UNIT as the login manager…"
if [ -n "$DISPLAY$WAYLAND_DISPLAY" ] && command -v pkexec >/dev/null 2>&1; then
    pkexec /bin/sh -c "$ROOT"
else
    sudo sh -c "$ROOT"
fi
echo "Done. It takes effect the next time you log out or reboot."
echo "(greetd stays installed; remove it with: rpm-ostree uninstall greetd greetd-selinux)"

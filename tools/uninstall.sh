#!/bin/sh
# Removes Lumen's binaries and login-screen entry. Your config in ~/.config/lumen is kept.
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
for app in lumen-network lumen-bluetooth lumen-monitor lumen-recorder; do
    entry="$DATA_HOME/applications/$app.desktop"
    if grep -qx 'X-Lumen-Managed=true' "$entry" 2>/dev/null; then
        rm -f -- "$entry"
    fi
done
rm -rf "$DATA_HOME/lumen"
# A custom theme may use the same name; remove only our marked export.
if [ ! -L "$DATA_HOME/icons/Lumen" ] &&
   [ "$(cat "$DATA_HOME/icons/Lumen/.lumen-owned-cursor-theme" 2>/dev/null)" = "Lumen cursor theme v1" ]; then
    rm -rf "$DATA_HOME/icons/Lumen"
fi
if [ -f /usr/local/share/wayland-sessions/lumen.desktop ]; then
    pkexec rm -f /usr/local/share/wayland-sessions/lumen.desktop || sudo rm -f /usr/local/share/wayland-sessions/lumen.desktop
fi
echo "Lumen removed."

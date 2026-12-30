#!/bin/sh
# Makes Lumen's login screen the system login manager, via greetd.
# Run as your user from the repository after tools/install.sh:
#     ./tools/install-greeter.sh
# Undo with ./tools/uninstall-greeter.sh (restores the previous login manager).
set -e
cd "$(dirname "$0")/.."
ME=$(id -un)
LUMEN="$HOME/.local/share/lumen/bin/lumen"
[ -x "$LUMEN" ] || { echo "Run tools/install.sh first."; exit 1; }

# greetd is Fedora's own package; layer it live so no reboot is needed.
if ! rpm -q greetd greetd-selinux >/dev/null 2>&1; then
    if command -v rpm-ostree >/dev/null 2>&1; then
        echo "Installing greetd (rpm-ostree, applied live)…"
        rpm-ostree install --idempotent --apply-live --allow-inactive greetd greetd-selinux
    else
        echo "Installing greetd…"
        pkexec dnf install -y greetd greetd-selinux
    fi
fi

ROOT=$(mktemp)
cat > "$ROOT" <<'EOF'
set -e
ME="$1"; LUMEN="$2"
# Remember what we replace, for uninstall-greeter.sh.
mkdir -p /var/lib/lumen
if [ ! -f /var/lib/lumen/previous-display-manager ]; then
    readlink /etc/systemd/system/display-manager.service > /var/lib/lumen/previous-display-manager || true
fi
# The greeter can't read home directories: give it its own copy of Lumen,
# owned by the user so tools/install.sh can keep it up to date.
install -m 755 -o "$ME" "$LUMEN" /usr/local/bin/lumen
restorecon /usr/local/bin/lumen 2>/dev/null || true
# The desktop leaves its theme here for the login screen.
chown "$ME" /var/lib/lumen
chmod 755 /var/lib/lumen
mkdir -p /etc/greetd
[ -f /etc/greetd/config.toml ] && [ ! -f /etc/greetd/config.toml.orig ] && cp /etc/greetd/config.toml /etc/greetd/config.toml.orig
cat > /etc/greetd/config.toml <<CONF
# Lumen's login screen (tools/install-greeter.sh).
[terminal]
vt = 1

[default_session]
command = "/usr/local/bin/lumen --greeter"
user = "greetd"
CONF
# A graphical greeter needs the GPU and input devices.
usermod -aG video,input,render greetd 2>/dev/null || usermod -aG video,input greetd
systemctl disable plasmalogin.service sddm.service gdm.service 2>/dev/null || true
systemctl enable --force greetd.service
EOF
echo "Switching the login screen to Lumen (asks for your password)…"
pkexec /bin/sh "$ROOT" "$ME" "$LUMEN"
rm -f "$ROOT"

# Share the current theme right away.
if [ -f "$HOME/.config/lumen/config.toml" ]; then
    "$LUMEN" --share-theme 2>/dev/null || true
fi

echo
echo "Lumen's login screen is now the default. It appears the next time you log out or reboot."
echo "If it ever fails to appear: press Ctrl+Alt+F3, sign in, and run"
echo "    ~/Documents/lumen/tools/uninstall-greeter.sh"

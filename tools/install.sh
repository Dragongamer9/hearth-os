#!/bin/sh
# Installs Lumen and its apps for the current user and adds a "Lumen" entry to
# the login screen. Run from the repository: ./tools/install.sh
set -e
cd "$(dirname "$0")/.."
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
CONFIG_HOME="${XDG_CONFIG_HOME:-$HOME/.config}"
PREFIX="$DATA_HOME/lumen"
BIN="$PREFIX/bin"
APPS="lumen lumen-terminal lumen-files lumen-calculator lumen-notepad lumen-viewer lumen-videos lumen-archives lumen-screenshot lumen-picker lumen-portal lumen-network lumen-bluetooth lumen-monitor lumen-recorder"
NO_BUILD=false
PORTAL_ONLY=false
for arg in "$@"; do
    case "$arg" in
        --no-build) NO_BUILD=true ;;
        --portal-only) PORTAL_ONLY=true ;;
        *) echo "Usage: $0 [--no-build] [--portal-only]" >&2; exit 2 ;;
    esac
done
if "$PORTAL_ONLY"; then
    APPS="lumen-picker lumen-portal"
    BUILD_ARGS="-p lumen-picker -p lumen-portal"
else
    BUILD_ARGS="--workspace --bins"
fi

if ! "$NO_BUILD"; then
    echo "Building release binaries…"
    if command -v toolbox >/dev/null 2>&1 && ! command -v pkg-config >/dev/null 2>&1; then
        toolbox run -c lumen-dev cargo build --release $BUILD_ARGS
    else
        cargo build --release $BUILD_ARGS
    fi
fi

mkdir -p "$BIN"
for app in $APPS; do
    install -m 755 "${LUMEN_BUILD_DIR:-target/release}/$app" "$BIN/$app.new"
    strip --strip-debug "$BIN/$app.new" 2>/dev/null || true
    mv -f "$BIN/$app.new" "$BIN/$app"
done

# Register Lumen's file chooser as the portal backend used by this session.
PORTAL_DATA="$DATA_HOME/xdg-desktop-portal/portals"
DBUS_DATA="$DATA_HOME/dbus-1/services"
mkdir -p "$PORTAL_DATA" "$DBUS_DATA" "$CONFIG_HOME/xdg-desktop-portal"
cat > "$PORTAL_DATA/lumen.portal" <<PORTAL
[portal]
DBusName=org.freedesktop.impl.portal.desktop.lumen
Interfaces=org.freedesktop.impl.portal.FileChooser;
UseIn=Lumen;
PORTAL
cat > "$CONFIG_HOME/xdg-desktop-portal/lumen-portals.conf" <<PORTALS
[preferred]
default=gtk;
org.freedesktop.impl.portal.FileChooser=lumen;
PORTALS
# Migrate only the exact global override written by the old Lumen installer.
# Never replace or remove a user-modified or another desktop's configuration.
LEGACY=$(mktemp)
printf '%s\n' '[preferred]' 'org.freedesktop.impl.portal.FileChooser=lumen' > "$LEGACY"
if cmp -s "$LEGACY" "$CONFIG_HOME/xdg-desktop-portal/portals.conf"; then
    rm "$CONFIG_HOME/xdg-desktop-portal/portals.conf"
fi
rm -f "$LEGACY"
# D-Bus Exec uses shell-style quoting, not a shell. Escape its quoted argument.
DBUS_EXEC=$(printf '%s' "$BIN/lumen-portal" | sed 's/\\/\\\\/g; s/"/\\"/g')
cat > "$DBUS_DATA/org.freedesktop.impl.portal.desktop.lumen.service" <<SERVICE
[D-BUS Service]
Name=org.freedesktop.impl.portal.desktop.lumen
Exec="$DBUS_EXEC"
SERVICE

if "$PORTAL_ONLY"; then
    echo "Lumen portal and picker installed in $PREFIX (no services restarted)."
    exit 0
fi

# Cursors use the system Adwaita theme; no custom theme needs to be installed.

# Register native tools for desktop launchers outside Lumen too.
mkdir -p "$DATA_HOME/applications"
DESKTOP_BIN=$(printf '%s' "$BIN" | sed 's/\\/\\\\/g; s/"/\\"/g; s/%/%%/g')
for app in lumen-network lumen-bluetooth lumen-monitor lumen-recorder; do
    entry="$DATA_HOME/applications/$app.desktop"
    while IFS= read -r line; do
        case "$line" in
            Exec=*) printf 'Exec="%s/%s"\n' "$DESKTOP_BIN" "$app" ;;
            *) printf '%s\n' "$line" ;;
        esac
    done < "apps/${app#lumen-}/$app.desktop" > "$entry"
    printf 'X-Lumen-Managed=true\n' >> "$entry"
    chmod 644 "$entry"
done

# The login screen runs its own copy (see install-greeter.sh); keep it current.
# Inside a toolbox the host's /usr/local is under /run/host.
GREETER_BIN=/usr/local/bin/lumen
[ -e /run/host/usr/local/bin/lumen ] && GREETER_BIN=/run/host/usr/local/bin/lumen
if [ -O "$GREETER_BIN" ]; then
    cp -f "$BIN/lumen" "$GREETER_BIN" 2>/dev/null || echo "Note: couldn't update the login screen's copy of Lumen (in use?)."
fi

cat > "$PREFIX/lumen-session" <<SESSION
#!/bin/sh
# Started by the display manager for the Lumen session.
export XDG_CURRENT_DESKTOP=Lumen
export XDG_SESSION_DESKTOP=Lumen
export XDG_SESSION_TYPE=wayland
export PATH="$BIN:\$PATH"
export GTK_USE_PORTAL=1
exec "$BIN/lumen" --tty
SESSION
chmod 755 "$PREFIX/lumen-session"

mkdir -p "$CONFIG_HOME/lumen"
[ -f "$CONFIG_HOME/lumen/config.toml" ] || cp config/default.toml "$CONFIG_HOME/lumen/config.toml"

SESSION_FILE=$(mktemp)
cat > "$SESSION_FILE" <<DESKTOP
[Desktop Entry]
Name=Lumen
Comment=Lumen desktop (Material You, VRR, HDR)
Exec=$PREFIX/lumen-session
Type=Application
DesktopNames=Lumen
DESKTOP
chmod 644 "$SESSION_FILE"

# Login managers only read system session directories, which need root once.
TARGET=/usr/local/share/wayland-sessions/lumen.desktop
if ! cmp -s "$SESSION_FILE" "$TARGET" 2>/dev/null; then
    echo "Adding Lumen to the login screen (asks for your password)…"
    if command -v pkexec >/dev/null 2>&1; then
        pkexec /bin/sh -c "mkdir -p /usr/local/share/wayland-sessions && install -m 644 '$SESSION_FILE' '$TARGET'"
    else
        sudo sh -c "mkdir -p /usr/local/share/wayland-sessions && install -m 644 '$SESSION_FILE' '$TARGET'"
    fi
fi
rm -f "$SESSION_FILE"

echo
echo "Lumen is installed in $PREFIX."
echo "Log out, pick \"Lumen\" in the session menu on the login screen, and sign in."
echo "Emergency exit: Ctrl+Alt+Backspace. Log: ~/.local/state/lumen/lumen.log"

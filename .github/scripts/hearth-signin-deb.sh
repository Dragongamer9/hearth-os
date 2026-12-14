#!/bin/sh
# Compatibility package for the existing hearth-admin deb-install path.
set -eu
version=$1
output=$2
src=os/system_files/usr/libexec/nimbus
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
lib=/usr/libexec/hearth-signin-bootstrap
install -Dm644 "$src/hearth-signin-setup.py" "$root$lib/hearth-signin-setup.py"
install -Dm755 "$src/hearth-signin-start" "$root$lib/hearth-signin-start"
mkdir -p "$root/DEBIAN"
cat >"$root/DEBIAN/control" <<CONTROL
Package: hearth-signin-bootstrap
Version: $version
Architecture: all
Maintainer: Dragongamer9
Depends: python3
Description: Opt-in SDDM support for Hearth Store Session updates
CONTROL
cat >"$root/DEBIAN/postinst" <<'SCRIPT'
#!/bin/sh
set -eu
if [ "$1" = configure ]; then
    /usr/bin/python3 -I /usr/libexec/hearth-signin-bootstrap/hearth-signin-setup.py install
fi
SCRIPT
cat >"$root/DEBIAN/prerm" <<'SCRIPT'
#!/bin/sh
set -eu
if [ "$1" = remove ]; then
    /usr/bin/python3 -I /usr/libexec/hearth-signin-bootstrap/hearth-signin-setup.py undo
fi
SCRIPT
cat >"$root$lib/hearth-signin-enable" <<'SCRIPT'
#!/bin/sh
# pkexec authenticates this fixed entry point on images with the older hearth-admin.
set -eu
exec /usr/bin/python3 -I /usr/libexec/hearth-signin-bootstrap/hearth-signin-setup.py enable
SCRIPT
chmod 0755 "$root$lib/hearth-signin-enable"
sh -n "$root$lib/hearth-signin-enable"
chmod 0755 "$root/DEBIAN/postinst" "$root/DEBIAN/prerm"
sh -n "$root/DEBIAN/postinst"
sh -n "$root/DEBIAN/prerm"
dpkg-deb --root-owner-group --build "$root" "$output"

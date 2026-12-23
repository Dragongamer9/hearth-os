#!/bin/sh
# The Boot checks part's package (hosts/boot-checks): installed once with the admin password through the existing
# hearth-admin deb-install (every 1.18 image has it), kept across Hearth OS updates by hearth-unlock (it puts the
# package back, and its postinst runs again: that's when the Store's copy takes itself off once the image has the fix).
# Its scripts never fail: a failed postinst would leave dpkg half done, and hearth-unlock starts without your packages
# when dpkg is half done (red flag 2). A refused check changes nothing and says why on the Store's page.
set -eu
version=$1
output=$2
src=hosts/boot-checks
gen=os-bases/peppermint/system_files/usr/lib/systemd/system-generators/hearth-etc-guard
root=$(mktemp -d)
chmod 0755 "$root"
trap 'rm -rf "$root"' EXIT
lib=/usr/libexec/hearth-boot-checks
install -Dm644 "$src/hearth-boot-checks-setup.py" "$root$lib/hearth-boot-checks-setup.py"
install -Dm644 "$src/hearth-boot-checks-guard" "$root$lib/hearth-boot-checks-guard"
install -Dm644 "$gen" "$root$lib/hearth-etc-guard"
install -Dm644 "$src/hearth-boot-good-firebox.service" "$root$lib/hearth-boot-good-firebox.service"
mkdir -p "$root/DEBIAN"
cat >"$root/DEBIAN/control" <<CONTROL
Package: hearth-boot-checks
Version: $version
Architecture: all
Maintainer: Dragongamer9
Depends: python3
Description: Hearth Store Boot checks: the fixed boot check in front of the image's own one
CONTROL
cat >"$root/DEBIAN/postinst" <<'SCRIPT'
#!/bin/sh
# Never fails (see hearth-boot-checks-deb.sh): the outcome is in /var/lib/hearth/boot-checks/status.json.
if [ "$1" = configure ]; then
    /usr/bin/python3 -I /usr/libexec/hearth-boot-checks/hearth-boot-checks-setup.py install || true
fi
exit 0
SCRIPT
cat >"$root/DEBIAN/prerm" <<'SCRIPT'
#!/bin/sh
# "Put back the built-in boot check" (deb-remove): the files in /etc go; an upgrade keeps them. Never fails.
if [ "$1" = remove ]; then
    /usr/bin/python3 -I /usr/libexec/hearth-boot-checks/hearth-boot-checks-setup.py undo || true
fi
exit 0
SCRIPT
chmod 0755 "$root/DEBIAN/postinst" "$root/DEBIAN/prerm"
sh -n "$root/DEBIAN/postinst"
sh -n "$root/DEBIAN/prerm"
dpkg-deb --root-owner-group --build "$root" "$output"

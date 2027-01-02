#!/usr/bin/env bash
# Our commands' new names (names.list, parts.d/99-names.sh): each runs the right program, Tab offers no old one, and the old ones still run
# (session/names.py, in a virtual PC).   36-names.sh OUT
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"
[ -s "$out/root/usr/share/brackhorn/names" ] || { echo "WRONG: this system has no new names (parts.d/99-names.sh)"; exit 1; }
# Nothing that starts the PC or the session goes by a new name yet: a system from before couldn't.
new="$(grep -rlE '/bin/brackhorn-' "$out/root/etc/hearth" "$out/root/usr/lib/systemd" "$out/root/usr/share/dbus-1" "$out/root/etc/pam.d" 2>/dev/null)"
[ -z "$new" ] || { echo "WRONG: started by a new name: $new"; exit 1; }
rm -f names.img; DATA_MIB=2048 "$here/disk.sh" "$out" names.img 'good=a' empty || exit 1
at=$((2048 * 512)); mcopy -n -i "names.img@@$at" ::/hearth/a/cmdline names.cmd || exit 1
sed 's/hearth.test=1//; s/$/ hearth.test.shell=ttyS1/' names.cmd | tr -d '\n' > names.new && mcopy -o -i "names.img@@$at" names.new ::/hearth/a/cmdline || exit 1
cp /usr/share/OVMF/OVMF_VARS_4M.fd names.vars
timeout 1500 python3 "$here/session/names.py" names.img names.vars; c=$?
rm -f names.*; exit $c

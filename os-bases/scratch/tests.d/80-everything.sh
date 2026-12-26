#!/usr/bin/env bash
# Everything in one system, the way a person meets it: Hearth's USB stick starts in a virtual PC, the installer puts Hearth on the PC's
# drive (a keyboard alone), that drive starts, they sign in, and use it (session/everything.py).   80-everything.sh OUT
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")" && pwd)"
[ -d "$out/root" ] && export EVERYTHING="$(sudo du -sm --apparent-size "$out/root" | cut -f1) MB unpacked, packed"
[ -s "$out/system.sqfs" ] || { . "$here/../pack.sh"; sudo mksquashfs "$out/root" "$out/system.sqfs" -all-root "${squash[@]}" -noappend -quiet; sudo chown "$(id -u)" "$out/system.sqfs"; }
EVERYTHING="${EVERYTHING:-} $(($(stat -c %s "$out/system.sqfs") >> 20))" SYSTEM="$out/system.sqfs" exec bash "$here/72-install-screens.sh" "$out" keys

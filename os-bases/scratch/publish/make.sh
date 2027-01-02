#!/usr/bin/env bash
# An update for the Hearth Store, made from a finished build (scratch-publish.yml; tests.d/84-publish.sh does the same and updates a virtual
# PC from the result). It publishes nothing and signs nothing.
#   make.sh system|hearth-boot VERSION OUT URL SEND LIST.json [NOTES]
# OUT: the build's folder; URL: where the files will be; SEND: gets the files and entry.json; LIST.json: the Store's list, which gets the
# entry; NOTES: what's new, one line each, separated by |
set -euo pipefail
what="$1" ver="$2" out="$3" url="$4" send="$5" list="$6"; here="$(cd "$(dirname "$0")" && pwd)"; t="$(mktemp -d -p "${TMP_AT:-.}")"; trap 'rm -rf "$t"' EXIT
IFS='|' read -ra notes <<<"${7:-}"
if [ "$what" = system ]; then
  . "$here/../pack.sh"
  sudo mksquashfs "$out/root" "$t/system.sqfs" -all-root "${squash[@]}" -noappend -quiet && sudo chown "$(id -u)" "$t/system.sqfs"
  # WITH_START=1: also the start for PCs that come from Hearth OS without a USB stick, made for exactly this system.
  if [ -n "${WITH_START:-}" ]; then
    HEARTH_REAL=1 SYSTEM="$t/system.sqfs" SYSTEM_VERSION="$ver" "$here/../disk.sh" "$out" "$t/stick.img" 'good=a' empty 'hearth.installer=1'
    TARGET_DIR="$t/target" "$here/../step/step.sh" "$t/stick.img" "$t/system.sqfs" "$t/start.efi"; rm -f "$t/stick.img"; export START_EFI="$t/start.efi"
  fi
  u=-; [ -f "$out/ucode.img" ] && u="$out/ucode.img"
  python3 "$here/publish.py" system "$ver" "$t/system.sqfs" "$out/bzImage" "$u" "$url" "$send" "${notes[@]}"
else
  mkdir -p "$t/part/boot" && cp "$out/boot/BOOTX64.EFI" "$t/part/boot/hearth-boot.efi" && mksquashfs "$t/part" "$t/part.sqfs" -all-root -noappend -quiet
  python3 "$here/publish.py" part hearth-boot "$ver" "$t/part.sqfs" "$url" "$send" "${notes[@]}"
fi
python3 "$here/publish.py" add "$list" "$send/entry.json" && python3 "$here/../../../tools/store-check.py" "$list"

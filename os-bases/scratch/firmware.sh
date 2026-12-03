#!/usr/bin/env bash
# Firmware for real PCs: kernel.org's linux-firmware (checked against its published checksum), only what
# firmware.list names, into the system's /lib/firmware. Kept in OUT between builds.
#   firmware.sh OUT ROOT_FIRMWARE_DIR
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
out="$1"; dest="$2"
ver="$(awk '$1=="version"{print $2}' "$here/firmware.list")"
keep="$out/firmware-$ver"
if [ ! -d "$keep" ]; then
  work="$out/firmware-work"; rm -rf "$work"; mkdir -p "$work"; cd "$work"
  curl -fsSLO "https://cdn.kernel.org/pub/linux/kernel/firmware/linux-firmware-$ver.tar.xz"
  curl -fsSLO "https://cdn.kernel.org/pub/linux/kernel/firmware/sha256sums.asc"
  grep " linux-firmware-$ver.tar.xz\$" sha256sums.asc | sha256sum -c -
  tar xf "linux-firmware-$ver.tar.xz"
  src="$work/linux-firmware-$ver"
  mkdir -p "$keep.part"
  cd "$src"
  awk '$1!="version" && $1!~/^#/ && NF' "$here/firmware.list" | while read -r want; do
    found=0
    for f in $want; do
      [ -e "$f" ] || continue
      found=1
      mkdir -p "$keep.part/$(dirname "$f")"
      cp -a "$f" "$keep.part/$(dirname "$f")/"
    done
    [ "$found" = 1 ] || echo "::warning title=Firmware::$want isn't in linux-firmware $ver (firmware.list)"
  done
  # Links in linux-firmware (WHENCE's Link: lines) that point at what we kept.
  if [ -f WHENCE ]; then
    awk '/^Link: /{print $2, $4}' WHENCE | while read -r link to; do
      [ -e "$keep.part/$(dirname "$link")/$to" ] || continue
      mkdir -p "$keep.part/$(dirname "$link")"; ln -sfn "$to" "$keep.part/$link"
    done
  fi
  # Packed (xz with crc32, as the kernel's firmware loader reads it): name.xz, links too.
  find "$keep.part" -type f -print0 | xargs -0 -r -P"$(nproc)" -n 16 xz -C crc32 -9
  find "$keep.part" -type l | while read -r l; do t="$(readlink "$l")"; rm "$l"; ln -s "$t.xz" "$l.xz"; done
  mv "$keep.part" "$keep"
  cd "$out"; rm -rf "$work"
fi
mkdir -p "$dest"
cp -a "$keep"/. "$dest/"
echo "::notice title=Firmware::linux-firmware $ver: $(find "$dest" -type f | wc -l) files, $(du -sh "$dest" | cut -f1)"

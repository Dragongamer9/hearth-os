#!/usr/bin/env bash
# Is what was tested what's in the USB image, the lock on the PC's own drives with it? Read out of the image itself.
#   usb-check.sh OUT IMAGE
set -euo pipefail
out="$1"; img="$2"; w="$(mktemp -d)"; trap 'rm -rf "${w:?}"' EXIT
wrong() { echo "::error title=USB image::$*"; exit 1; }
mcopy -n -i "$img@@1M" ::/EFI/BOOT/BOOTX64.EFI "$w/boot"; cmp "$w/boot" "$out/boot/BOOTX64.EFI" || wrong "its start program isn't the tested one"
for slot in "a 2" "b 3"; do
  read -r s n <<< "$slot"
  [ "$(mtype -i "$img@@1M" "::/hearth/$s/version")" = "$(cat "$(dirname "$0")/../VERSION")" ] || wrong "slot $s doesn't say its version"
  mcopy -n -i "$img@@1M" "::/hearth/$s/linux.efi" "$w/kernel"; cmp "$w/kernel" "$out/bzImage" || wrong "slot $s: its kernel isn't the tested one"; rm "$w/kernel"
  mcopy -n -i "$img@@1M" "::/hearth/$s/cmdline" "$w/line"
  for x in pstore.backend=none efi_pstore.pstore_disable=1; do grep -qw -- "$x" "$w/line" || wrong "slot $s: $x isn't on its start line"; done; ! grep -q hearth.test "$w/line" || wrong "slot $s: a test's words are on its start line"; rm "$w/line"
  start="$(sfdisk -J "$img" | python3 -c 'import json,sys; print(json.load(sys.stdin)["partitiontable"]["partitions"][int(sys.argv[1]) - 1]["start"])' "$n")"
  sudo unsquashfs -o $((start * 512)) -cat "$img" init > "$w/init"; sudo cat "$out/root/init" | cmp - "$w/init" || wrong "slot $s: its first program isn't the tested one"
  for x in /run/hearth/locked-drives "couldn't lock "; do grep -qaF -- "$x" "$w/init" || wrong "slot $s: the lock on the PC's own drives isn't in its first program ($x)"; done
done
echo "::notice title=USB image::its start program, both kernels and both systems' first program are the tested ones, byte for byte, with the lock on the PC's own drives in them"

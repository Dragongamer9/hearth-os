#!/usr/bin/env bash
# Starts a Hearth disk in QEMU with UEFI firmware (OVMF) until hearth-init says HEARTH-BOOT-OK or -FAILED and turns
# it off (restarts are allowed: that's how a failed update falls back). LOG gets everything on the serial line.
#   run-disk.sh DISK LOG [SECOND_DISK [MORE QEMU ARGUMENTS...]]
# In the environment:
#   VARS      a file for the firmware's own settings (its start-up list), kept between starts.
#   MMC=1     the disk is built-in storage (/dev/mmcblk0) instead of a virtual PC's own kind of disk. QEMU's firmware can't start
#             from that, so KERNEL (a file) and APPEND (its start line) say what starts.
#   WRITES=FILE  every write the virtual PC makes to the disk is kept there, in order (install/powercut.py reads it). QEMU may not join
#                writes then: its list can't hold one of more than 1022 pieces, and the virtual PC gets a write error.
#   SECONDS_MOST=N  how long it may take (420).   MEM=N  its memory in MB (2048).
set -uo pipefail
disk="$1"; log="$2"; second=()
[ -n "${3:-}" ] && second=(-drive file="$3",format=raw,if=virtio,readonly=on)
vars="${VARS:-$(mktemp)}"; [ -s "$vars" ] || cp /usr/share/OVMF/OVMF_VARS_4M.fd "$vars"
first=(-drive file="$disk",format=raw,if=virtio)
if [ -n "${WRITES:-}" ]; then
  : > "$WRITES"
  first=(-blockdev "driver=blklogwrites,node-name=hd,file.driver=file,file.filename=$disk,log.driver=file,log.filename=$WRITES,log-sector-size=512" -device virtio-blk-pci,drive=hd,bootindex=1,request-merging=off)
fi
if [ -n "${MMC:-}" ]; then
  # (the second disk takes the first one's place too, so it's /dev/vdb as always)
  first=(-device sdhci-pci -drive file="$disk",format=raw,if=none,id=mmc -device sd-card,drive=mmc "${second[@]}" -kernel "$KERNEL" -append "$APPEND")
fi
# ONLY="..."  QEMU's words for the one drive there is, of another kind (the second disk comes after it as /dev/vdb: an empty one is /dev/vda).
if [ -n "${ONLY:-}" ]; then
  e="$(mktemp)"; truncate -s 1M "$e"
  # shellcheck disable=SC2206
  first=($ONLY -drive file="$e",format=raw,if=virtio)
fi
[ ! -e /dev/kvm ] || [ -w /dev/kvm ] || sudo chmod 666 /dev/kvm; accel=(); [ -w /dev/kvm ] && accel=(-enable-kvm -cpu host)
timeout "${SECONDS_MOST:-420}" qemu-system-x86_64 "${accel[@]}" -m "${MEM:-2048}" -smp 2 -nographic \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,file="$vars" \
  "${first[@]}" "${second[@]}" "${@:4}" \
  -nic user,model=virtio-net-pci > "$log" 2>&1
tr -d '\r' < "$log" | sed 's/\x1b\[[0-9;?]*[a-zA-Z]//g' > "$log.txt"
grep -q HEARTH-BOOT-OK "$log.txt"

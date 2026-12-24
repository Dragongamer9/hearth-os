#!/usr/bin/env bash
# Starts a Hearth disk in QEMU with UEFI firmware (OVMF) until hearth-init says HEARTH-BOOT-OK or -FAILED and turns
# it off (restarts are allowed: that's how a failed update falls back). LOG gets everything on the serial line.
#   run-disk.sh DISK LOG [SECOND_DISK [MORE QEMU ARGUMENTS...]]
# In the environment:
#   VARS      a file for the firmware's own settings (its start-up list), kept between starts.
#   MMC=1     the disk is built-in storage (/dev/mmcblk0) instead of a virtual PC's own kind of disk. QEMU's firmware can't start
#             from that, so KERNEL (a file) and APPEND (its start line) say what starts.
#   SECONDS_MOST=N  how long it may take (420).
set -uo pipefail
disk="$1"; log="$2"; second=()
[ -n "${3:-}" ] && second=(-drive file="$3",format=raw,if=virtio,readonly=on)
vars="${VARS:-$(mktemp)}"; [ -s "$vars" ] || cp /usr/share/OVMF/OVMF_VARS_4M.fd "$vars"
first=(-drive file="$disk",format=raw,if=virtio)
if [ -n "${MMC:-}" ]; then
  # (the second disk takes the first one's place too, so it's /dev/vdb as always)
  first=(-device sdhci-pci -drive file="$disk",format=raw,if=none,id=mmc -device sd-card,drive=mmc "${second[@]}" -kernel "$KERNEL" -append "$APPEND")
fi
accel=(); [ -w /dev/kvm ] && accel=(-enable-kvm -cpu host)
timeout "${SECONDS_MOST:-420}" qemu-system-x86_64 "${accel[@]}" -m 2048 -smp 2 -nographic \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,file="$vars" \
  "${first[@]}" "${second[@]}" "${@:4}" \
  -nic user,model=virtio-net-pci > "$log" 2>&1
tr -d '\r' < "$log" | sed 's/\x1b\[[0-9;?]*[a-zA-Z]//g' > "$log.txt"
grep -q HEARTH-BOOT-OK "$log.txt"

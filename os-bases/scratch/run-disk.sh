#!/usr/bin/env bash
# Starts a Hearth disk in QEMU with UEFI firmware (OVMF) until hearth-init says HEARTH-BOOT-OK or -FAILED and turns
# it off (restarts are allowed: that's how a failed update falls back). LOG gets everything on the serial line.
#   run-disk.sh DISK LOG [SECOND_DISK]
set -uo pipefail
disk="$1"; log="$2"; second=()
[ -n "${3:-}" ] && second=(-drive file="$3",format=raw,if=virtio,readonly=on)
vars="$(mktemp)"; cp /usr/share/OVMF/OVMF_VARS_4M.fd "$vars"
accel=(); [ -w /dev/kvm ] && accel=(-enable-kvm -cpu host)
timeout 420 qemu-system-x86_64 "${accel[@]}" -m 1024 -smp 2 -nographic \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,file="$vars" \
  -drive file="$disk",format=raw,if=virtio "${second[@]}" \
  -nic user,model=virtio-net-pci > "$log" 2>&1
tr -d '\r' < "$log" | sed 's/\x1b\[[0-9;?]*[a-zA-Z]//g' > "$log.txt"
grep -q HEARTH-BOOT-OK "$log.txt"

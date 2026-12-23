#!/usr/bin/env bash
# Makes a Hearth disk: GPT with the EFI partition (hearth-boot, each slot's kernel and command line, the slot
# state), system slots a and b (squashfs, read-only) and the data partition (ext4).
#   disk.sh OUT_DIR DISK STATE B [MORE_FOR_A]
# STATE: the slot state to start with ("good=a" or "good=a\ntrying=b\ntries=1").
# B: what slot b holds: good (the same system), broken (its kernel can't find its system: a failed update), space
# (nothing yet, ready for hearth-update), or empty (no slot b at all).
# MORE_FOR_A: added to slot a's kernel command line (the update test's hearth.test.update=/dev/vdb).
# HEARTH_REAL=1 in the environment: for a real PC (see cmd below).
set -euo pipefail
out="$(realpath "$1")"; disk="$2"; state="$3"; b="$4"; more_a="${5:-}"
here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
A_UUID=6e9a2b51-0d1c-4c1a-9a7e-4a1d5e0000a1
B_UUID=6e9a2b51-0d1c-4c1a-9a7e-4a1d5e0000b2
NOWHERE=6e9a2b51-0d1c-4c1a-9a7e-4a1d5e0000ff
# Sectors (512 bytes): EFI 64 MiB, slots 5 GiB each (the desktop, its apps, the graphics drivers and their firmware are in them now), data 64 MiB.
ESP_START=2048;  ESP_SIZE=131072
A_START=133120;  SLOT_SIZE=10485760
B_START=$((A_START + SLOT_SIZE))
D_START=$((B_START + SLOT_SIZE));  D_SIZE=131072
TOTAL=$((D_START + D_SIZE + 2048))

# The system (from the start-up image's root), read-only.
cp -a "$out/root" "$work/root"
# The start and update tests go without the built-in Proton (1.4 GB each time); a real PC's disk has it.
[ -n "${HEARTH_REAL:-}" ] || rm -rf "$work"/root/usr/share/hearth/proton/GE-*
mkdir -p "$work/root/boot/efi" "$work/root/var/hearth"
mksquashfs "$work/root" "$work/system.sqfs" -all-root -comp xz -noappend -quiet

cmd() { echo "console=ttyS0 root=PARTUUID=$1 rootfstype=squashfs ro init=/init panic=3 ip=dhcp hearth.test=1"; }
# HEARTH_REAL=1: a disk for a real PC (a USB stick to start from), not the build machines' test: the screen instead of
# the serial line, no checks-then-power-off, wait for the stick to show up (USB disks appear a moment after start),
# and no waiting for a network at start.
if [ -n "${HEARTH_REAL:-}" ]; then
  cmd() { echo "console=tty0 root=PARTUUID=$1 rootfstype=squashfs ro rootwait init=/init panic=10 loglevel=4"; }
fi
truncate -s $((ESP_SIZE * 512)) "$work/esp.img"
mformat -i "$work/esp.img" -F -v HEARTHESP ::
mmd -i "$work/esp.img" ::/EFI ::/EFI/BOOT ::/hearth ::/hearth/a ::/hearth/b
mcopy -i "$work/esp.img" "$out/boot/BOOTX64.EFI" ::/EFI/BOOT/BOOTX64.EFI
mcopy -i "$work/esp.img" "$out/bzImage" ::/hearth/a/linux.efi
echo "$(cmd "$A_UUID") $more_a" > "$work/cmdline-a"
mcopy -i "$work/esp.img" "$work/cmdline-a" ::/hearth/a/cmdline
case "$b" in
  good)   mcopy -i "$work/esp.img" "$out/bzImage" ::/hearth/b/linux.efi; cmd "$B_UUID" > "$work/cmdline-b" ;;
  broken) mcopy -i "$work/esp.img" "$out/bzImage" ::/hearth/b/linux.efi; cmd "$NOWHERE" > "$work/cmdline-b" ;;
  space)  cmd "$B_UUID" > "$work/cmdline-b" ;;
  empty)  : ;;
esac
[ -f "$work/cmdline-b" ] && mcopy -i "$work/esp.img" "$work/cmdline-b" ::/hearth/b/cmdline
printf "$state\n" > "$work/state"
mcopy -i "$work/esp.img" "$work/state" ::/hearth/state
mcopy -i "$work/esp.img" "$work/state" ::/hearth/state.bak

truncate -s $((D_SIZE * 512)) "$work/data.img"
mkfs.ext4 -q -L HEARTH-DATA "$work/data.img"

truncate -s $((TOTAL * 512)) "$disk"
sfdisk -q "$disk" <<PARTS
label: gpt
start=$ESP_START, size=$ESP_SIZE, type=C12A7328-F81F-11D2-BA4B-00A0C93EC93B, name="HEARTH-ESP"
start=$A_START, size=$SLOT_SIZE, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, uuid=$A_UUID, name="HEARTH-SYSTEM-A"
start=$B_START, size=$SLOT_SIZE, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, uuid=$B_UUID, name="HEARTH-SYSTEM-B"
start=$D_START, size=$D_SIZE, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, name="HEARTH-DATA"
PARTS
dd if="$work/esp.img" of="$disk" bs=512 seek=$ESP_START conv=notrunc status=none
dd if="$work/system.sqfs" of="$disk" bs=512 seek=$A_START conv=notrunc status=none
[ "$b" = good ] && dd if="$work/system.sqfs" of="$disk" bs=512 seek=$B_START conv=notrunc status=none
dd if="$work/data.img" of="$disk" bs=512 seek=$D_START conv=notrunc status=none
rm -rf "$work"
echo "made $disk (slot b: $b)"

#!/usr/bin/env bash
# Makes a Hearth disk: GPT with the EFI partition (hearth-boot, each slot's kernel and command line, the start-up
# state), system slots a and b (squashfs, read-only) and the data partition (ext4).
#   disk.sh OUT_DIR DISK STATE B [MORE_FOR_A]
# STATE: the state to start with ("good=a" or "good=a\ntrying=b\ntries=1").
# B: what slot b holds: good (the same system), broken (its kernel can't find its system: a failed update), space
# (nothing yet, ready for hearth-update), or empty (no slot b at all).
# MORE_FOR_A: added to slot a's kernel command line (a test's hearth.test.run=/dev/vdb).
# In the environment:
#   HEARTH_REAL=1   the USB stick for a real PC: starts the installer (or Hearth from the stick, in its start menu), and
#                   its data partition fills the stick at its first start.
#   SYSTEM=FILE     a system image made already, instead of making one from OUT_DIR/root.
#   SYSTEM_VERSION=N  this system's number, for the Store to compare with (the owner's; none: not written).
#   DATA_MIB=N      the data partition's size (256).
#
# A real PC's disk is made by hearth-install (init/src/install.rs), with the same partitions but bigger: EFI 1 GiB (four
# kernels and their microcode fit many times over), slots of 12 GiB (8 on a small drive), data the rest.
#
# Why ext4 for your files, not btrfs: going back is what the slots and update sets are for, so its snapshots aren't
# needed; e2fsck repairs a damaged ext4 at start by itself, where a damaged btrfs often needs somebody who knows how; it
# grows while in use; and a full ext4 still lets the system's own programs write (a full btrfs can refuse even deleting).
set -euo pipefail
. "$(dirname "$0")/pack.sh"
out="$(realpath "$1")"; disk="$2"; state="$3"; b="$4"; more_a="${5:-}"
work="$(mktemp -d)"
trap 'rm -rf "${work:?}"' EXIT
real="${HEARTH_REAL:-}"
# A stick says which version it is (VERSION: the owner's number), and so does the PC it's installed on.
if [ -n "$real" ]; then SYSTEM_VERSION="${SYSTEM_VERSION:-$(tr -d '[:space:]' < "$(dirname "$0")/VERSION")}"; fi
# In sectors (512 bytes): EFI 512 MiB, slots 5 GiB each (6 on a stick: all of it fits one sold as 16 GB), data.
MIB=2048
if [ -n "$real" ]; then
  # Its own numbers each time it's made: two sticks (or a stick and a PC) in one computer are never mixed up.
  A_UUID=$(cat /proc/sys/kernel/random/uuid); B_UUID=$(cat /proc/sys/kernel/random/uuid); slot_gib=6
else
  A_UUID=6e9a2b51-0d1c-4c1a-9a7e-4a1d5e0000a1; B_UUID=6e9a2b51-0d1c-4c1a-9a7e-4a1d5e0000b2; slot_gib=5
fi
NOWHERE=6e9a2b51-0d1c-4c1a-9a7e-4a1d5e0000ff
ESP_START=$MIB; ESP_SIZE=$((512 * MIB)); SLOT_SIZE=$((slot_gib * 1024 * MIB))
A_START=$((ESP_START + ESP_SIZE)); B_START=$((A_START + SLOT_SIZE))
# A stick has a small partition any PC can read (Windows, Mac, Linux), where each start puts its logs (devices/sendlogs, --stick).
LOGS_START=$((B_START + SLOT_SIZE)); LOGS_SIZE=0; if [ -n "$real" ]; then LOGS_SIZE=$((64 * MIB)); fi
D_START=$((LOGS_START + LOGS_SIZE)); D_SIZE=$((${DATA_MIB:-256} * MIB))
TOTAL=$((D_START + D_SIZE + MIB))

# The system (from the start-up image's root), read-only. Kept between calls: packing it takes minutes.
# The start and update tests go without the built-in Proton and Nvidia's driver (2 GB each time); a real PC's disk has them.
system="${SYSTEM:-$out/system${real:+-real}.sqfs}"; without=(); [ -n "$real" ] || without=(-wildcards -e 'usr/share/hearth/proton/GE-*' 'usr/share/hearth/layers/*')
if [ -z "${SYSTEM:-}" ] && ! [ "$system" -nt "$out/initramfs.cpio.gz" ]; then
  rm -f "${system:?}"
  mksquashfs "$out/root" "$system" -all-root "${squash[@]}" -noappend -quiet "${without[@]}"
fi
if [ "$(stat -c %s "$system")" -gt $((SLOT_SIZE * 512)) ]; then
  echo "error: the system is $(($(stat -c %s "$system") >> 20)) MB and a slot holds $((SLOT_SIZE / 2048)) MB" >&2; exit 1
fi
# The installer's own rule (install.rs, divide): on a drive sold as 32 GB a slot is 4 GB, and the system has to leave a third of it free.
if [ -n "$real" ] && [ $(($(stat -c %s "$system") * 3 / 2)) -gt $((4 << 30)) ]; then
  echo "error: the system is $(($(stat -c %s "$system") >> 20)) MB: more than the $(((4 << 30) * 2 / 3 >> 20)) MB that fit a 32 GB drive, so the installer would refuse those" >&2; exit 1
fi

cmd() { echo "console=ttyS0 root=PARTUUID=$1 rootfstype=squashfs ro init=/init panic=3 ip=dhcp hearth.test=1"; }
# On a real PC: the screen instead of the serial line, no checks-then-power-off, wait for the stick to show up (USB disks
# appear a moment after start), and no waiting for a network at start. When its kernel crashes nothing is kept in the PC's own memory
# (UEFI variables), which isn't the stick's to write in; an installed Hearth does keep it.
if [ -n "$real" ]; then
  cmd() { echo "console=tty0 root=PARTUUID=$1 rootfstype=squashfs ro rootwait init=/init panic=10 pstore.backend=none efi_pstore.pstore_disable=1 quiet loglevel=3 vt.global_cursor_default=0"; }
fi
esp="$work/esp.img"
truncate -s $((ESP_SIZE * 512)) "$esp"
mformat -i "$esp" -F -v HEARTHESP ::
mmd -i "$esp" ::/EFI ::/EFI/BOOT ::/hearth ::/hearth/a ::/hearth/b
mcopy -i "$esp" "$out/boot/BOOTX64.EFI" ::/EFI/BOOT/BOOTX64.EFI
kernel() { # SLOT: its kernel, and the processor's microcode when there is one
  mcopy -i "$esp" "$out/bzImage" "::/hearth/$1/linux.efi"
  # its size and sum, looked at before it's started (state/src/lib.rs, kernel_whole)
  python3 -c 'import sys, zlib; k = open(sys.argv[1], "rb").read(); print("%d %08x" % (len(k), zlib.crc32(k)))' "$out/bzImage" > "$work/sum"
  mcopy -o -i "$esp" "$work/sum" "::/hearth/$1/linux.sum"
  if [ -f "$out/ucode.img" ]; then mcopy -i "$esp" "$out/ucode.img" "::/hearth/$1/ucode.img"; fi
  if [ -n "${SYSTEM_VERSION:-}" ]; then echo "$SYSTEM_VERSION" > "$work/version"; mcopy -i "$esp" "$work/version" "::/hearth/$1/version"; fi
}
kernel a
echo "$(cmd "$A_UUID") $more_a" > "$work/cmdline-a"
mcopy -i "$esp" "$work/cmdline-a" ::/hearth/a/cmdline
case "$b" in
  good)   kernel b; cmd "$B_UUID" > "$work/cmdline-b" ;;
  broken) kernel b; cmd "$NOWHERE" > "$work/cmdline-b" ;;
  space)  cmd "$B_UUID" > "$work/cmdline-b" ;;
  empty)  : ;;
esac
if [ -f "$work/cmdline-b" ]; then mcopy -i "$esp" "$work/cmdline-b" ::/hearth/b/cmdline; fi
# The state's files are one whole sector each: they're only ever written over in place (state/src/lib.rs).
printf '%-511s\n' "$(printf "$state\n")" > "$work/state"
mcopy -i "$esp" "$work/state" ::/hearth/state
mcopy -i "$esp" "$work/state" ::/hearth/state.bak
if [ -n "$real" ]; then
  : > "$work/yes"
  mcopy -i "$esp" "$work/yes" ::/hearth/installer
  mcopy -i "$esp" "$work/yes" ::/hearth/grow
fi

truncate -s $((D_SIZE * 512)) "$work/data.img"
# Made small and ready to become big (a stick's first start).
mkfs.ext4 -q -b 4096 -i 16384 -m 1 -O 64bit -E resize=1073741824 -L HEARTH-DATA "$work/data.img"

logs_row=""; if [ -n "$real" ]; then logs_row="start=$LOGS_START, size=$LOGS_SIZE, type=EBD0A0A2-B9E5-4433-87C0-68B6B72699C7, name=\"HEARTH-LOGS\""$'\n'; fi
rm -f "${disk:?}"; truncate -s $((TOTAL * 512)) "$disk"
sfdisk -q "$disk" <<PARTS
label: gpt
start=$ESP_START, size=$ESP_SIZE, type=C12A7328-F81F-11D2-BA4B-00A0C93EC93B, name="HEARTH-ESP"
start=$A_START, size=$SLOT_SIZE, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, uuid=$A_UUID, name="HEARTH-SYSTEM-A"
start=$B_START, size=$SLOT_SIZE, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, uuid=$B_UUID, name="HEARTH-SYSTEM-B"
${logs_row}start=$D_START, size=$D_SIZE, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, name="HEARTH-DATA"
PARTS
put() { dd if="$1" of="$disk" bs=1M seek=$(($2 / MIB)) conv=notrunc,sparse status=none; }
put "$esp" $ESP_START
put "$system" $A_START
if [ "$b" = good ]; then put "$system" $B_START; fi
if [ -n "$real" ]; then
  truncate -s $((LOGS_SIZE * 512)) "$work/logs.img"; mformat -i "$work/logs.img" -F -v HEARTHLOGS ::
  put "$work/logs.img" $LOGS_START
fi
put "$work/data.img" $D_START
echo "made $disk (slot b: $b)"

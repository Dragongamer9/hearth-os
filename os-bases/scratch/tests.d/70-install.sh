#!/usr/bin/env bash
# Installing: onto an empty disk, started from without the USB stick; and next to Windows, whose partitions stay byte for
# byte what they were.   70-install.sh OUT
. "$(dirname "$0")/../install/vm.sh"
test_system
SYSTEM="$w/system.sqfs" "$here/disk.sh" "$out" "$w/usb.img" 'good=a' good 'hearth.test.run=/dev/vdb loglevel=4'
plan() { # MODE DISK ID
  printf '{"mode":"%s","disk":"%s","id":"%s","user":{"name":"sam","full":"Sam Smith","password":"correct horse"},"hostname":"sams-pc","timezone":"America/Chicago","keyboard":{"layout":"de"},"signin":"start","look":{"name":"glass","mode":"dark"},"kargs":["console=ttyS0","hearth.test=1","hearth.test.run=/dev/vdb"]}\n' "$1" "$2" "$3"
}
# The stick is vda and the steps vdb; the target sits later on the virtual PC's bus, so it's always vdc.
target() { echo "-drive file=$2,format=raw,if=virtio,readonly=on -drive file=$1,format=raw,if=none,id=t,discard=unmap -device virtio-blk-pci,drive=t,serial=TARGET,addr=0x1c"; }

# ---- an empty 80 GB disk
rm -f "${w:?}/pc.img" "${w:?}/pc.vars"; truncate -s 80G "$w/pc.img"
steps put-on < <(cat <<'S'
hearth-install disks
hearth-install run < /run/test/wrong.json && exit 1
echo "WRONG-DRIVE-REFUSED"
hearth-install run < /run/test/own.json && exit 1
echo "OWN-DRIVE-REFUSED"
hearth-install run < /run/test/plan.json || exit 1
S
)
size=$((80 * 1024 * 1024 * 2))
plan whole /dev/vdc "|TARGET|$size" > "$w/put-on.d/plan.json"
plan whole /dev/vdc "|ANOTHER|$size" > "$w/put-on.d/wrong.json"
plan whole /dev/vda "|TARGET|$size" > "$w/put-on.d/own.json"
pack put-on
# shellcheck disable=SC2046
VARS="$w/pc.vars" "$here/run-disk.sh" "$w/usb.img" "$w/put-on" "" $(target "$w/pc.img" "$w/put-on.steps") || fail "installing"
has put-on WRONG-DRIVE-REFUSED; has put-on "error: that drive isn't the one you picked any more"
has put-on OWN-DRIVE-REFUSED; has put-on "error: Hearth can't be installed on the drive it's running from"
has put-on '"disk":"/dev/vdc","entry":true'
sfdisk --verify "$w/pc.img" | grep -q 'No errors' || fail "the new partition table"

# ---- started from it, without the stick, twice
steps first < <(cat <<'S'
is() { [ "$2" = "$3" ] || { echo "NOT RIGHT: $1 is '$2', not '$3'"; exit 1; }; }
is "the PC's name" "$(cat /proc/sys/kernel/hostname)" sams-pc
is "the time zone" "$(cat /etc/timezone)" America/Chicago
is "the time zone's data" "$([ -s /etc/localtime ] && echo there)" there
is "the time zone's link" "$(readlink /etc/localtime)" ../usr/share/zoneinfo/America/Chicago
is "the clock (date)" "$(date +%z)" "$(cat /run/test/zone)"
is "the clock (every C program and Python)" "$(python3 -c 'import time; print(time.strftime("%z"))')" "$(cat /run/test/zone)"
is "whose /home/sam is" "$(stat -c %U:%a /home/sam)" sam:700
is "Documents" "$([ -d /home/sam/Documents ] && [ -d /home/sam/AppData/Roaming ] && echo there)" there
is "the placeholder's folder" "$([ -d /home/hearth ] && echo there)" ""
is "who can read /etc/shadow" "$(stat -c %a /etc/shadow)" 600
while IFS=: read -r n p r; do [ "$n" = sam ] && case "$p" in '$6$'*) echo PASSWORD-HASHED ;; esac; done < /etc/shadow
while read -r l; do case "$l" in *correct*) echo "NOT RIGHT: the password is readable"; exit 1 ;; esac; done < /etc/shadow
echo "machine $(cat /run/machine-id)"
if [ -f /home/sam/Documents/letter.txt ]; then
  [ "$(cat /home/sam/Documents/letter.txt)" = "Dear Mom" ] && [ "$(cat /etc/motd)" = mine ] && [ "$(cat /home/sam/id)" = "$(cat /run/machine-id)" ] || exit 1
  echo SECOND-START-KEPT-EVERYTHING; exit 0
fi
echo "Dear Mom" > /home/sam/Documents/letter.txt; echo mine > /etc/motd; cat /run/machine-id > /home/sam/id
sync; exit 10
S
)
TZ=America/Chicago date +%z > "$w/first.d/zone"; pack first
VARS="$w/pc.vars" "$here/run-disk.sh" "$w/pc.img" "$w/first" "$w/first.steps" || fail "starting the installed Hearth"
has first PASSWORD-HASHED; has first SECOND-START-KEPT-EVERYTHING
has first 'running slot a (the main one)'

# ---- a drive sold as 32 GB (31,268,536,320 bytes, like a Chromebook's): it fits, starts, and leaves room for files
rm -f "$w/small.img" "$w/small.vars"; truncate -s 31268536320 "$w/small.img"
steps put-small < <(cat <<'S'
hearth-install run < /run/test/plan.json || exit 1
S
)
plan whole /dev/vdc "|TARGET|$((31268536320 / 512))" > "$w/put-small.d/plan.json"
pack put-small
# shellcheck disable=SC2046
VARS="$w/small.vars" "$here/run-disk.sh" "$w/usb.img" "$w/put-small" "" $(target "$w/small.img" "$w/put-small.steps") || fail "installing on a 32 GB drive"
sfdisk --verify "$w/small.img" | grep -q 'No errors' || fail "the 32 GB drive's partition table"
steps small < <(cat <<'S'
[ "$(cat /proc/sys/kernel/hostname)" = sams-pc ] || exit 1
set -- $(df -Pk /home | tail -1); echo "SMALL-DRIVE-FREE $(($4 / 1048576)) GiB"
[ "$4" -gt $((18 * 1048576)) ] && echo SMALL-DRIVE-HAS-ROOM
S
)
VARS="$w/small.vars" "$here/run-disk.sh" "$w/small.img" "$w/small" "$w/small.steps" || fail "starting from the 32 GB drive"
has small SMALL-DRIVE-HAS-ROOM; echo "$(said small | grep -ao 'SMALL-DRIVE-FREE.*' | tail -1)"
rm -f "$w/small.img"

# ---- a Chromebook: built-in storage (/dev/mmcblk0), and firmware that won't have anything written in its start-up list. Nothing
# in the firmware knows Hearth afterwards: it finds EFI/BOOT/BOOTX64.EFI on the drive by itself.
rm -f "${w:?}/mmc.img" "${w:?}/mmc.vars"; truncate -s 64G "$w/mmc.img"
# (QEMU's pretend card copies a few MB a second: this stick's system goes without the big files nothing here uses)
find "$out/root" -xdev -type f -size +2M ! -path '*/bin/*' ! -name 'libc.so*' ! -name 'libcrypto*' ! -name 'libpython*' ! -name 'libstdc*' -printf '%P\n' > "$w/big"
find "$out/root/bin/" "$out/root/usr/bin/" -maxdepth 1 -type f -size +25M ! -name 'python*' -printf '%p\n' 2>/dev/null | sed "s#^$out/root/##" >> "$w/big"
mksquashfs "$out/root" "$w/little.sqfs" -all-root -comp zstd -Xcompression-level 3 -noappend -quiet -ef "$w/big"
echo "a system of $(du -m "$w/little.sqfs" | cut -f1) MB for the built-in storage"
SYSTEM="$w/little.sqfs" "$here/disk.sh" "$out" "$w/usb-little.img" 'good=a' empty 'hearth.test.run=/dev/vdb loglevel=4'
esp="$w/usb-little.img@@1M"
mcopy -n -i "$esp" ::/hearth/a/cmdline "$w/line.was"
echo "$(tr -d '\0\n' < "$w/line.was") efi=noruntime" > "$w/line.new"; mcopy -o -i "$esp" "$w/line.new" ::/hearth/a/cmdline
steps put-mmc < <(cat <<'S'
hearth-install disks > /run/disks.json; cat /run/disks.json
id="$(jq -r '.disks[] | select(.dev == "/dev/mmcblk0") | .id' /run/disks.json)"
echo "MMC-DRIVE: $id"
[ "$(jq '[.disks[] | select(.dev | test("boot|rpmb"))] | length' /run/disks.json)" = 0 ] || exit 1
jq -c --arg id "$id" '.id = $id' /run/test/plan.json > /run/plan.json
jq -c '.timezone = "America/Nowhere"' /run/plan.json > /run/nowhere.json
hearth-install run < /run/nowhere.json && exit 1
echo "UNKNOWN-ZONE-REFUSED"
hearth-install run < /run/plan.json || exit 1
S
)
plan whole /dev/mmcblk0 "" | sed 's#America/Chicago#Australia/Adelaide#' > "$w/put-mmc.d/plan.json"; pack put-mmc
SECONDS_MOST=1200 VARS="$w/mmc.vars" "$here/run-disk.sh" "$w/usb-little.img" "$w/put-mmc" "$w/put-mmc.steps" -device sdhci-pci -drive file="$w/mmc.img",format=raw,if=none,id=mmc -device sd-card,drive=mmc || fail "installing on built-in storage"
has put-mmc UNKNOWN-ZONE-REFUSED; has put-mmc "the PC's start-up list wasn't changed"
has put-mmc '"disk":"/dev/mmcblk0","entry":false'
sfdisk --verify "$w/mmc.img" | grep -q 'No errors' || fail "the built-in storage's partition table"
for f in EFI/BOOT/BOOTX64.EFI EFI/Hearth/hearth-boot.efi hearth/a/linux.efi hearth/a/cmdline; do
  mcopy -n -i "$w/mmc.img@@1M" "::/$f" "$w/mmc-$(basename "$f")" || fail "$f isn't on the drive"; done
cmp "$w/mmc-BOOTX64.EFI" "$out/boot/BOOTX64.EFI" || fail "the start-up program where firmware looks by itself isn't ours"
steps mmc < <(cat <<'S'
[ "$(cat /proc/sys/kernel/hostname)" = sams-pc ] && [ -d /home/sam ] || exit 1
[ "$(date +%z)" = "$(cat /run/test/zone)" ] || { echo "NOT RIGHT: the clock is $(date)"; exit 1; }
echo "STARTED-FROM: $(cat /run/hearth/disk)"
S
)
TZ=Australia/Adelaide date +%z > "$w/mmc.d/zone"; pack mmc
# from it as built-in storage (what hearth-boot would start, since QEMU's firmware can't read this kind of drive)
MMC=1 KERNEL="$w/mmc-linux.efi" APPEND="$(tr -d '\0\n' < "$w/mmc-cmdline") hearth.slot=a hearth.entry=a" "$here/run-disk.sh" "$w/mmc.img" "$w/mmc" "$w/mmc.steps" || fail "starting from built-in storage"
has mmc "STARTED-FROM: mmcblk0"
# the same drive through firmware that has never heard of Hearth (new settings, nothing in its list)
rm -f "${w:?}/mmc.vars"
VARS="$w/mmc.vars" "$here/run-disk.sh" "$w/mmc.img" "$w/unlisted" "$w/mmc.steps" || fail "starting with nothing in the PC's start-up list"
has unlisted "[hearth-boot] Hearth's boot loader"; has unlisted "STARTED-FROM: vda"
rm -f "${w:?}/mmc.img" "${w:?}"/mmc-* "${w:?}/usb-little.img" "${w:?}/little.sqfs"

# ---- next to Windows: its EFI partition, reserved one, C: and recovery, with a stretch of free space before recovery
win="$w/win.img"; rm -f "${w:?}/win.img" "${w:?}/win.vars"; truncate -s 110G "$win"
C=$((33 * 2097152)); REC=228589568
sfdisk -q "$win" <<P
label: gpt
start=2048, size=204800, type=C12A7328-F81F-11D2-BA4B-00A0C93EC93B, name="EFI system partition"
start=206848, size=32768, type=E3C9E316-0B5C-4DB8-817D-F92DF00215AE, name="Microsoft reserved partition"
start=239616, size=$C, type=EBD0A0A2-B9E5-4433-87C0-68B6B72699C7, name="Basic data partition"
start=$REC, size=1048576, type=DE94BBA4-06D1-4D40-A16A-BFD50179D6AC, name="Recovery", attrs="RequiredPartition"
P
truncate -s 100M "$w/winesp"; mkfs.vfat -F 32 "$w/winesp" >/dev/null; mmd -i "$w/winesp" ::/EFI ::/EFI/Microsoft ::/EFI/Microsoft/Boot
head -c 200000 /dev/urandom > "$w/bootmgfw.efi"; mcopy -i "$w/winesp" "$w/bootmgfw.efi" ::/EFI/Microsoft/Boot/
dd if="$w/winesp" of="$win" bs=512 seek=2048 conv=notrunc status=none
{ printf '\xeb\x52\x90NTFS    '; head -c 300000000 /dev/urandom; } | dd of="$win" bs=1M seek=$((239616 / 2048)) conv=notrunc iflag=fullblock status=none
head -c 300000000 /dev/urandom | dd of="$win" bs=1M seek=$((REC / 2048)) conv=notrunc iflag=fullblock status=none
# Windows' last sectors too, right where the free space starts
dd if=/dev/urandom of="$win" bs=512 seek=$((239616 + C - 64)) count=64 conv=notrunc status=none
marks() { # everything that's Windows': sector 0, its rows in the partition table, and every byte of its partitions
  dd if="$win" bs=512 count=1 status=none | sha256sum
  dd if="$win" bs=128 skip=8 count=4 status=none | sha256sum
  sfdisk -d "$win" | grep -E '^label-id|win.img[1-4] '
  local sn; for sn in 2048:204800 206848:32768 239616:$C $REC:1048576; do
    dd if="$win" bs=1M iflag=skip_bytes,count_bytes skip=$((${sn%:*} * 512)) count=$((${sn#*:} * 512)) status=none | sha256sum; done
}
marks > "$w/win.before"
steps beside < <(echo 'hearth-install disks; hearth-install run < /run/test/plan.json || exit 1')
plan beside /dev/vdc "|TARGET|$((110 * 1024 * 1024 * 2))" > "$w/beside.d/plan.json"
pack beside
# shellcheck disable=SC2046
VARS="$w/win.vars" "$here/run-disk.sh" "$w/usb.img" "$w/beside" "" $(target "$win" "$w/beside.steps") || fail "installing next to Windows"
has beside '"name":"Windows"'
marks > "$w/win.after"
diff "$w/win.before" "$w/win.after" || fail "Windows' part of the disk changed"
sfdisk --verify "$win" | grep -q 'No errors' || fail "the partition table next to Windows"
steps beside-start < <(echo '[ -d /home/sam ] || exit 1; echo STARTED-BESIDE-WINDOWS')
VARS="$w/win.vars" "$here/run-disk.sh" "$win" "$w/beside-start" "$w/beside-start.steps" || fail "starting next to Windows"
has beside-start STARTED-BESIDE-WINDOWS
marks > "$w/win.after"; diff "$w/win.before" "$w/win.after" || fail "Windows' part of the disk changed by starting Hearth"

# ---- the start menu: a key held while it starts; Windows is in it; the last choice (Up from the top) turns off
: > "$w/menu"
( for _ in $(seq 150); do printf ' '; sleep 0.2; grep -aq 'what should start' "$w/menu" && break; done; sleep 2; printf '\033[A'; sleep 1; printf '\r'; sleep 20 ) \
  | VARS="$w/win.vars" "$here/run-disk.sh" "$win" "$w/menu" || true
has menu 'what should start'; has menu 'as it was before the last update'; has menu 'safe graphics'; has menu 'Windows'
has menu 'picked: Turn off'; hasnt menu 'starting slot'
rm -f "${w:?}/pc.img" "${w:?}/win.img" "${w:?}/usb.img" "${w:?}"/*.steps
echo "installed on an empty disk and started without the stick (files, settings and the PC's number kept across starts); with the time zone that was picked; on built-in storage, with firmware that keeps no start-up list; next to Windows with its partitions byte for byte the same; the wrong drive and its own drive refused; the start menu lists Windows"

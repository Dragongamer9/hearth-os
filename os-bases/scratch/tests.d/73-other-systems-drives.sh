#!/usr/bin/env bash
# The PC's own drives are never written to while Hearth is tried from the USB stick, and an installed Hearth never writes to one that
# another system is asleep on or didn't close. A virtual PC's two drives hold an asleep Windows (hiberfil.sys), its D:, a Linux with an
# ext4 journal and one with a Btrfs log to play back, a start-up partition, swap with a hibernation image, LVM, RAID and bcache:
# every byte of both, of an outside USB drive, one that shows up late and one with another Hearth on it, and the PC's own settings (UEFI
# variables), are compared before and after starting, signing up, reading everything, opening and closing by hand, Files, two
# sleeps, plugging in, turning off, safe graphics, the power cut, a kernel crash, and a drive that can't be locked. Then installing on a third drive unlocks only that one.
#   73-other-systems-drives.sh OUT
set -euo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"; from="$PWD"
sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends ntfs-3g btrfs-progs exfatprogs lvm2 mdadm bcache-tools dosfstools python3-virt-firmware tesseract-ocr netpbm >/dev/null
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1; do
  sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
sudo modprobe vgem 2>/dev/null || true; sudo udevadm settle 2>/dev/null || true; sudo chmod 666 /dev/dri/* 2>/dev/null || true
w="${out:?}/own-drives"; [ ! -e "$w" ] || { echo "WRONG: $w is there already"; exit 1; }
at="$w/at"; mkdir -p "$at"
wrong() { echo "WRONG: $*"; exit 1; }
trap 'sudo umount "$at" 2>/dev/null || true' EXIT

# ---- each partition by itself, first
fill() { echo "Hello from $1" | sudo tee "$at/hello.txt" >/dev/null; sudo mkdir -p "$at/Photos"; head -c 3000000 /dev/urandom | sudo tee "$at/Photos/one.jpg" >/dev/null; }
truncate -s 100M "$w/esp"; mkfs.vfat -F 32 -n WINESP "$w/esp" >/dev/null
mmd -i "$w/esp" ::/EFI ::/EFI/Microsoft ::/EFI/Microsoft/Boot; head -c 200000 /dev/urandom > "$w/f"; mcopy -i "$w/esp" "$w/f" ::/EFI/Microsoft/Boot/bootmgfw.efi
truncate -s 500M "$w/windows"; mkfs.ntfs -F -Q -q -L Windows "$w/windows" >/dev/null 2>&1
sudo ntfs-3g "$w/windows" "$at"; fill Windows; sudo mkdir -p "$at/Windows/System32"; { printf 'HIBR'; head -c 2000000 /dev/urandom; } | sudo tee "$at/hiberfil.sys" >/dev/null; sudo umount "$at"
truncate -s 300M "$w/dee"; mkfs.ntfs -F -Q -q -L Dee "$w/dee" >/dev/null 2>&1; sudo ntfs-3g "$w/dee" "$at"; fill "D:"; sudo umount "$at"
truncate -s 300M "$w/games"; mkfs.ext4 -q -L GAMES "$w/games"; sudo mount -o loop "$w/games" "$at"; fill games; sudo umount "$at"
truncate -s 200M "$w/shared"; mkfs.exfat -q -L SHARED "$w/shared" >/dev/null; sudo mount -t exfat -o loop "$w/shared" "$at"; fill shared; sudo umount "$at"
# Two that were in use when their system went to sleep: copied while they're open, with something in the journal.
truncate -s 300M "$w/l"; mkfs.ext4 -q -L LINUX "$w/l"; sudo mount -o loop "$w/l" "$at"; fill Linux; sudo mkdir -p "$at/etc"; echo 'NAME="Another Linux"' | sudo tee "$at/etc/os-release" >/dev/null
sync -f "$at"; echo later | sudo dd of="$at/later.txt" conv=fsync status=none; sudo cp --sparse=always "$w/l" "$w/linux"; sudo umount "$at"
truncate -s 300M "$w/b"; mkfs.btrfs -q -L BTRFS "$w/b"; sudo mount -o loop "$w/b" "$at"; fill Btrfs; sync -f "$at"; echo later | sudo dd of="$at/later.txt" conv=fsync status=none
sudo cp --sparse=always "$w/b" "$w/btrfs"; sudo umount "$at"; sudo chown "$(id -u)" "$w/linux" "$w/btrfs"
python3 - "$w" <<'PY'
import sys
w = sys.argv[1]
at = lambda f, a, n: (lambda h: (h.seek(a), int.from_bytes(h.read(n), 'little'))[1])(open(f'{w}/{f}', 'rb'))
assert at('linux', 1024 + 0x60, 4) & 4, "the ext4 has no journal to play back"
assert at('btrfs', 0x10060, 8), "the Btrfs has no log to play back"
PY
truncate -s 100M "$w/swap"; mkswap -L PCSWAP "$w/swap" >/dev/null; printf 'S1SUSPEND\0' | dd of="$w/swap" bs=1 seek=4086 conv=notrunc status=none; head -c 5000000 /dev/urandom | dd of="$w/swap" bs=1M seek=2 conv=notrunc status=none
truncate -s 64M "$w/lvm" "$w/raid1" "$w/raid2" "$w/bcache"
on() { local d; d="$(sudo losetup -f --show "$1")"; shift; sudo "$@" "$d" >/dev/null 2>"$w/err" || { cat "$w/err"; sudo losetup -d "$d"; wrong "$*"; }; sudo losetup -d "$d"; }
on "$w/lvm" pvcreate -ff -y; on "$w/bcache" make-bcache -B
r1="$(sudo losetup -f --show "$w/raid1")"; r2="$(sudo losetup -f --show "$w/raid2")"
sudo mdadm --create /dev/md/pcraid --run --level=1 --raid-devices=2 --metadata=1.2 "$r1" "$r2" >"$w/err" 2>&1 || { cat "$w/err"; wrong "the RAID couldn't be made"; }
sudo mdadm --wait /dev/md/pcraid 2>/dev/null || true; sudo mdadm --stop /dev/md/pcraid >/dev/null 2>&1; sudo losetup -d "$r1" "$r2"

# ---- the two drives
W=EBD0A0A2-B9E5-4433-87C0-68B6B72699C7; L=0FC63DAF-8483-4772-8E79-3D69D8477DE4
# (Two Windows drives can have the same number: one that was copied from another.)
dd if="$w/windows" of="$w/dee" bs=1 skip=72 seek=72 count=8 conv=notrunc status=none
drive() { # IMAGE, then FILE:TYPE of each partition
  local img="$1" p s=2048 n; shift; echo "label: gpt" > "$w/table"
  for p in "$@"; do n=$(($(stat -c %s "$w/${p%:*}") / 512)); echo "start=$s, size=$n, type=${p#*:}" >> "$w/table"; s=$((s + n)); done
  truncate -s $(((s + 4096) * 512)) "$img"; [ -z "${BIG:-}" ] || truncate -s 9G "$img"; sfdisk -q "$img" < "$w/table"; s=2048
  for p in "$@"; do dd if="$w/${p%:*}" of="$img" bs=1M seek=$((s / 2048)) conv=notrunc,sparse status=none; s=$((s + $(stat -c %s "$w/${p%:*}") / 512)); done
}
truncate -s 16M "$w/msr"
# (9 GB each: the installer doesn't list smaller ones)
BIG=1 drive "$w/nvme.img" esp:C12A7328-F81F-11D2-BA4B-00A0C93EC93B msr:E3C9E316-0B5C-4DB8-817D-F92DF00215AE windows:$W btrfs:$L linux:$L swap:0657FD6D-A4AB-43C4-84E5-0933C84B4F4F lvm:E6D6D379-F507-44C2-A23C-238F2A3DF928 raid1:A19D880F-05FC-4D3B-A006-743F0F84911E bcache:$L
BIG=1 drive "$w/sata.img" dee:$W games:$L shared:$W raid2:A19D880F-05FC-4D3B-A006-743F0F84911E
sums() { sha256sum "$w"/{nvme,sata,outside,hearth,hot}.img; }
same() { sums > "$w/after"; diff "$w/before" "$w/after" || wrong "$1: the PC's own drives CHANGED"; echo "$1: every byte of the PC's own drives is what it was"; }
# An outside USB drive, an NVMe drive that shows up late, and a drive with another Hearth from scratch on it, whose power was cut.
one() { truncate -s 200M "$w/$1.img"; mkfs.ext4 -q -L "$2" "$w/$1.img"; sudo mount -o loop "$w/$1.img" "$at"; fill "$2"; sudo umount "$at"; }
one outside OUTSIDE; one hot HOT
truncate -s 100M "$w/hesp" "$w/hd"; mkfs.vfat -F 32 "$w/hesp" >/dev/null; mmd -i "$w/hesp" ::/hearth ::/EFI; printf 'good=a\n' > "$w/state"; mcopy -i "$w/hesp" "$w/state" ::/hearth/state; : > "$w/grow"; mcopy -i "$w/hesp" "$w/grow" ::/hearth/grow
mkfs.ext4 -q -L HEARTH-DATA "$w/hd"; sudo mount -o loop "$w/hd" "$at"; fill "another Hearth"; echo x | sudo tee "$at/other-hearth" >/dev/null; sync -f "$at"; echo y | sudo dd of="$at/later" conv=fsync status=none; sudo cp --sparse=always "$w/hd" "$w/hdata"; sudo umount "$at"; sudo chown "$(id -u)" "$w/hdata"
drive "$w/hearth.img" hesp:C12A7328-F81F-11D2-BA4B-00A0C93EC93B hdata:$L; sfdisk -q --part-label "$w/hearth.img" 1 HEARTH-ESP; sfdisk -q --part-label "$w/hearth.img" 2 HEARTH-DATA
sums > "$w/before"; cp --sparse=always "$w/nvme.img" "$w/nvme-before.img"
variables() { # the PC's settings, one a line (MTC is the firmware's own count of its starts)
  virt-fw-vars --input "$1" --output-json "$w/v.json" >/dev/null 2>&1; python3 - "$w/v.json" <<'PY'
import json, sys
v = sorted((x['name'], x['guid'], x['attr'], x['data']) for x in json.load(open(sys.argv[1]))['variables'] if x['name'] != 'MTC')
assert any(n == 'BootOrder' for n, *_ in v), 'no start-up list read'
print('\n'.join(map(str, v)))
PY
}

cd "$w"; fail=0
mksquashfs "$out/root" system.sqfs -all-root -comp zstd -Xcompression-level 3 -noappend -quiet -wildcards -e 'usr/share/hearth/proton/GE-*' 'usr/share/hearth/layers/*'
SYSTEM="$w/system.sqfs" HEARTH_REAL=1 DATA_MIB=2048 "$here/disk.sh" "$out" stick.img 'good=a' empty 'console=ttyS0 hearth.test.shell=ttyS1'
cp /usr/share/OVMF/OVMF_VARS_4M.fd vars.fd
timeout 1500 python3 "$here/session/own_drives.py" stick stick.img nvme.img sata.img vars.fd || fail=1
same "tried from the USB stick"
variables vars.fd.before > vars.1; variables vars.fd > vars.2; diff vars.1 vars.2 || wrong "the PC's settings (UEFI variables) CHANGED"
echo "the PC's $(wc -l < vars.1) settings (UEFI variables) are what they were"
# Two of the firmware's own notes hold a number that's new each time it writes them: the network's number for this PC has the time in it
# (DHCPv6's DUID-LLT, bytes 6 to 9 of ClientId), and its address settings a random number and a checksum over it (the first 6 bytes of the
# one named after the network card). Between two PCs those bytes, and nothing else, are left out.
without_time() { python3 -c '
import ast, sys
for l in sys.stdin:
    n, g, a, d = ast.literal_eval(l)
    if n == "ClientId" and d.startswith("0e0000010001"): d = d[:12] + "TIME" + d[20:]
    if n == "525400123456": d = "NUMBER" + d[12:]
    print((n, g, a, d))'; }
more() { # MODE WHAT [SETTINGS EXPECTED]: another start from the stick, and nothing changed by it either
  local v="${3:-vars.fd}" like=cat; [ -z "${4:-}" ] || like=without_time; variables "${4:-$v}" | $like > vars.0
  timeout 900 python3 "$here/session/own_drives.py" "$1" stick.img nvme.img sata.img "$v" || fail=1
  same "$2"; variables "$v" | $like > vars.3; diff vars.0 vars.3 || wrong "$2: the PC's settings (UEFI variables) CHANGED"
}
# Safe graphics are tried on a PC with an ordinary screen, and firmware writes down which screen a PC has. So the very same PC starts first
# with no Hearth in it at all (the firmware makers' shell, which turns it off): what that leaves is what Hearth's start has to leave too.
sudo apt-get install -y -qq efi-shell-x64 >/dev/null; shell="$(dpkg -L efi-shell-x64 | grep -iE 'shell.*x64.*\.efi$|shellx64\.efi$' | head -1)"; [ -s "$shell" ] || wrong "there's no shell to compare with"
cp --sparse=always stick.img shell.img; mcopy -o -i shell.img@@1M "$shell" ::/EFI/BOOT/BOOTX64.EFI; printf 'reset -s\r\n' > startup.nsh; mcopy -o -i shell.img@@1M startup.nsh ::/startup.nsh
cp vars.fd control.fd; cp vars.fd plain.fd
timeout 300 python3 "$here/session/own_drives.py" control shell.img nvme.img sata.img control.fd || fail=1
variables control.fd > vars.0; echo "what the firmware itself writes when only the screen changes, with no Hearth there:"; diff vars.1 vars.0 | cut -c1-60 || true
! cmp -s vars.1 vars.0 || wrong "the firmware by itself writes nothing: then what safe graphics changed is Hearth's"
more safe "tried with safe graphics" plain.fd control.fd
more crash "the power cut, and a kernel crash"
mcopy -n -i stick.img@@1M ::/hearth/a/cmdline line.was; echo "$(tr -d '\0\n' < line.was) hearth.test.lockfails=1" > line.new; mcopy -o -i stick.img@@1M line.new ::/hearth/a/cmdline
more stopped "a drive that can't be locked" plain.fd
# Would it be noticed if the crash's switch went missing? Without it a crash has to show in the variables.
sed 's/ pstore.backend=none//; s/ efi_pstore.pstore_disable=1//' line.was > line.new; ! grep -q pstore line.new && ! cmp -s line.new line.was || wrong "the stick's start line has no switch for that"
mcopy -o -i stick.img@@1M line.new ::/hearth/a/cmdline; cp vars.fd vars.kept
timeout 900 python3 "$here/session/own_drives.py" crash stick.img nvme.img sata.img vars.kept || fail=1
variables vars.kept > vars.3; ! cmp -s vars.1 vars.3 || wrong "without its switch a crash left nothing in the UEFI variables: this test can't tell"
echo "without the switch a crash does show in the UEFI variables"
mcopy -o -i stick.img@@1M line.was ::/hearth/a/cmdline

truncate -s 40G target.img
timeout 1500 python3 "$here/session/own_drives.py" install stick.img nvme.img sata.img vars.fd target.img || fail=1
same "installed on another drive"

truncate -s 4G data.img
printf 'label: gpt\nstart=2048, size=8384512, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, name="HEARTH-DATA"\n' | sfdisk -q data.img; mkfs.ext4 -q -F -L HEARTH-DATA -E offset=1048576 data.img 1048064k
timeout 1200 python3 "$here/session/own_drives.py" installed "$out" data.img nvme.img sata.img || fail=1
cmp nvme.img nvme-before.img || wrong "installed: the drive Windows and Linux are asleep on CHANGED"
echo "installed: every byte of the drive that others are asleep on is what it was"
cp hearth-scratch-own-*.png "$from/" 2>/dev/null || true
[ $fail = 0 ] || exit 1
echo "from the stick nothing on the PC's own drives or in its settings changes, not a byte; installing unlocks only the drive that was picked; an installed Hearth leaves drives alone that others are asleep on"

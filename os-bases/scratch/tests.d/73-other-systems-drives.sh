#!/usr/bin/env bash
# The PC's own drives are never written to while Hearth is tried from the USB stick, and an installed Hearth never writes to one that
# another system is asleep on or didn't close. A virtual PC's two drives hold an asleep Windows (hiberfil.sys), its D:, a Linux with an
# ext4 journal and one with a Btrfs log to play back, a start-up partition, swap with a hibernation image, LVM, RAID and bcache:
# every byte of both, of an outside USB drive, one that shows up late and one with another Hearth on it, and the PC's own settings (UEFI
# variables), are compared before and after starting, signing up, reading everything, opening and closing by hand, Files, two
# sleeps, plugging in, turning off, safe graphics, the power cut, a kernel crash, and a drive that can't be locked. Then installing on a third drive unlocks only that one.
# Each part starts from fresh copies of the drives, the stick and the PC's settings, and all of them are run and reported, whatever the
# others said.
#   73-other-systems-drives.sh OUT      (PARTS="try safe": only these; all: try safe stopped cut crash noswitch install installed)
#   STICK_IMG=FILE: a finished USB image instead of one made here (it's used up): only the test's own words are added to its start line.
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
red() { echo "WRONG: $*"; fail=1; }
same() { sums > "$w/after"; if diff "$w/before" "$w/after"; then echo "$1: every byte of the PC's own drives is what it was"; else red "$1: the PC's own drives CHANGED"; fi; }
# An outside USB drive, an NVMe drive that shows up late, and a drive with another Hearth from scratch on it, whose power was cut.
one() { truncate -s 200M "$w/$1.img"; mkfs.ext4 -q -L "$2" "$w/$1.img"; sudo mount -o loop "$w/$1.img" "$at"; fill "$2"; sudo umount "$at"; }
one outside OUTSIDE; one hot HOT
truncate -s 100M "$w/hesp" "$w/hd"; mkfs.vfat -F 32 "$w/hesp" >/dev/null; mmd -i "$w/hesp" ::/hearth ::/EFI; printf 'good=a\n' > "$w/state"; mcopy -i "$w/hesp" "$w/state" ::/hearth/state; : > "$w/grow"; mcopy -i "$w/hesp" "$w/grow" ::/hearth/grow
mkfs.ext4 -q -L HEARTH-DATA "$w/hd"; sudo mount -o loop "$w/hd" "$at"; fill "another Hearth"; echo x | sudo tee "$at/other-hearth" >/dev/null; sync -f "$at"; echo y | sudo dd of="$at/later" conv=fsync status=none; sudo cp --sparse=always "$w/hd" "$w/hdata"; sudo umount "$at"; sudo chown "$(id -u)" "$w/hdata"
drive "$w/hearth.img" hesp:C12A7328-F81F-11D2-BA4B-00A0C93EC93B hdata:$L; sfdisk -q --part-label "$w/hearth.img" 1 HEARTH-ESP; sfdisk -q --part-label "$w/hearth.img" 2 HEARTH-DATA
sums > "$w/before"; mkdir "$w/kept"; mv "$w"/{nvme,sata,outside,hearth,hot}.img "$w/kept/"
variables() { # the PC's settings, one a line (MTC is the firmware's own count of its starts)
  virt-fw-vars --input "$1" --output-json "$w/v.json" >/dev/null 2>&1; python3 - "$w/v.json" <<'PY'
import json, sys
v = sorted((x['name'], x['guid'], x['attr'], x['data']) for x in json.load(open(sys.argv[1]))['variables'] if x['name'] != 'MTC')
assert any(n == 'BootOrder' for n, *_ in v), 'no start-up list read'
print('\n'.join(map(str, v)))
PY
}

cd "$w"; fail=0; done_=()
if [ -n "${STICK_IMG:-}" ]; then
  mv "$STICK_IMG" kept/stick.img; truncate -s +4G kept/stick.img     # (a stick is bigger than the image: its data partition fills it at the first start)
  mcopy -n -i kept/stick.img@@1M ::/hearth/a/cmdline line.was
  echo "$(tr -d '\0\n' < line.was) console=ttyS0 hearth.test.shell=ttyS1" > line.new; mcopy -o -i kept/stick.img@@1M line.new ::/hearth/a/cmdline; rm line.was
else
mksquashfs "$out/root" system.sqfs -all-root -comp zstd -Xcompression-level 3 -noappend -quiet -wildcards -e 'usr/share/hearth/proton/GE-*' 'usr/share/hearth/layers/*'
SYSTEM="$w/system.sqfs" HEARTH_REAL=1 DATA_MIB=2048 "$here/disk.sh" "$out" kept/stick.img 'good=a' empty 'console=ttyS0 hearth.test.shell=ttyS1 hearth.desktop=before'
fi
fresh() { local f; for f in "$w"/kept/*.img; do cp --sparse=always "$f" "$w/$(basename "$f")"; done; }
use() { local how="$1" stick="$2" v="$3"; shift 3; timeout 1500 python3 "$here/session/own_drives.py" "$how" "$stick" nvme.img sata.img "$v" "$@" || red "$how: see above"; }
line() { # changes the stick's start line: WORDS-TO-TAKE-OUT(sed) MORE
  mcopy -n -i stick.img@@1M ::/hearth/a/cmdline line.was; echo "$(tr -d '\0\n' < line.was | sed "$1") $2" > line.new; ! cmp -s line.was line.new || wrong "the start line didn't change"
  mcopy -o -i stick.img@@1M line.new ::/hearth/a/cmdline; rm line.was
}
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
settings() { # WHAT BEFORE AFTER [FILTER]: the PC's own settings are the same
  variables "$2" | ${4:-cat} > v.before; variables "$3" | ${4:-cat} > v.after; [ -s v.before ] || wrong "no settings were read"
  if diff v.before v.after; then echo "$1: the PC's $(wc -l < v.before) settings (UEFI variables) are what they were"; else red "$1: the PC's settings (UEFI variables) CHANGED"; fi
}

# A PC whose firmware has written down what it found in it, before anything is compared: once to the stick's menu, and off.
fresh; cp /usr/share/OVMF/OVMF_VARS_4M.fd kept/settled.fd; use settle stick.img kept/settled.fd
# Some parts are tried on a PC with an ordinary screen, and firmware writes down which screen a PC has. So the very same PC starts first with
# no Hearth in it at all (the firmware makers' shell, which turns it off): what that leaves is what Hearth's start has to leave too.
sudo apt-get install -y -qq efi-shell-x64 >/dev/null; shell="$(dpkg -L efi-shell-x64 | grep -iE 'shellx64\.efi$' | head -1)"; [ -s "$shell" ] || wrong "there's no shell to compare with"
cp --sparse=always kept/stick.img shell.img; mcopy -o -i shell.img@@1M "$shell" ::/EFI/BOOT/BOOTX64.EFI; printf 'reset -s\r\n' > startup.nsh; mcopy -o -i shell.img@@1M startup.nsh ::/startup.nsh
cp kept/settled.fd kept/plain.fd; use control shell.img kept/plain.fd; rm -f shell.img
variables kept/settled.fd > v.before; variables kept/plain.fd > v.after; echo "what the firmware itself writes when only the screen changes, with no Hearth there:"; diff v.before v.after | cut -c1-60 || true
! cmp -s v.before v.after || wrong "the firmware by itself writes nothing: then what these parts change is Hearth's"

part_try() { cp kept/settled.fd vars.fd; use stick stick.img vars.fd; same "tried from the USB stick"; settings "tried from the USB stick" kept/settled.fd vars.fd; }
part_safe() { cp kept/settled.fd vars.fd; use safe stick.img vars.fd; same "tried with safe graphics"; settings "tried with safe graphics" kept/plain.fd vars.fd without_time; }
part_stopped() { cp kept/settled.fd vars.fd; line '' hearth.test.lockfails=1; use stopped stick.img vars.fd; same "a drive that can't be locked"; settings "a drive that can't be locked" kept/plain.fd vars.fd without_time; }
part_cut() { cp kept/settled.fd vars.fd; use cut stick.img vars.fd; same "the power cut"; settings "the power cut" kept/settled.fd vars.fd; }
part_crash() { cp kept/settled.fd vars.fd; use crash stick.img vars.fd; same "a kernel crash"; settings "a kernel crash" kept/settled.fd vars.fd; }
# Would it be noticed if the crash's switch went missing? Without it a crash has to show in the variables.
part_noswitch() {
  cp kept/settled.fd vars.fd; line 's/ pstore.backend=none//; s/ efi_pstore.pstore_disable=1//' ''; ! grep -q pstore line.new || wrong "the switch is still on the line"
  use crash stick.img vars.fd; same "a kernel crash without its switch"; variables vars.fd > v.after; variables kept/settled.fd > v.before
  diff v.before v.after > v.diff || true; echo "the crash left $(grep -c '^> .*dump-type0' v.diff || true) notes in the UEFI variables"
  if grep -q '^> .*dump-type0' v.diff; then echo "without the switch a crash does show in the UEFI variables"; else red "without its switch a crash left nothing in the UEFI variables: this test can't tell"; fi
}
part_install() { cp kept/settled.fd vars.fd; rm -f target.img; truncate -s 40G target.img; use install stick.img vars.fd target.img; same "installed on another drive"; }
part_installed() {
  rm -f data.img; truncate -s 4G data.img
  printf 'label: gpt\nstart=2048, size=8384512, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, name="HEARTH-DATA"\n' | sfdisk -q data.img; mkfs.ext4 -q -F -L HEARTH-DATA -E offset=1048576 data.img 1048064k
  timeout 1200 python3 "$here/session/own_drives.py" installed "$out" data.img nvme.img sata.img || red "installed: see above"
  if cmp nvme.img kept/nvme.img; then echo "installed: every byte of the drive that others are asleep on is what it was"; else red "installed: the drive Windows and Linux are asleep on CHANGED"; fi
}
all=0
for p in ${PARTS:-try safe stopped cut crash noswitch install installed}; do
  echo "==== $p"; before_=$fail; fail=0; fresh; "part_$p"; done_+=("$p: $([ $fail = 0 ] && echo right || echo WRONG)"); [ $fail = 0 ] || all=1; fail=$before_
done
cp hearth-scratch-own-*.png "$from/" 2>/dev/null || true
echo "PARTS ${done_[*]}"
[ $all = 0 ] && [ $fail = 0 ] || { echo "WRONG in some parts: ${done_[*]}"; exit 1; }
echo "right in every part (${done_[*]}): from the stick nothing on the PC's own drives or in its settings changes, not a byte; installing unlocks only the drive that was picked; an installed Hearth leaves drives alone that others are asleep on"

#!/usr/bin/env bash
# Installing beside another system on every kind of drive a PC has: NVMe (also one with 4096-byte sectors), SATA, USB and built-in
# storage (eMMC). Everything of the other system's stays byte for byte what it was, also when the power goes in the middle, and the
# next try works; and every way it can't be done is refused with nothing changed.   75-install-drives.sh OUT
. "$(dirname "$0")/../install/vm.sh"
little_system
SYSTEM="$w/little.sqfs" "$here/disk.sh" "$out" "$w/usb.img" 'good=a' empty 'hearth.test.run=/dev/vdb loglevel=4'
# (the installer's own stick: every other drive in the PC is locked until one is picked, init/src/keep.rs)
: > "$w/yes"; mcopy -i "$w/usb.img@@1M" "$w/yes" ::/hearth/installer
GUID_ESP=C12A7328-F81F-11D2-BA4B-00A0C93EC93B; GUID_LINUX=0FC63DAF-8483-4772-8E79-3D69D8477DE4
plan() { # MODE: a plan for the drive the steps find
  printf '{"mode":"%s","disk":"","id":"","user":{"name":"sam","full":"Sam Smith","password":"correct horse"},"hostname":"sams-pc","timezone":"America/Chicago","keyboard":{"layout":"us"},"signin":"start","look":{},"kargs":["console=ttyS0","hearth.test=1","hearth.test.run=/dev/vdb"]}\n' "$1"
}
print_of() { tar -S --mtime=@0 --owner=0 --group=0 --numeric-owner -cf - -C "$(dirname "$1")" "$(basename "$1")" | sha256sum; }        # (only what's written: most of these disks is empty)

# ---- another Linux on the drive: its EFI partition with its own start program, /boot, its system, room, swap, and a little room at the end
other_linux() { # IMAGE SECTOR GIB
  local img="$1" ss="$2" gib="$3" m=$((1048576 / $2)); rm -f "$img"; truncate -s "${gib}G" "$img"
  rm -f "$w/p.esp" "$w/p.boot" "$w/p.root"; truncate -s 300M "$w/p.esp"; mkfs.vfat -S "$ss" -F 32 -n UBUNTU "$w/p.esp" >/dev/null
  if [ "$ss" = 512 ]; then
    head -c 900000 /dev/urandom > "$w/shimx64.efi"; mmd -i "$w/p.esp" ::/EFI ::/EFI/ubuntu ::/EFI/BOOT; mcopy -i "$w/p.esp" "$w/shimx64.efi" ::/EFI/ubuntu/; mcopy -i "$w/p.esp" "$w/shimx64.efi" ::/EFI/BOOT/BOOTX64.EFI
  fi
  rm -rf "$w/r"; mkdir -p "$w/r/home/pat" "$w/r/etc"; echo 'NAME="Ubuntu"' > "$w/r/etc/os-release"; head -c 200000000 /dev/urandom > "$w/r/home/pat/film.mkv"
  truncate -s 1G "$w/p.boot"; mkfs.ext4 -q "$w/p.boot"; truncate -s 20G "$w/p.root"; mkfs.ext4 -q -d "$w/r" "$w/p.root"
  local name kind mib file at=$m n=0 rows="label: gpt"$'\n'; starts=(); sizes=()
  # (name, kind, MiB, a file or nothing); "room" is left free
  while read -r name kind mib file; do
    if [ "$name" != room ]; then
      n=$((n + 1)); rows+="start=$at, size=$((mib * m)), type=$kind, name=\"$name\""$'\n'; starts+=("$((at * ss))"); sizes+=("$((mib * 1048576))")
      if [ -n "$file" ]; then dd if="$file" of="$img" bs=1M seek=$((at / m)) conv=notrunc,sparse status=none; else head -c 5000000 /dev/urandom | dd of="$img" bs=1M seek=$((at / m)) conv=notrunc status=none; fi
    fi
    at=$((at + mib * m))
  done <<P
EFI $GUID_ESP 300 $w/p.esp
boot $GUID_LINUX 1024 $w/p.boot
root $GUID_LINUX 20480 $w/p.root
room - $(((gib - 28) * 1024))
swap 0657FD6D-A4AB-43C4-84E5-0933C84B4F4F 2048
P
  # (the last sectors of what's right before the room, and the first of what's right after it)
  head -c 65536 /dev/urandom | dd of="$img" bs=65536 seek=$(((starts[2] + sizes[2]) / 65536 - 1)) conv=notrunc status=none
  if [ "$ss" = 512 ]; then sfdisk -q "$img" <<<"$rows"; else
    # sfdisk only knows a file as 512-byte sectors; through a loop device it's a drive with bigger ones
    local l; l="$(sudo losetup --find --show --sector-size "$ss" "$img")"; sudo sfdisk -q "$l" <<<"$rows"; sudo losetup -d "$l"
  fi
}
theirs() { # IMAGE SECTOR: sector 0, their rows of the table, every byte of their partitions
  dd if="$1" bs=512 count=1 status=none | sha256sum; dd if="$1" bs=128 skip=$((2 * $2 / 128)) count=${#starts[@]} status=none | sha256sum
  local i; for i in "${!starts[@]}"; do dd if="$1" bs=1M iflag=skip_bytes,count_bytes skip="${starts[$i]}" count="${sizes[$i]}" status=none | sha256sum; done
}
drive() { # KIND IMAGE: QEMU's words for a drive of that kind
  case "$1" in
    nvme) echo "-drive file=$2,format=raw,if=none,id=t -device nvme,drive=t,serial=TARGET" ;;
    nvme4k) echo "-drive file=$2,format=raw,if=none,id=t -device nvme,serial=TARGET,id=n -device nvme-ns,drive=t,bus=n,logical_block_size=4096,physical_block_size=4096" ;;
    sata) echo "-drive file=$2,format=raw,if=none,id=t -device ich9-ahci,id=ahci -device ide-hd,drive=t,bus=ahci.0,serial=TARGET,model=PRETEND-SATA" ;;
    usb) echo "-drive file=$2,format=raw,if=none,id=t -device qemu-xhci -device usb-storage,drive=t" ;;
    emmc) echo "-device sdhci-pci -drive file=$2,format=raw,if=none,id=t -device sd-card,drive=t" ;;
  esac
}
# What a person does: the drives are looked at, the one that isn't a virtual one is picked (its id, as shown), and it's installed.
find_it='for _ in $(seq 60); do [ -n "$(echo /dev/nvme?n? /dev/sd? /dev/mmcblk? | tr " " "\n" | grep -v "[?]")" ] && break; sleep 0.5; done; sleep 1.5 # (a USB drive takes a moment)
hearth-install disks > /run/disks.json; cat /run/disks.json; dev="$(jq -r ".disks[] | select(.live != true and (.dev | test(\"/vd\") | not)) | .dev" /run/disks.json)"; id="$(jq -r --arg d "$dev" ".disks[] | select(.dev == \$d) | .id" /run/disks.json)"; [ -n "$dev" ] || exit 1; jq -c --arg d "$dev" --arg id "$id" ".disk = \$d | .id = \$id" /run/test/plan.json > /run/plan.json; echo "THE-DRIVE: $dev $id"'
steps put < <(echo "$find_it"; cat <<'S'
jq -c '.disks[] | select(.live != true)' /run/disks.json | grep -q '"name":"Linux"' || exit 1
hearth-install run < /run/plan.json || exit 1
S
)
plan beside > "$w/put.d/plan.json"; pack put
steps started < <(echo '[ -d /home/sam ] && [ "$(cat /proc/sys/kernel/hostname)" = sams-pc ] || exit 1; echo "STARTED-FROM: $(cat /run/hearth/disk)"; hearth-update status')
done_=""
for kind in nvme sata usb nvme4k emmc; do
  img="$w/d.img"; ss=512; gib=64; [ $kind = nvme4k ] && ss=4096
  other_linux "$img" $ss $gib; theirs "$img" $ss > "$w/before"; rm -f "$w/d.vars"
  if [ $kind = nvme ]; then     # the power goes while it's copying; then again from the beginning
    : > "$w/half"; VARS="$w/d.vars" "$here/run-disk.sh" "$w/usb.img" "$w/half" "$w/put.steps" $(drive $kind "$img") & run=$!
    for _ in $(seq 2400); do grep -aq 'Copying the spare Hearth OS' "$w/half" && break; sleep 0.05; done; grep -aq 'Copying the spare Hearth OS' "$w/half" || fail "the install never got to copying"
    p=$(pgrep -f "qemu-system-x86_64.*file=$img") || fail "couldn't find the virtual PC to cut its power"
    # shellcheck disable=SC2086
    kill -9 $p; wait $run || true; for q in $p; do for _ in $(seq 400); do [ -e "/proc/$q" ] || break; sleep 0.05; done; done
    theirs "$img" $ss > "$w/after"; diff "$w/before" "$w/after" || fail "the other Linux changed when the power went"
    sfdisk -d "$img" | grep -q HEARTH-UNFINISHED || fail "nothing of the half install is there: the power went too early or too late"
    ! sfdisk -d "$img" | grep -q 'HEARTH-DATA' || fail "a half install has a finished one's names"
  fi
  # shellcheck disable=SC2046
  SECONDS_MOST=1800 VARS="$w/d.vars" "$here/run-disk.sh" "$w/usb.img" "$w/put-$kind" "$w/put.steps" $(drive $kind "$img") || fail "installing beside another Linux ($kind)"
  has "put-$kind" 'THE-DRIVE: /dev/'
  theirs "$img" $ss > "$w/after"; diff "$w/before" "$w/after" || fail "something of the other Linux's changed ($kind)"
  if [ $ss = 512 ]; then
    sfdisk --verify "$img" | grep -q 'No errors' || fail "the partition table ($kind)"
    [ "$(sfdisk -d "$img" | grep -c 'name="HEARTH-')" = 4 ] && ! sfdisk -d "$img" | grep -q UNFINISHED || { sfdisk -d "$img"; fail "Hearth's partitions ($kind)"; }
  else l="$(sudo losetup --find --show --sector-size $ss "$img")"; sudo sfdisk --verify "$l" | grep -q 'No errors' || fail "the partition table ($kind)"; sudo losetup -d "$l"; fi
  if [ $kind != emmc ]; then    # (QEMU's firmware can't start from its pretend eMMC; 70-install.sh starts one another way)
    # started the way the PC's firmware does it, with nothing else in the PC: Hearth's own entry in its list
    # shellcheck disable=SC2046
    first="$(drive $kind "$img")"; ONLY="$first" VARS="$w/d.vars" "$here/run-disk.sh" "" "$w/start-$kind" "$w/started.steps" || fail "starting from it ($kind)"
    has "start-$kind" 'STARTED-FROM: '; theirs "$img" $ss > "$w/after"; diff "$w/before" "$w/after" || fail "starting Hearth changed something of the other Linux's ($kind)"
  fi
  done_+="$kind ($(said "put-$kind" | grep -aoE 'THE-DRIVE: [^ ]+' | tail -1 | cut -d' ' -f2)), "; echo "beside another Linux on: $kind"
done

# ---- refused, with nothing changed: no room, too little room, no partition table it knows, too small, another drive than was shown,
# two that look the same, nothing said about which, one that's in use
rm -f "$w"/r[0-9].img; other_linux "$w/r1.img" 512 40                                         # 12 GB of room
truncate -s 60G "$w/r2.img"; printf 'label: dos\nstart=2048, size=20000000, type=83\n' | sfdisk -q "$w/r2.img"; head -c 9000000 /dev/urandom | dd of="$w/r2.img" bs=1M seek=1 conv=notrunc status=none
truncate -s 20G "$w/r3.img"; head -c 9000000 /dev/urandom | dd of="$w/r3.img" bs=1M conv=notrunc status=none
for n in 4 5; do truncate -s 60G "$w/r$n.img"; echo "drive $n" | dd of="$w/r$n.img" conv=notrunc status=none; done     # the same model, no serial number, the same size
truncate -s 60G "$w/r6.img"; printf "label: gpt\nstart=2048, size=60000000, type=$GUID_LINUX\n" | sfdisk -q "$w/r6.img"; truncate -s 28G "$w/p6"; mkfs.ext4 -q -F "$w/p6"; dd if="$w/p6" of="$w/r6.img" bs=1M seek=1 conv=notrunc,sparse status=none; rm -f "$w/p6"
sfdisk --verify "$w/r6.img" | head -2
for n in 1 2 3 4 5 6; do print_of "$w/r$n.img"; done > "$w/before"
steps refuse < <(cat <<'S'
for _ in $(seq 40); do [ -b /dev/sdf ] && break; sleep 0.5; done; ls -la /dev/sd?
hearth-install disks > /run/disks.json; jq -c '.disks[] | {dev, id, size, free, beside, tooSmall, live}' /run/disks.json
id() { jq -r --arg d "$1" '.disks[] | select(.dev == $d) | .id' /run/disks.json; }
at() { for d in /sys/block/sd?; do [ "$(cat $d/device/model 2>/dev/null | tr -d ' ')" = "$1" ] && echo "/dev/$(basename $d)"; done; }
refused() { # WHAT MODE DRIVE ID WORDS
  jq -c --arg m "$2" --arg d "$3" --arg id "$4" '.mode = $m | .disk = $d | .id = $id' /run/test/plan.json | hearth-install run > /run/said && { cat /run/said; echo "NOT RIGHT: $1 went on"; exit 1; }
  cat /run/said; grep -qi -- "$5" /run/said && grep -qi 'nothing was changed\|too small' /run/said || { echo "NOT RIGHT: $1 isn't said well"; exit 1; }; echo "REFUSED: $1"
}
r1="$(at R1)"; r2="$(at R2)"; r3="$(at R3)"; r6="$(at R6)"; set -- $(at SAME); r4="$1"; r5="$2"; [ -n "$r1" ] && [ -n "$r2" ] && [ -n "$r3" ] && [ -n "$r5" ] && [ -n "$r6" ] || exit 1
refused 'too little room beside' beside $r1 "$(id $r1)" "there isn't room for Hearth"
refused 'beside, on an old kind of partition table' beside $r2 "$(id $r2)" "partitions can't be read"
refused 'a drive that is too small' whole $r3 "$(id $r3)" 'too small'
[ "$(id $r4)" != "$(id $r5)" ] || { echo "NOT RIGHT: two drives that look the same have the same name"; exit 1; }
refused 'the other one of two that look the same' whole $r5 "$(id $r4)" "isn't the one you picked"
refused 'a drive that was never picked' whole $r4 '' "isn't the one you picked"
mkdir -p /run/m; mount -o ro ${r6}1 /run/m || exit 1; exec 7< /run/m; refused 'a drive that is in use' whole $r6 "$(id $r6)" 'in use'; exec 7<&-; umount /run/m 2>/dev/null
echo ALL-REFUSED
S
)
plan whole > "$w/refuse.d/plan.json"; pack refuse
more=(-device virtio-scsi-pci,id=s); i=0; for n in 1 2 3 4 5 6; do name=R$n; who=r$n; if [ $n = 4 ] || [ $n = 5 ]; then name=SAME who=same; fi; more+=(-drive "file=$w/r$n.img,format=raw,if=none,id=r$n" -device "scsi-hd,drive=r$n,bus=s.0,scsi-id=$i,vendor=PRETEND,product=$name,device_id=$who"); i=$((i + 1)); done
"$here/run-disk.sh" "$w/usb.img" "$w/refuse" "$w/refuse.steps" "${more[@]}" || fail "refusing"
has refuse ALL-REFUSED
# (the one that was opened has a new "last opened" of its own: everything else is byte for byte the same)
for n in 1 2 3 4 5 6; do print_of "$w/r$n.img"; done > "$w/after"
diff <(head -5 "$w/before") <(head -5 "$w/after") || fail "a drive that was refused was written to"
sfdisk -d "$w/r6.img" | grep -q 'size= *60000000' || fail "the drive in use lost its partition"
rm -f "${w:?}"/*.img "${w:?}"/*.steps "${w:?}"/p.*; rm -rf "${w:?}/r"
echo "installed beside another Linux on ${done_}its partitions, start program and files byte for byte the same each time, also after the power went halfway (and the next try worked); refused with nothing changed: $(said refuse | grep -ac '^REFUSED: ') ways it can't be done"

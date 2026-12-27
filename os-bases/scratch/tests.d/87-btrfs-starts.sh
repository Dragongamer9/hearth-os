#!/usr/bin/env bash
# A PC installed with Btrfs for people's files (init/src/held.rs): installed by the real installer, started, the power gone in the middle of saving, and
# its partition damaged in the ways that happen. Every start ends with somebody's files there, or with a plain sentence and nothing lost.
#   87-btrfs-starts.sh OUT
BIG=1
. "$(dirname "$0")/../install/vm.sh"
sudo apt-get install -y -qq btrfs-progs >/dev/null 2>&1 || true
tiny_system
# ext4's repair says so on the screen whenever it's run, and by whom doesn't matter: on a Btrfs it never may be, damaged or not.
rm -rf "${w:?}/r"; unsquashfs -q -n -d "$w/r" "$w/tiny.sqfs" >/dev/null 2>&1 || true
e="$(readlink -f "$w/r/bin/e2fsck" | sed "s#^$w/r##")"; [ -x "$w/r$e" ] || fail "where is e2fsck?"
mv "$w/r$e" "$w/r$e.real"; printf '#!/bin/sh\necho "<2>E2FSCK-RAN $*" > /dev/kmsg\nexec %s.real "$@"\n' "$e" > "$w/r$e"; chmod 755 "$w/r$e"
mksquashfs "$w/r" "$w/sys.sqfs" -all-root -noappend -quiet -no-progress -comp zstd -Xcompression-level 3 >/dev/null || fail "a system that says when e2fsck runs"
quiet() { # NAME [the PC's drive: vdc beside a stick, whose own files are on an ext4]
  ! grep -aq "E2FSCK-RAN.*/dev/${2:-vda}" "$w/$1.txt" || fail "$1: ext4's repair was run on a Btrfs: $(grep -a E2FSCK-RAN "$w/$1.txt" | head -2)"; }
SYSTEM="$w/sys.sqfs" "$here/disk.sh" "$out" "$w/usb.img" 'good=a' empty 'hearth.stick=1 hearth.test.run=/dev/vdb loglevel=4' >/dev/null
pc="$w/bt.img"; rm -f "$pc" "$w"/bt*.vars "$w"/bt-*.txt; truncate -s 40G "$pc"
echo '{"mode":"whole","disk":"/dev/vdc","files":"btrfs","id":"|THEPC|83886080","user":{"name":"sam","full":"Sam","password":"correct horse"},"hostname":"sams-pc","timezone":"UTC","signin":"start","kargs":["console=ttyS0","hearth.test=1","hearth.test.run=/dev/vdb"]}' > "$w/plan.json"
steps bt-put "$w/plan.json" < <(echo 'hearth-install run < /run/test/plan.json')
SECONDS_MOST=1200 VARS="$w/bt-stick.vars" "$here/run-disk.sh" "$w/usb.img" "$w/bt-put" "" -drive "file=$w/bt-put.steps,format=raw,if=virtio,readonly=on" -drive "file=$pc,format=raw,if=none,id=t" -device virtio-blk-pci,drive=t,serial=THEPC,addr=0x1c || fail "installing"
start() { # NAME IMG [MORE...]: one start with NAME's steps
  local v="$w/$1.vars"; rm -f "$v"; SECONDS_MOST=600 VARS="$v" "$here/run-disk.sh" "$2" "$w/$1" "$w/$1.steps" "${@:3}"; }

# ---- the first start: what it is, and what's apart from people's files
steps bt-first < <(cat <<'S'
grep ' /data ' /proc/mounts; [ "$(awk '$2 == "/data" {print $3}' /proc/mounts)" = btrfs ] || exit 1
grep ' /data ' /proc/mounts | grep -q 'noatime.*compress=zstd:1' || exit 1
btrfs subvolume list /data > /run/l; cat /run/l
for d in home games apps programdata programdata/swap system home/sam/AppData/Local/Steam home/sam/AppData/Local/Temp; do grep -q " path $d\$" /run/l || { echo "not apart: $d"; exit 1; }; done
all="$(($(cat /sys/class/block/vda4/size) * 512))"; own="$(btrfs filesystem usage -b /data | awk '/Device size/ {print $3}')"; echo "kept back: $(((all - own) >> 20)) MB"
[ $(((all - own) >> 20)) -ge 2047 ] && [ $(((all - own) >> 20)) -le 2049 ] || exit 1
[ -e /home/sam/.cache/ ] && [ "$(stat -c %U /home/sam/AppData/Local/Temp /home/sam/AppData/Local/Steam | sort -u)" = sam ] || { ls -la /home/sam/AppData/Local; exit 1; }
su sam -c 'echo "Dear Mom" > /home/sam/Documents/letter && echo x > /home/sam/.cache/x' || exit 1
hostname > /dev/null; echo sams-other-pc > /etc/hostname; sync; [ ! -e /run/hearth/problems ] || { cat /run/hearth/problems; exit 1; }
echo FIRST-START-RIGHT
S
)
start bt-first "$pc" || fail "the first start"; has bt-first FIRST-START-RIGHT; quiet bt-first; echo "RIGHT installed with Btrfs and started: $(said bt-first | grep -a "kept back" | head -1)"

# ---- the power goes just after something was saved: it's there
steps bt-save < <(cat <<'S'
python3 - <<'P'
import os
for i in range(300):
    with open('/home/sam/Documents/saved-%d' % i, 'w') as f:
        f.write('page %d\n' % i * 40); f.flush(); os.fsync(f.fileno())
P
echo SAVED; sleep 1; echo b > /proc/sysrq-trigger; sleep 30
S
)
start bt-save "$pc" -no-reboot || true      # (the power goes: it never says it ended well)
has bt-save SAVED
part() { sfdisk -J "$1" | python3 -c 'import json,sys; print(next(p[sys.argv[1]] for p in json.load(sys.stdin)["partitiontable"]["partitions"] if p["name"] == "HEARTH-DATA") * 512)' "${2:-start}"; }
cp --sparse=always "$pc" "$w/bt-cut.img"

look='cat /run/hearth/problems 2>/dev/null; cat /run/hearth/files-read-only 2>/dev/null; grep " /data " /proc/mounts'
there='[ "$(cat /home/sam/Documents/letter)" = "Dear Mom" ] && [ "$(cat /proc/sys/kernel/hostname)" = sams-other-pc ] && getent passwd sam && su sam -c "echo new > /home/sam/Desktop/new && cat /home/sam/Desktop/new" && echo WITH-THE-FILES'
hurt() { # NAME IMG DAMAGE
  local l why; [ "$3" != none ] || return 0
  l="$(sudo losetup -f --show -o "$(part "$2")" --sizelimit "$(part "$2" size)" "$2")"
  why="$(sudo python3 "$here/install/btrfs/damage.py" "$l" "$3" 2>&1)" || { sudo losetup -d "$l"; fail "$1: nothing was damaged: $why"; }; sudo losetup -d "$l"; echo "($1: damaged $why)"; }
n=0
try() { # NAME DAMAGE WHAT IT SAYS ("-": nothing) [the steps that say it's right]
  local img="$w/bt-try.img" l; cp --sparse=always "${FROM:-$w/bt-cut.img}" "$img"
  hurt "$1" "$img" "$2"
  steps "bt-$1" < <(printf '%s\n' "$look" "${4:-$there}")
  start "bt-$1" "$img" || fail "$1: it doesn't start right"
  quiet "bt-$1"
  if [ "$3" = - ]; then hasnt "bt-$1" "your files' partition"; else has "bt-$1" "$3"; fi
  echo "RIGHT $1: $(said "bt-$1" | grep -aE "^your|^the data|^the first block" | head -2 | tr '\n' ' ' | cut -c1-300)"; n=$((n + 1)); }
all='[ "$(cat /home/sam/Documents/saved-* | wc -l)" = 12000 ] && echo EVERYTHING-SAVED'
try cut none - "$there && $all"; has bt-cut EVERYTHING-SAVED
cp --sparse=always "$w/bt-try.img" "$w/bt-off.img"       # (turned off properly after that)
FROM="$w/bt-off.img" try first-block first "had a damaged first block: it was put right" "$there && $all"; has bt-first-block EVERYTHING-SAVED
# (only the first block says where the last seconds' log is: what was saved just before the cut may be gone, and that's said)
# the worst for it: the first block gone, and what an ext4 from before left in front of it whole. Taken for an ext4, its repair would ruin everything
FROM="$w/bt-off.img" try first-old-ext4 first-old-ext4 "had a damaged first block: it was put right" "$there && $all"; has bt-first-old-ext4 EVERYTHING-SAVED
try first-block-cut first "what was saved in the last seconds may be missing"
try one-copy one-copy - "$there && $all && btrfs scrub start -B /data; btrfs device stats /data; echo SCRUBBED"
try log log "can only be read"
try newest newest "can only be read"; hasnt bt-newest DISK-NEARLY-FULL
# everything that says where anything is, gone: Hearth starts, says so, and wrote nothing there
try all-roots all-roots "nothing on it was changed" 'echo STILL-STARTS'

# ---- an update brings a system that knows only ext4: it never goes on this PC, and what's there stays startable
[ -e "$w/r/init" ] && rm -f "$w/r/usr/share/hearth/files-kinds" && mksquashfs "$w/r" "$w/old.sqfs" -noappend -quiet -no-progress -comp zstd >/dev/null || fail "making an older system"
cp "$out/bzImage" "$w/old.efi"; cp "$w/sys.sqfs" "$w/new.sqfs"; rm -rf "${w:?}/r"
steps bt-older "$w/old.sqfs" "$w/new.sqfs" "$w/old.efi" < <(cat <<'S'
sum() { (cd /boot/efi; find . -type f -exec sha256sum {} + | sort); head -c 64M /dev/vda3 | sha256sum; }
sum > /run/a; hearth-update apply /run/test/old.sqfs /run/test/old.efi > /run/o 2>&1 && { cat /run/o; exit 1; }; cat /run/o; grep -q "couldn't open them. Nothing was changed" /run/o || exit 1
sum > /run/b; cmp /run/a /run/b || exit 1; echo OLDER-REFUSED
hearth-update room; hearth-update room | grep -q '"kept":2147' || exit 1
hearth-update apply /run/test/new.sqfs /run/test/old.efi && echo NEWER-TAKEN
S
)
cp --sparse=always "$w/bt-off.img" "$w/bt-try.img"; start bt-older "$w/bt-try.img" || fail "an older system"; has bt-older OLDER-REFUSED; has bt-older NEWER-TAKEN; echo "RIGHT an older system refused, a newer one taken"

# ---- the same damage, put right from the USB stick
mend() { # NAME DAMAGE FROM: Recovery sees it, copies the files off, and puts Hearth on it again with the files kept
  local img="$w/bt-try.img" l; cp --sparse=always "$3" "$img"
  hurt "$1" "$img" "$2"
  if [ "$2" = log ] || [ "$2" = newest ]; then steps bt-seen < <(echo '[ -e /run/hearth/files-read-only ] && hearth-update cancel | grep "can only be read" && echo ONLY-TO-READ'); start bt-seen "$img" || fail "$1: the start before"; has bt-seen ONLY-TO-READ; fi
  rm -f "$w/usb-drive.img"; truncate -s 300M "$w/usb-drive.img"; mkfs.vfat -F 32 -n MYSTICK "$w/usb-drive.img" >/dev/null
  { echo "HOW=$2"; cat <<'S'; } > "$w/mend.sh"
S=/dev/vdc4; hearth-recovery scan > /run/s; cat /run/s; jq -e '.systems[0].fstype == "btrfs"' /run/s || exit 1
hearth-recovery health $S > /run/h; cat /run/h; f="$(jq -r '.checks[] | select(.id == "files") | .state' /run/h)"
case $HOW in log|first*|newest|all-roots) [ "$f" = bad ] || exit 1 ;; *) [ "$f" = ok ] || exit 1 ;; esac
if [ $HOW = all-roots ]; then
  hearth-recovery copy-home $S sam /dev/vdd && exit 1; hearth-recovery update $S > /run/u 2>&1 && exit 1; cat /run/u; grep -q "can't be repaired from here" /run/u || exit 1; echo SAID-AND-NOTHING-ELSE; exit 0
fi
hearth-recovery copy-home $S sam /dev/vdd || exit 1; mkdir -p /run/u1; mount -t vfat -o ro /dev/vdd /run/u1; [ "$(cat /run/u1/Hearth-files-sam/Documents/letter)" = "Dear Mom" ] || exit 1; umount /run/u1; echo COPIED-OFF
if [ $HOW = newest ]; then
  hearth-recovery update $S > /run/u 2>&1 && exit 1; cat /run/u; grep -q "Copy your files to another drive first" /run/u || exit 1
  hearth-recovery factory-reset $S whole || exit 1; echo RESET-AFTER-COPYING; exit 0
fi
hearth-recovery update $S || exit 1; echo PUT-RIGHT
S
  steps "bt-$1" < "$w/mend.sh"; rm -f "$w/bt-stick.vars"
  SECONDS_MOST=1200 VARS="$w/bt-stick.vars" "$here/run-disk.sh" "$w/usb.img" "$w/bt-$1" "" -drive "file=$w/bt-$1.steps,format=raw,if=virtio,readonly=on" -drive "file=$img,format=raw,if=none,id=t" -device virtio-blk-pci,drive=t,serial=THEPC,addr=0x1c -drive "file=$w/usb-drive.img,format=raw,if=none,id=u" -device virtio-blk-pci,drive=u,addr=0x1d || fail "$1: from the stick"
  quiet "bt-$1" vdc
  if [ "$2" = all-roots ]; then has "bt-$1" SAID-AND-NOTHING-ELSE
  elif [ "$2" = newest ]; then has "bt-$1" COPIED-OFF; has "bt-$1" RESET-AFTER-COPYING; steps "bt-$1-after" < <(echo 'getent passwd sam && [ ! -e /run/hearth/problems ] && echo NEW-AGAIN'); start "bt-$1-after" "$img" || fail "$1: after the reset"; has "bt-$1-after" NEW-AGAIN
  else has "bt-$1" PUT-RIGHT; steps "bt-$1-after" < <(printf '%s\n' "$look" "[ ! -e /run/hearth/files-read-only ] && $there"); start "bt-$1-after" "$img" || fail "$1: it doesn't start after"; has "bt-$1-after" WITH-THE-FILES; hasnt "bt-$1-after" "can only be read"; fi
  echo "RIGHT from the stick: $1"; }
mend stick-whole none "$w/bt-off.img"
mend stick-log log "$w/bt-cut.img"
mend stick-first first-old-ext4 "$w/bt-off.img"
mend stick-newest newest "$w/bt-off.img"
mend stick-all-roots all-roots "$w/bt-off.img"

# ---- looked at from the stick, whatever state it's in, nothing on it changes: not even its log is played back
for how in none log; do
  img="$w/bt-look.img"; cp --sparse=always "$w/bt-cut.img" "$img"; hurt "looking, $how" "$img" "$how"; was="$(sha256sum < "$img")"
  steps bt-look < <(cat <<'S'
S=/dev/vdc4; hearth-recovery scan | jq -e '.systems[0].users[0].name == "sam"' || exit 1; hearth-recovery health $S > /run/h || exit 1; hearth-recovery copy-targets $S >/dev/null; sleep 4
[ "$(cat /sys/class/block/vdc/ro)" = 1 ] || exit 1; mkdir -p /run/l; mount -t btrfs -o ro,rescue=nologreplay $S /run/l && cat /run/l/home/sam/Documents/letter && umount /run/l && echo LOOKED
S
)
  rm -f "$w/bt-stick.vars"; SECONDS_MOST=600 VARS="$w/bt-stick.vars" "$here/run-disk.sh" "$w/usb.img" "$w/bt-look" "" -drive "file=$w/bt-look.steps,format=raw,if=virtio,readonly=on" -drive "file=$img,format=raw,if=none,id=t" -device virtio-blk-pci,drive=t,serial=THEPC,addr=0x1c || fail "looking"
  has bt-look LOOKED; [ "$(sha256sum < "$img")" = "$was" ] || fail "looking at it from the stick ($how) wrote to it"; echo "RIGHT looked at from the stick ($how), and not a byte of it changed"; rm -f "$img"; done

# ---- a copy of the whole drive beside it (a new SSD, cloned): every number on both is the same, and it's still the PC's own that is used
cp --sparse=always "$w/bt-off.img" "$w/bt-try.img"; cp --sparse=always "$w/bt-off.img" "$w/bt-copy.img"
steps bt-twin < <(cat <<'S'
grep ' /data ' /proc/mounts; [ "$(awk '$2 == "/data" {print $1}' /proc/mounts)" = "/dev/$(ls /sys/block/vda | grep -x vda4)" ] || exit 1
[ -e /home/sam/written ] || { su sam -c 'echo here > /home/sam/written'; sync; exit 10; }
[ "$(cat /home/sam/Documents/letter)" = "Dear Mom" ] && [ "$(cat /home/sam/written)" = here ] && [ ! -e /run/hearth/problems ] && echo THE-RIGHT-ONE
S
)
start bt-twin "$w/bt-try.img" -drive "file=$w/bt-copy.img,format=raw,if=virtio" || fail "with a copy of the drive beside it"; has bt-twin THE-RIGHT-ONE
sudo losetup -f --show -r -o "$(part "$w/bt-copy.img")" "$w/bt-copy.img" > "$w/l"; mkdir -p "$w/top"; sudo mount -t btrfs -o ro,rescue=nologreplay "$(cat "$w/l")" "$w/top"
sudo test ! -e "$w/top/home/sam/written" && sudo test -e "$w/top/home/sam/Documents/letter" || fail "what was saved went to the copy"; sudo umount "$w/top"; sudo losetup -d "$(cat "$w/l")"
echo "RIGHT a copy of the drive beside it: the PC's own is used"; rm -f "$w/bt-copy.img"

# ---- without asking for Btrfs it's ext4, as before, and there its repair is run at a start (so the word above would have been seen)
x4="$w/x4.img"; rm -f "$x4" "$w/bt-try.img" "$w/bt-cut.img"; truncate -s 40G "$x4"; sed 's/"files":"btrfs",//' "$w/plan.json" > "$w/plan4.json"; mkdir -p "$w/p4"; mv "$w/plan4.json" "$w/p4/plan.json"
steps x4-put "$w/p4/plan.json" < <(echo 'hearth-install run < /run/test/plan.json'); rm -f "$w/bt-stick.vars"
SECONDS_MOST=1200 VARS="$w/bt-stick.vars" "$here/run-disk.sh" "$w/usb.img" "$w/x4-put" "" -drive "file=$w/x4-put.steps,format=raw,if=virtio,readonly=on" -drive "file=$x4,format=raw,if=none,id=t" -device virtio-blk-pci,drive=t,serial=THEPC,addr=0x1c || fail "installing with ext4"
steps x4-start < <(echo '[ "$(awk "\$2 == \"/data\" {print \$3}" /proc/mounts)" = ext4 ] && getent passwd sam && echo AN-EXT4-PC')
start x4-start "$x4" || fail "an ext4 PC"; has x4-start AN-EXT4-PC; grep -aq E2FSCK-RAN "$w/x4-start.txt" || fail "the word e2fsck says isn't seen where it is run: nothing above is proven"
echo "RIGHT an ordinary install is ext4, and e2fsck is seen there"
echo "a PC with Btrfs: installed, started, cut off while saving, and $n kinds of damage: files there, or said and nothing lost"

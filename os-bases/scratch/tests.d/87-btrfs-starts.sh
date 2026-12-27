#!/usr/bin/env bash
# A PC installed with Btrfs for people's files (init/src/held.rs): installed by the real installer, started, the power gone in the middle of saving, and
# its partition damaged in the ways that happen. Every start ends with somebody's files there, or with a plain sentence and nothing lost.
#   87-btrfs-starts.sh OUT
BIG=1
. "$(dirname "$0")/../install/vm.sh"
sudo apt-get install -y -qq btrfs-progs >/dev/null 2>&1 || true
tiny_system
SYSTEM="$w/tiny.sqfs" "$here/disk.sh" "$out" "$w/usb.img" 'good=a' empty 'hearth.stick=1 hearth.test.run=/dev/vdb loglevel=4' >/dev/null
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
start bt-first "$pc" || fail "the first start"; has bt-first FIRST-START-RIGHT; echo "RIGHT installed with Btrfs and started: $(said bt-first | grep -a "kept back" | head -1)"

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
part() { sfdisk -J "$1" | python3 -c 'import json,sys; print(next(p["start"] for p in json.load(sys.stdin)["partitiontable"]["partitions"] if p["name"] == "HEARTH-DATA") * 512)'; }
cp --sparse=always "$pc" "$w/bt-cut.img"

look='cat /run/hearth/problems 2>/dev/null; cat /run/hearth/files-read-only 2>/dev/null; grep " /data " /proc/mounts'
there='[ "$(cat /home/sam/Documents/letter)" = "Dear Mom" ] && [ "$(cat /proc/sys/kernel/hostname)" = sams-other-pc ] && getent passwd sam && su sam -c "echo new > /home/sam/Desktop/new && cat /home/sam/Desktop/new" && echo WITH-THE-FILES'
n=0
try() { # NAME DAMAGE WHAT IT SAYS ("-": nothing) [the steps that say it's right]
  local img="$w/bt-try.img" l; cp --sparse=always "${FROM:-$w/bt-cut.img}" "$img"
  if [ "$2" != none ]; then l="$(sudo losetup -f --show -o "$(part "$img")" "$img")"; sudo python3 "$here/install/btrfs/damage.py" "$l" "$2" || { sudo losetup -d "$l"; fail "$1: nothing was damaged"; }; sudo losetup -d "$l"; fi
  steps "bt-$1" < <(printf '%s\n' "$look" "${4:-$there}")
  start "bt-$1" "$img" || fail "$1: it doesn't start right"
  if [ "$3" = - ]; then hasnt "bt-$1" "your files' partition"; else has "bt-$1" "$3"; fi
  echo "RIGHT $1: $(said "bt-$1" | grep -aE "^your|^the data|^the first block" | head -2 | tr '\n' ' ' | cut -c1-300)"; n=$((n + 1)); }
all='[ "$(cat /home/sam/Documents/saved-* | wc -l)" = 12000 ] && echo EVERYTHING-SAVED'
try cut none - "$there && $all"; has bt-cut EVERYTHING-SAVED
try first-block first "was damaged: put right from its copy" "$there && $all"
try one-copy one-copy - "$there && $all && btrfs scrub start -B /data; btrfs device stats /data; echo SCRUBBED"
try log log "can only be read"
try newest newest "as it was a moment before"
# everything that says where anything is, gone: Hearth starts, says so, and wrote nothing there
try all-roots all-roots "nothing on it was changed" 'echo STILL-STARTS'
# a start after the damage was put right is an ordinary one
FROM="$w/bt-try.img"; echo "a PC with Btrfs: installed, started, cut off while saving, and $n kinds of damage: files there, or said and nothing lost"

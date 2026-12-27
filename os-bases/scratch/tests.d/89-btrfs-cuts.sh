#!/usr/bin/env bash
# The power gone at any moment of a PC with Btrfs: while things are saved, snapshots are made and deleted, a new system is put on, and a full one
# grows. Btrfs' own check finds nothing wrong, what was saved is there, and some of those drives are started for real.   89-btrfs-cuts.sh OUT
# Not shown by this: a real drive that says "written" when it isn't.
BIG=1
. "$(dirname "$0")/../install/vm.sh"
. "$here/install/btrfs/pc.sh"
sudo apt-get install -y -qq btrfs-progs >/dev/null 2>&1 || true
pc="$w/cuts.img"; btrfs_pc "$pc" 32G
steps c-first < <(echo 'su sam -c "echo Dear Mom > /home/sam/Documents/letter; mkdir /home/sam/Documents/pages" && sync && echo READY')
VARS="$w/c.vars" "$here/run-disk.sh" "$pc" "$w/c-first" "$w/c-first.steps" || fail "the first start"; has c-first READY
cp --sparse=always "$pc" "$w/c-before.img"
cp "$w/tiny.sqfs" "$w/new.sqfs"; cp "$out/bzImage" "$w/new.efi"
steps c-use "$w/new.sqfs" "$w/new.efi" < <(cat <<'S'
cat > /run/save.py <<'P'
import os
for i in range(1500):
    with open('/home/sam/Documents/pages/%d' % i, 'w') as f:
        f.write('page %d\n' % i * 40); f.flush(); os.fsync(f.fileno())
P
python3 /run/save.py & saving=$!
mkdir -p /home/.hearth-snapshots
for i in 1 2 3 4 5 6; do btrfs subvolume snapshot -r /home /home/.hearth-snapshots/s$i || exit 1; head -c 20000000 /dev/urandom > /home/sam/big$i; [ $i -lt 3 ] || btrfs subvolume delete /home/.hearth-snapshots/s$((i - 2)); [ $((i % 2)) = 1 ] || rm /home/sam/big$i; done
hearth-update room use || exit 1; hearth-update room keep || exit 1
wait $saving || exit 1; hearth-update apply /run/test/new.sqfs /run/test/new.efi || exit 1; sync; echo USED
S
)
WRITES="$w/c-writes" SECONDS_MOST=1500 VARS="$w/c.vars" "$here/run-disk.sh" "$pc" "$w/c-use" "$w/c-use.steps" || fail "using it"; has c-use USED
echo "every write: $(du -m "$w/c-writes" | cut -f1) MB"
sudo python3 "$here/install/btrfs/cuts.py" "$w/c-before.img" "$w/c-writes" 80 "$w" 5 > "$w/cuts-looked.txt" 2>&1 || { grep -a "WRONG\|Error\|error\|too few\|^KEPT" "$w/cuts-looked.txt" | head -12; tail -3 "$w/cuts-looked.txt"; fail "a power cut that harms it: $(grep -a -m1 WRONG "$w/cuts-looked.txt" | cut -c1-300)"; }
grep -a "writes to it\|^KEPT" "$w/cuts-looked.txt" | sed 's/^/RIGHT /'
# (the test of this test: as if nothing had ever told the drive to keep anything. It has to find drives that are harmed or miss something then)
sudo mkdir -p "$w/teeth"; sudo NO_FLUSH=1 python3 "$here/install/btrfs/cuts.py" "$w/c-before.img" "$w/c-writes" 14 "$w/teeth" > "$w/teeth.txt" 2>&1 || true
grep -aq "^WRONG" "$w/teeth.txt" || { tail -5 "$w/teeth.txt"; fail "nothing wrong is found even when the drive never kept anything: this test proves nothing"; }
echo "RIGHT without the drive's word it finds harm: $(grep -ac "^WRONG" "$w/teeth.txt") of 14"; sudo rm -rf "${w:?}/teeth"
sudo chown "$(id -u)" "$w"/cut-*.img; rm -f "$w/c-writes" "$w/c-before.img" "$pc"
steps c-start < <(echo '[ "$(cat /home/sam/Documents/letter)" = "Dear Mom" ] && [ ! -e /run/hearth/problems ] && getent passwd sam && su sam -c "echo x > /home/sam/Desktop/x" && echo STARTED-AFTER-A-CUT')
n=0; for d in "$w"/cut-*.img; do rm -f "$w/c.vars"; VARS="$w/c.vars" "$here/run-disk.sh" "$d" "$w/c-start" "$w/c-start.steps" || fail "$(basename "$d") doesn't start"; has c-start STARTED-AFTER-A-CUT; n=$((n + 1)); rm -f "$d"; done
[ $n -ge 4 ] || fail "only $n were started"
echo "the power gone at 80 moments of saving, snapshots, growing and an update on Btrfs: whole each time, nothing saved was lost; $n of those drives started"

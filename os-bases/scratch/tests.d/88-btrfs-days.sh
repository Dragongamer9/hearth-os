#!/usr/bin/env bash
# A PC with Btrfs, used: Previous versions made, kept, brought back and deleted by Hearth's own helpers; the swap file in its own place; the file
# system checked, whole and with a damaged file; the drive full to the last byte, and a start that makes room by itself.   88-btrfs-days.sh OUT
BIG=1
. "$(dirname "$0")/../install/vm.sh"
. "$(dirname "$0")/../install/btrfs/pc.sh"
pc="$w/days.img"; btrfs_pc "$pc" 52G
mark='import hashlib,sys; sys.stdout.buffer.write(b"".join(hashlib.sha256(b"hearth-mark-%d" % i).digest() for i in range(4096)))'
steps days "$here/../../hosts/linux/desktop/shell/hearth_settings_io.py" < <(cat <<S
MARK='$mark'
S
cat <<'S'
mkdir -p /run/share/desktop/shell; cp /run/test/hearth_settings_io.py /run/share/desktop/shell/; export NIMBUS_SHARE=/run/share    # (the small system is without the desktop)
H=/usr/libexec/nimbus; no() { echo "WRONG: $*"; exit 1; }
n="$(cat /data/system/step 2>/dev/null || echo 0)"; echo "DAY $n"; echo $((n + 1)) > /data/system/step; sync
as() { su sam -c "$1"; }; kept() { $H/hearth-diskguard status | jq .reserve; }
case "$n" in
0)
  as 'echo first words > /home/sam/Documents/letter; echo gone soon > /home/sam/Documents/other'; as 'head -c 50000000 /dev/urandom > /home/sam/AppData/Local/Steam/game'
  $H/hearth-hwset set disk.snapshots hourly || no "Previous versions can't be turned on"
  systemctl is-active hearth-snapshots.timer || no "the timer isn't on"
  $H/hearth-hwset snapshot > /run/o || { cat /run/o; no "no snapshot"; }; cat /run/o; a="$(jq -r .made /run/o)"; [ -n "$a" ] && [ "$a" != null ] || no "none made"
  as 'echo other words > /home/sam/Documents/letter; rm /home/sam/Documents/other'
  s=/home/.hearth-snapshots/$a/sam; [ "$(as "cat $s/Documents/letter")" = "first words" ] || no "the version before isn't there"
  [ -z "$(ls -A $s/AppData/Local/Steam)" ] || no "games are held by it"; echo GAMES-ARE-APART
  as "cp -p $s/Documents/other /home/sam/Documents/other" && [ "$(cat /home/sam/Documents/other)" = "gone soon" ] || no "a deleted file can't be brought back"
  as "echo x > $s/x" 2>/dev/null && no "a version before can be changed"
  $H/hearth-storage-helper restore-points > /run/o; cat /run/o; jq -e '.available and (.points | length) == 1' /run/o || no "Settings doesn't see it"
  $H/hearth-storage-helper restore-points keep $a on; sleep $((61 - $(date +%-S))); $H/hearth-hwset snapshot > /run/o; b="$(jq -r .made /run/o)"
  $H/hearth-storage-helper restore-points delete $b | tee /run/o; jq -e .ok /run/o || no "one can't be deleted"; [ ! -e /home/.hearth-snapshots/$b ] && [ -e /home/.hearth-snapshots-kept/$a ] || no "$(ls -d /home/.hearth*/*)"; echo KEPT-AND-DELETED
  $H/hearth-memory swapfile 1 || no "no swap file"; grep -q swapfile /proc/swaps || no "it isn't used"
  btrfs subvolume show /var/lib/swap >/dev/null || no "the swap file isn't apart"; sleep $((61 - $(date +%-S))); $H/hearth-hwset snapshot | jq -e .ok || no "no snapshot beside a swap file"; echo SWAP-AND-SNAPSHOT
  $H/hearth-memory swapfile 0; ! grep -q swapfile /proc/swaps || no "it's still there"
  $H/hearth-hwset scrub | tee /run/o; jq -e .ok /run/o || no "a whole drive isn't called whole"; echo SCRUB-WHOLE
  python3 -c "$MARK" > /home/sam/Documents/marked; sync; echo "kept aside: $(kept)"; [ "$(kept)" -gt 2000000000 ] || no "nothing is kept aside"; [ ! -e /var/lib/hearth/space-reserve ] || no "a file is kept aside too"
  exit 10 ;;
1)
  systemctl is-active hearth-snapshots.timer || no "the timer is off after a restart"; [ "$(cat /home/sam/Documents/letter)" = "other words" ] || no "the letter"
  $H/hearth-hwset snapshot | jq -e .ok || no "a snapshot to be full with"
  chown -R sam /home/sam/Documents/marked; cat > /run/fill.py <<'P'
import os
top = '/home/sam/Documents/full'; os.makedirs(top, exist_ok=True); n = [0]
def until(size, really):
    k = 0
    while True:
        p = '%s/%d' % (top, n[0]); n[0] += 1
        try:
            f = os.open(p, os.O_CREAT | os.O_WRONLY)
            try:
                if really and size:
                    left = size
                    while left:
                        left -= os.write(f, os.urandom(min(left, 1 << 20)))
                    os.fsync(f)
                elif size:
                    os.posix_fallocate(f, 0, size)
            finally:
                os.close(f)
        except OSError as e:
            if e.errno != 28:
                raise
            return k
        k += 1
# (most of it asked for at once; the last gigabytes written for real, down to files with nothing in them)
s = os.statvfs(top)
for _ in range(max(0, (s.f_bavail * s.f_frsize >> 30) - 3)):
    f = os.open('%s/%d' % (top, n[0]), os.O_CREAT | os.O_WRONLY); n[0] += 1
    try:
        os.posix_fallocate(f, 0, 1 << 30)
    except OSError:
        break
    finally:
        os.close(f)
for k in range(8):
    got = [until(64 << 20, True), until(1 << 20, True), until(4096, True), until(1500, True), until(0, False)]; os.sync(); print('FILLED', got, flush=True)
    if not sum(got):
        break
P
  su sam -c 'python3 /run/fill.py' || no "filling"
  as 'echo x > /home/sam/Documents/one-more' 2>/dev/null && no "it isn't full"; echo FULL-TO-THE-LAST-BYTE; exit 10 ;;
2)
  cat /run/hearth/files-said; grep -q "your drive is full" /run/hearth/files-said || no "the start doesn't say it's full"
  as 'mkdir /home/sam/Desktop/new && echo x > /home/sam/Desktop/new/x && rm -r /home/sam/Desktop/new' || no "nothing can be made after the start"; echo SIGN-IN-HAS-ROOM
  as 'cat /home/sam/Documents/letter && rm -rf /home/sam/Documents/full' || no "it can't be deleted"; btrfs subvolume sync /home; df -m /home | tail -1
  for _ in $(seq 20); do sync; sleep 3; $H/hearth-diskguard boot; [ "$(kept)" -lt 2000000000 ] || break; done; echo "kept aside again: $(kept)"; [ "$(kept)" -gt 2000000000 ] || no "it isn't kept aside again"; exit 10 ;;
3) [ ! -e /run/hearth/problems ] || { cat /run/hearth/problems; exit 1; }; echo ALL-DAYS-RIGHT ;;
esac
S
)
SECONDS_MOST=3000 VARS="$w/days.vars" "$here/run-disk.sh" "$pc" "$w/days" "$w/days.steps" || fail "$(said days | grep -a WRONG: | tail -1)"
for x in GAMES-ARE-APART KEPT-AND-DELETED SWAP-AND-SNAPSHOT SCRUB-WHOLE FULL-TO-THE-LAST-BYTE SIGN-IN-HAS-ROOM ALL-DAYS-RIGHT; do has days $x; echo "RIGHT $x"; done
said days | grep -a "^kept aside\|^FILLED\|^your drive" | sed 's/^/RIGHT /' | head -12

# ---- a file goes bad on the drive: it's noticed, not read wrong
python3 - "$pc" "$mark" <<'P'
import hashlib, os, sys
want = hashlib.sha256(b'hearth-mark-0').digest(); at, done = 0, 0
with open(sys.argv[1], 'r+b') as f:
    end = os.path.getsize(sys.argv[1])
    while at < end:
        try:
            at = os.lseek(f.fileno(), at, os.SEEK_DATA)
        except OSError:
            break
        stop = os.lseek(f.fileno(), at, os.SEEK_HOLE)
        at -= at % 4096
        while at < stop:
            f.seek(at); b = f.read(8 << 20)
            i = b.find(want)
            if i >= 0:
                f.seek(at + i + 5000); f.write(b'\0' * 16); done += 1; print('damaged at', at + i)
            at += len(b) or 4096
sys.exit(0 if done else 'the marked file is not found on the drive')
P
steps bad-file "$here/../../hosts/linux/desktop/shell/hearth_settings_io.py" < <(cat <<'S'
mkdir -p /run/share/desktop/shell; cp /run/test/hearth_settings_io.py /run/share/desktop/shell/; export NIMBUS_SHARE=/run/share    # (the small system is without the desktop)
cat /home/sam/Documents/marked > /dev/null && { echo "WRONG: read as if nothing was"; exit 1; }; echo NOT-READ-WRONG; [ "$(cat /home/sam/Documents/letter)" = "other words" ] || exit 1
/usr/libexec/nimbus/hearth-hwset scrub | tee /run/o; jq -e '.ok == false' /run/o && echo SCRUB-SAYS-SO
S
)
VARS="$w/days.vars" "$here/run-disk.sh" "$pc" "$w/bad-file" "$w/bad-file.steps" || fail "a damaged file"; has bad-file NOT-READ-WRONG; has bad-file SCRUB-SAYS-SO
rm -f "$pc"; echo "a PC with Btrfs in use: Previous versions, the swap file, checking, full to the last byte and out of it again, a damaged file noticed"

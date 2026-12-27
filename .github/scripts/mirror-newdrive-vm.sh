#!/usr/bin/env bash
# What the drawn page "a new drive for a broken mirror" promises (hearth-workspace, mockups/2026-12-26-mirror-new-drive), tried by hand
# with Btrfs's own commands on the Hearth OS people have, before anything of it is built:
#   the copy goes on after the PC was turned off in the middle (starts 2 and 3);
#   the old drive is left alone when it turns up again, first or last in line (starts 5 and 6);
#   Hearth can name the files that couldn't be read (start 7: the drive that was left has three damaged ones).
#   mirror-newdrive-vm.sh IMAGE OUTDIR
set -uo pipefail
IMAGE=${1:?image}; OUT=${2:?out dir}
TITLE="A new drive for a broken mirror"
. "$(dirname "$0")/mirror-vm-lib.sh"
sudo tee "$CI/job.sh" >/dev/null <<'JOB'
#!/bin/bash
C=/var/lib/hearth-ci; S=/var/mnt/Safe
exec > >(sed -u 's/^/HCI| /' > /dev/ttyS0) 2>&1
n=$(( $(cat $C/n 2>/dev/null || echo 0) + 1 )); echo $n > $C/n; sync
for i in $(seq 60); do systemctl is-system-running 2>/dev/null | grep -qE 'running|degraded' && break; sleep 2; done
U=$(grep hearth-home-server /etc/fstab | sed 's/^UUID=\([^ ]*\) .*/\1/'); O=defaults,noatime,compress=zstd:1
how() { echo "$1-open $(findmnt -no SOURCE,OPTIONS $S | tr -s ' ')"; btrfs filesystem show $U 2>&1 | grep -E 'devid|issing' | tr -s ' \t' ' ' | sed "s/^/$1-dev /"; }
files() { echo "$1-files $( (cd $S && sha256sum --quiet -c $C/sums) >$C/bad 2>/dev/null && echo all right || grep -c FAILED $C/bad)"; }
status() { btrfs replace status -1 $S 2>&1 | tr '\n' ' '; }
log() { journalctl -b -k --no-pager -o cat | grep -i btrfs | grep -vE 'using |checksumming|enabling|has skinny' | tail -${2:-14} | cut -c1-230 | sed "s/^/$1-log /"; }
new_drive() { umount $S 2>/dev/null; mount -t btrfs -o $O,degraded /dev/vdb1 $S || echo "$1-mount failed"; M=$(btrfs filesystem show $U | grep -i missing | grep -o 'devid *[0-9]*' | grep -o '[0-9]*' | head -1); echo "$1-missing number ${M:-none}"; btrfs replace start -f "${M:-2}" /dev/vdc $S 2>&1 | sed "s/^/$1-start /"; }
wait_done() { for i in $(seq 150); do case "$(status)" in *finished*|*canceled*|*"never started"*) break ;; esac; sleep 2; done; }
case $n in
1)
  python3 -B $C/setup.py; mkdir -p $S/photos
  for i in $(seq -w 40); do { printf 'MARK-p%s-' $i; head -c 1048565 /dev/urandom; } > $S/photos/p$i; done
  head -c 500M /dev/urandom > $S/big; sync
  for i in $(seq 90); do btrfs balance status $S | grep -q 'No balance' && btrfs filesystem df $S | grep -q '^Data, RAID1' && break; sleep 2; done
  (cd $S && sha256sum photos/* big > $C/sums); how BOOT1; files BOOT1; systemctl disable hearth-home-server-mirror-open.timer 2>/dev/null; sync; systemctl poweroff ;;
2)
  new_drive BOOT2
  for i in $(seq 120); do p=$(status | grep -o '^[0-9]*'); [ "${p:-0}" -ge 35 ] && break; sleep 1; done
  echo "BOOT2-cut at $(status)"; how BOOT2; log BOOT2; sync -f $C/n; sleep 2; echo o > /proc/sysrq-trigger ;;
3)
  sleep 20; how BOOT3-before; umount $S 2>/dev/null; mount -t btrfs -o $O,degraded /dev/vdb1 $S || echo "BOOT3-mount failed"
  sleep 2; echo "BOOT3-again $(status)"; wait_done; echo "BOOT3-end $(status)"; files BOOT3
  btrfs scrub start -B $S 2>&1 | grep -i error | sed 's/^/BOOT3-scrub /'; how BOOT3; log BOOT3 24; echo "saved after the old one was gone" > $S/after.txt; sync; systemctl poweroff ;;
4) sleep 20; how BOOT4; files BOOT4; echo "and after a restart" >> $S/after.txt; head -c 30M /dev/urandom > $S/newer; sync; systemctl poweroff ;;
5|6)
  sleep 20; how BOOT$n; echo "BOOT$n-after $(tr '\n' '+' < $S/after.txt)"; files BOOT$n; echo "seen $n" >> $S/after.txt
  lsblk -no NAME,SIZE,FSTYPE,MOUNTPOINT | tr -s ' ' | tr '\n' ';' | sed "s/^/BOOT$n-disks /"; echo; log BOOT$n; sync; systemctl poweroff ;;
7)
  new_drive BOOT7; wait_done; echo "BOOT7-end $(status)"
  btrfs scrub start -B $S 2>&1 | grep -iE 'error|csum|corrected' | sed 's/^/BOOT7-scrub /'
  echo "BOOT7-named $(journalctl -b -k --no-pager -o cat | grep -oE '\(?path: [^)]*' | sed 's/.*path: //' | sort -u | tr '\n' ' ')"
  (cd $S && for f in photos/* big; do cat "$f" >/dev/null 2>&1 || echo "$f"; done) | sort | tr '\n' ' ' | sed 's/^/BOOT7-unreadable /'; echo
  how BOOT7; log BOOT7 30; echo ALL-DONE; sleep 2; systemctl poweroff ;;
esac
JOB
ready
A=$W/first.img; B=$W/second.img; N=$W/new.img; N2=$W/new2.img; truncate -s 3G "$A"; truncate -s 4G "$B" "$N" "$N2"
start 1 "$A" "$B"; b1=$(sum "$B"); cp --sparse=always "$A" "$W/worn.img"
# the drive that's left, worn: three photos damaged in the middle of the drive itself
python3 - "$W/worn.img" <<'PY'
import mmap, os, sys
f = open(sys.argv[1], 'r+b'); m = mmap.mmap(f.fileno(), 0)
for w in (b'MARK-p07-', b'MARK-p13-', b'MARK-p22-'):
    at, n = m.find(w), 0
    while at >= 0:
        m[at + 200000:at + 200064] = os.urandom(64); n += 1; at = m.find(w, at + 1)
    print('damaged', w.decode(), n, 'time(s)')
m.flush()
PY
start 2 "$A" "$N:slow"
start 3 "$A" "$N"
start 4 "$A" "$N"
start 5 "$A" "$N" "$B"; b5=$(sum "$B")
start 6 "$B" "$A" "$N"; b6=$(sum "$B")
start 7 "$W/worn.img" "$N2"
ann notice "all of it: $(grep -avE '^BOOT[0-9]-(log|dev)' "$OUT/job.txt")"
for i in 2 3 5 6 7; do ann notice "start $i, the drives and the log: $(grep -aE "^BOOT$i(-before)?-(dev|log)" "$OUT/job.txt" | cut -d' ' -f1,2-)"; done
want BOOT1-files 'all right' "start 1: the files as they were made"
want BOOT2-cut 'at [3-9]*' "start 2: the power goes in the middle of the copy"
case "$(v BOOT3-again)" in *finished*|*done*|*tarted*) ann notice "start 3: it goes on: $(v BOOT3-again)" ;; *) fail "start 3: it doesn't go on: $(v BOOT3-again)" ;; esac
want BOOT3-end '*finished*0 write errs, 0 uncorr. read errs*' "start 3: the copy ends well"
want BOOT3-files 'all right' "start 3: every file"; want BOOT3-scrub '*no errors*' "start 3: the two agree"
want BOOT4-open '*rw,*' "start 4: opened as usual"; want BOOT4-files 'all right' "start 4: every file"
for i in 5 6; do
  want BOOT$i-after '*after the old one was gone*after a restart*' "start $i, the old drive back: the new files are there"; want BOOT$i-files 'all right' "start $i: every file"
done
same "$b1" "$b5" "the old drive, last in line"; same "$b1" "$b6" "the old drive, first in line"
want BOOT7-named '*photos/p07*photos/p13*photos/p22*' "start 7: the damaged files are named"
want BOOT7-unreadable 'photos/p07 photos/p13 photos/p22*' "start 7: exactly those can't be read"
grep -q '^ALL-DONE' "$OUT/job.txt" || fail "it didn't get through all seven starts"
exit $FAILED

#!/usr/bin/env bash
# Home server's mirror with one of its two drives missing, on the Hearth OS people have, in a virtual PC (red flag 2). The released
# image is installed with Hearth's installer engine and started six times:
#   1 both drives: one set up by Home server, the other made its mirror; files on it.
#   2 without the second drive, nothing of ours: what Hearth OS does today. Then the new helper goes in as the Store puts it.
#   3 the same again: opened to read only by itself, said in Alerts, and the PC starts as ever.
#   4 both again: open as usual, to write too; the power goes in the middle of a write.
#   5 without the first one now, right after that.
#   6 both again: everything is there and the two agree.
# The drive that's left has to be the same to the last byte before and after starts 2, 3 and 5.
#   mirror-missing-vm.sh IMAGE OUTDIR
set -uo pipefail
IMAGE=${1:?image}; OUT=${2:?out dir}
TITLE="A mirror with a drive missing"
. "$(dirname "$0")/mirror-vm-lib.sh"
sudo tee "$CI/job.sh" >/dev/null <<'JOB'
#!/bin/bash
C=/var/lib/hearth-ci; S=/var/mnt/Safe; T=/etc/systemd/system/hearth-home-server-mirror-open
exec > >(sed -u 's/^/HCI| /' > /dev/ttyS0) 2>&1
n=$(( $(cat $C/n 2>/dev/null || echo 0) + 1 )); echo $n > $C/n; sync
for i in $(seq 60); do systemctl is-system-running 2>/dev/null | grep -qE 'running|degraded' && break; sleep 2; done
echo "BOOT$n-started $(systemd-analyze 2>&1 | head -1 | sed 's/.*= //')"
look() {
  echo "$1-open $(findmnt -no SOURCE,OPTIONS $S | tr -s ' ' || true)$(findmnt $S >/dev/null || echo no)"
  echo "$1-files $(cat $S/letter.txt 2>&1 | head -c 90) $(sha256sum $S/big 2>/dev/null | cut -c1-12) want $(cat $C/big.sum)"
  echo "$1-write $(touch $S/new 2>&1 && echo yes)"
}
alerts() { echo "$1-alerts $(python3 -c 'import json; print(json.dumps([a["text"] for a in json.load(open("/var/lib/hearth/home-server-alerts.json"))["active"] if a["kind"] == "mirror"]))' 2>&1 | tail -1)"; }
rest() {
  for i in $(seq 60); do loginctl list-sessions --no-legend 2>/dev/null | grep -q ' tester ' && break; sleep 2; done
  echo "$1-session $(loginctl list-sessions --no-legend | grep ' tester ' | head -1 | tr -s ' ')"
  echo "$1-failed $(systemctl --failed --no-legend --plain | awk '{print $1}' | tr '\n' ' ')"
  journalctl -b --no-pager -o cat 2>/dev/null | grep -iE 'btrfs.*(vd[bc]|devid|missing|degraded|replay)|var-mnt-Safe|dev-disk-by.*uuid.*(timed|depend)' | tail -12 | cut -c1-200 | sed "s/^/$1-log /"
}
case $n in
1)
  python3 -B $C/setup.py
  echo "a letter" > $S/letter.txt; head -c 40M /dev/urandom > $S/big; sha256sum $S/big | cut -c1-12 > $C/big.sum; sync
  for i in $(seq 60); do btrfs balance status $S | grep -q 'No balance' && btrfs filesystem df $S | grep -q '^Data, RAID1' && break; sleep 2; done
  btrfs filesystem df $S | sed 's/^/BOOT1-df /'
  grep hearth-home-server /etc/fstab | sed 's/^/BOOT1-fstab /'
  echo "BOOT1-timer $(systemctl is-enabled hearth-home-server-mirror-open.timer)"
  # as Hearth OS is today for the next start
  systemctl disable hearth-home-server-mirror-open.timer; rm -f $T.*; systemctl daemon-reload; sync; systemctl poweroff ;;
2)
  sleep 75; look BOOT2; rest BOOT2
  P=/var/lib/hearth/system-parts/hearth-home-server-helper; mkdir -p $P/9.9.9; install -m755 $C/new-helper $P/9.9.9/hearth-home-server-helper
  echo "{\"id\": \"hearth-home-server-helper\", \"version\": \"9.9.9\", \"os\": \"$(cat /usr/share/nimbus/version)\", \"path\": \"hearth-home-server-helper\", \"previous\": null}" > $P/part.json
  /usr/libexec/nimbus/hearth-home-server-helper alerts run | tail -1 | cut -c1-300 | sed 's/^/BOOT2-ran /'       # (its hourly timer does this)
  echo "BOOT2-timer $(systemctl is-enabled hearth-home-server-mirror-open.timer)"; alerts BOOT2; sync; systemctl poweroff ;;
3) sleep 90; look BOOT3; alerts BOOT3; rest BOOT3; systemctl show -p Result,ExecMainStatus hearth-home-server-mirror-open.service | tr '\n' ' ' | sed 's/^/BOOT3-unit /'; echo; sync; systemctl poweroff ;;
4)
  sleep 75; look BOOT4; btrfs device stats $S | grep -vc ' 0$' | sed 's/^/BOOT4-errors /'
  /usr/libexec/nimbus/hearth-home-server-helper alerts run >/dev/null; alerts BOOT4; rest BOOT4; sync; sleep 3
  python3 -c "
import os
f = os.open('$S/late.txt', os.O_CREAT | os.O_WRONLY); os.write(f, b'written as the power went'); os.fsync(f)
open('/proc/sysrq-trigger', 'w').write('o')" ;;
5) sleep 90; look BOOT5; alerts BOOT5; rest BOOT5; sync; systemctl poweroff ;;
6)
  sleep 75; look BOOT6; echo "BOOT6-late $(cat $S/late.txt 2>&1)"; btrfs scrub start -B $S 2>&1 | grep -i 'error' | sed 's/^/BOOT6-scrub /'
  btrfs filesystem show $S | grep -c devid | sed 's/^/BOOT6-drives /'; rest BOOT6; echo ALL-DONE; sleep 2; systemctl poweroff ;;
esac
JOB
ready
A=$W/first.img; B=$W/second.img; truncate -s 3G "$A"; truncate -s 4G "$B"
start 1 "$A" "$B"; a1=$(sum "$A"); b1=$(sum "$B")
start 2 "$A"; a2=$(sum "$A")
start 3 "$A"; a3=$(sum "$A"); b3=$(sum "$B")
start 4 "$A" "$B"; b4=$(sum "$B"); a4=$(sum "$A")
start 5 "$B"; b5=$(sum "$B")
start 6 "$A" "$B"
ann notice "all of it: $(grep -avE '^BOOT[0-9]-log' "$OUT/job.txt")"
for n in 2 3 5; do ann notice "start $n, the log: $(grep -a "^BOOT$n-log" "$OUT/job.txt" | cut -d' ' -f2-)"; done
ann notice "start 2, Hearth OS as it is today, the mirror without its second drive: open: $(v BOOT2-open); files: $(v BOOT2-files)"
same "$a1" "$a2" "after start 2"
want BOOT3-open '*ro,*degraded*' "start 3: opened by itself, to read only"
want BOOT3-files 'a letter *' "start 3: the files are there"
[ "$(v BOOT3-files | awk '{print $3}')" = "$(v BOOT3-files | awk '{print $5}')" ] || fail "start 3: the big file isn't right"
want BOOT3-write '*Read-only*' "start 3: nothing can be written"
want BOOT3-alerts '*missing*read only*' "start 3: Alerts says so"
want BOOT3-session '* tester *' "start 3: the PC starts and signs in"
case "$(v BOOT3-failed)" in *mirror*) fail "start 3: our service failed" ;; esac
same "$a1" "$a3" "after start 3"; same "$b1" "$b3" "the drive that was away"
case "$(v BOOT4-open)" in *rw,*) case "$(v BOOT4-open)" in *degraded*) fail "start 4: still open as half a mirror" ;; *) ann notice "start 4, both back: $(v BOOT4-open)" ;; esac ;; *) fail "start 4: not open to write: $(v BOOT4-open)" ;; esac
want BOOT4-write yes "start 4: writes again"; want BOOT4-errors 0 "start 4: no errors counted"; want BOOT4-alerts '[[]]' "start 4: Alerts is quiet again"
want BOOT5-open '*ro,*degraded*' "start 5, the other one missing after the power went: opened to read only"
want BOOT5-files 'a letter *' "start 5: the files are there"; want BOOT5-session '* tester *' "start 5: the PC starts and signs in"
same "$b4" "$b5" "after start 5"
want BOOT6-late 'written as the power went' "start 6: what was saved as the power went"; want BOOT6-drives 2 "start 6: both drives"
want BOOT6-scrub '*no errors*' "start 6: the two agree"
grep -q '^ALL-DONE' "$OUT/job.txt" || fail "it didn't get through all six starts"
exit $FAILED

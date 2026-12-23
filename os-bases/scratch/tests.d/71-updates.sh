#!/usr/bin/env bash
# Updates of the system from the Hearth Store: put on top, a broken one falls back, back and remove, files kept; the power
# going at several moments; a full disk; a stick that grows.   71-updates.sh OUT
# The power cuts stop the virtual PC dead. What it had handed to its disk stays: a real disk that loses writes it said it
# had finished isn't shown by this.
. "$(dirname "$0")/../install/vm.sh"
test_system
export SYSTEM="$w/system.sqfs"
part="$w/part"
fresh() { rm -rf "${w:?}/part"; mkdir -p "$part/usr/share/hearth"; }
rm -rf "${w:?}/store" "${w:?}/one" "${w:?}/two" "${w:?}/forged" "${w:?}/spoiled"
fresh; echo one > "$part/usr/share/hearth/test-part"; layer test-part 1 "$part"
fresh; echo two > "$part/usr/share/hearth/test-part"; layer test-part 2 "$part"
# a kernel (the same one: what's tested is that it's started from the update)
fresh; mkdir -p "$part/boot"; cp "$out/bzImage" "$part/boot/linux.efi"; layer kernel 99 "$part"
# one that can't start: its hearth-init ends at once, and the kernel stops
fresh; printf 'int main(void){return 1;}' > "$w/bad.c"; musl-gcc -static -o "$part/init" "$w/bad.c"; layer broken 1 "$part"
catalog test-part=1; cp -r "$w/store" "$w/one"
catalog test-part=2 kernel=99 broken=1; cp -r "$w/store" "$w/two"
cp -r "$w/two" "$w/forged"; sed -i 's/"serial": 1/"serial": 2/' "$w/forged/catalog.json"
cp -r "$w/two" "$w/spoiled"; printf x | dd of="$w/spoiled/test-part-2.sqfs" bs=1 seek=200 conv=notrunc status=none

DATA_MIB=1024 "$here/disk.sh" "$out" "$w/up.img" 'good=a' good 'hearth.test.run=/dev/vdb loglevel=4'
steps updates "$w/one" "$w/two" "$w/forged" "$w/spoiled" < <(cat <<'S'
f=/usr/share/hearth/test-part; now="$(cat $f 2>/dev/null)"; d=/home/hearth/Documents; n="$(cat $d/step 2>/dev/null || echo 0)"
echo "STEP $n: test-part is '${now}'"; hearth-update status
next() { echo $((n + 1)) > $d/step; sync; exit 10; }
case "$n" in
  0) echo kept > $d/file; echo kept > /etc/kept
     hearth-update install test-part --from /run/test/forged && exit 1; echo FORGED-LIST-REFUSED
     hearth-update install test-part --from /run/test/spoiled && exit 1; echo SPOILED-FILE-REFUSED
     hearth-update install test-part --from /run/test/one || exit 1; [ -e $f ] && exit 1; next ;;
  1) [ "$now" = one ] || exit 1; hearth-update install test-part kernel --from /run/test/two || exit 1; next ;;
  2) [ "$now" = two ] || exit 1; [ -f /boot/efi/hearth/g2/linux.efi ] || exit 1; hearth-update install broken --from /run/test/two || exit 1; next ;;
  3) [ "$now" = two ] || exit 1; hearth-update back || exit 1; next ;;
  4) [ "$now" = one ] || exit 1; hearth-update remove test-part || exit 1; next ;;
  5) [ -e $f ] && exit 1; [ "$(cat $d/file)" = kept ] && [ "$(cat /etc/kept)" = kept ] || exit 1; echo ALL-STEPS-DONE ;;
esac
S
)
"$here/run-disk.sh" "$w/up.img" "$w/updates" "$w/updates.steps" || fail "the steps of updating"
has updates FORGED-LIST-REFUSED; has updates SPOILED-FILE-REFUSED; has updates ALL-STEPS-DONE
has updates "the update in g3 didn't start: back to g2"; has updates 'UPDATE-FELL-BACK'

# ---- the power goes, at the update's own steps and at moments in between. It must start again every time, with your
# files, and with either the old or the new part, whole.
steps cut "$w/two" < <(cat <<'S'
echo "my files" > /home/hearth/Documents/precious; sync; echo CUT-READY
while true; do hearth-update install test-part kernel --from /run/test/two; sleep 0.5; hearth-update cancel; done
S
)
steps look < <(cat <<'S'
[ "$(cat /home/hearth/Documents/precious)" = "my files" ] || exit 1
now="$(cat /usr/share/hearth/test-part 2>/dev/null)"; case "$now" in ''|two) echo "WHOLE-AFTER-CUT '$now'" ;; *) exit 1 ;; esac
S
)
power_off_now() { # the run-disk.sh that started it: its virtual PC stops dead
  local pids q pid="$1"
  # only this test's own virtual PC (the one with this disk)
  pids=$(pgrep -f "qemu-system-x86_64.*file=$w/cut.img") || fail "couldn't find the virtual PC to cut its power"
  # shellcheck disable=SC2086
  kill -9 $pids || true
  wait "$pid" || true
  # it lets go of the disk only when it's gone altogether
  for q in $pids; do for _ in $(seq 400); do [ -e "/proc/$q" ] || break; sleep 0.05; done; done
}
cuts=0; new=0
for when in 'CUT-READY:0.05' 'CUT-READY:0.4' 'got and checked test-part:0' 'got and checked kernel:0' 'got and checked kernel:0.1' 'ready. restart to try it:0' 'nothing is waiting:0' 'CUT-READY:2.3' 'CUT-READY:3.1' 'CUT-READY:4.7'; do
  DATA_MIB=1024 "$here/disk.sh" "$out" "$w/cut.img" 'good=a' good 'hearth.test.run=/dev/vdb loglevel=4' >/dev/null
  mark="${when%:*}"; : > "$w/cut"
  "$here/run-disk.sh" "$w/cut.img" "$w/cut" "$w/cut.steps" & pid=$!
  for _ in $(seq 2400); do grep -aq "$mark" "$w/cut" && break; sleep 0.05; done
  grep -aq "$mark" "$w/cut" || fail "never got to '$mark'"
  sleep "${when##*:}"
  power_off_now $pid
  "$here/run-disk.sh" "$w/cut.img" "$w/after-cut" "$w/look.steps" || fail "it didn't start after the power went at '$when'"
  has after-cut WHOLE-AFTER-CUT; cuts=$((cuts + 1)); if grep -aq "WHOLE-AFTER-CUT 'two'" "$w/after-cut.txt"; then new=$((new + 1)); fi
  echo "cut at '$when': $(grep -ao "WHOLE-AFTER-CUT.*" "$w/after-cut.txt" | head -1)"
done
# both sides of the switch were really cut: some starts had to come up with the old one and some with the new one
[ "$new" -ge 1 ] && [ "$new" -lt "$cuts" ] || fail "$new of $cuts cuts started with the new part: the cuts didn't try both"

# ---- the power goes while a whole new system is written into the other slot: until it's completely there, the next start
# is the old one; after that it's the new one
steps whole "$w/system.sqfs" "$out/bzImage" < <(cat <<'S'
echo "my files" > /home/hearth/Documents/precious; sync
hearth-update apply /run/test/system.sqfs /run/test/bzImage; sleep 60
S
)
steps which < <(echo '[ "$(cat /home/hearth/Documents/precious)" = "my files" ] && hearth-update status || exit 1')
for when in 'putting the new system into:0.3:a' 'putting the new system into:1.2:a' 'wrote and checked:0:[ab]' 'ready. restart to try it:0.1:b'; do
  IFS=: read -r mark wait slot <<<"$when"
  "$here/disk.sh" "$out" "$w/cut.img" 'good=a' good 'hearth.test.run=/dev/vdb loglevel=4' >/dev/null
  # slot b starts with the test's steps too
  mtype -i "$w/cut.img@@1M" ::/hearth/b/cmdline | tr -d '\n' > "$w/line"; echo ' hearth.test.run=/dev/vdb loglevel=4' >> "$w/line"; mcopy -o -i "$w/cut.img@@1M" "$w/line" ::/hearth/b/cmdline
  : > "$w/cut"; "$here/run-disk.sh" "$w/cut.img" "$w/cut" "$w/whole.steps" & pid=$!
  for _ in $(seq 2400); do grep -aq "$mark" "$w/cut" && break; sleep 0.05; done
  grep -aq "$mark" "$w/cut" || fail "never got to '$mark'"
  sleep "$wait"; power_off_now $pid
  "$here/run-disk.sh" "$w/cut.img" "$w/after-cut" "$w/which.steps" || fail "it didn't start after the power went at '$when' (a whole system)"
  # The status is asked after the start was confirmed: the slot that's running. (Right after "wrote and checked" the new
  # system is whole and is marked to be tried a moment later: the power goes just before that or just after, so either is
  # right there. Run 51456855140 failed on this, though the PC had started from the new system with every file in place.)
  grep -q "^running slot $slot" <<<"$(said after-cut)" || fail "slot $slot should be running after '$when'"
  cuts=$((cuts + 1)); echo "cut at '$mark' + $wait s: slot $slot"
done

# ---- the disk completely full
"$here/disk.sh" "$out" "$w/full.img" 'good=a' good 'hearth.test.run=/dev/vdb loglevel=4'
steps full < <(cat <<'S'
d=/home/hearth/Documents
if [ -f $d/big ]; then echo STARTED-WITH-A-FULL-DISK; df -h /data; hearth-update status || exit 1; exit 0; fi
dd if=/dev/zero of=$d/big bs=1M 2>/dev/null; dd if=/dev/zero of=$d/more bs=512 2>/dev/null; df -h /data; sync; exit 10
S
)
"$here/run-disk.sh" "$w/full.img" "$w/full" "$w/full.steps" || fail "a full disk"
has full STARTED-WITH-A-FULL-DISK; has full DISK-NEARLY-FULL

# ---- a stick bigger than the image: your files get all of it, once
"$here/disk.sh" "$out" "$w/grow.img" 'good=a' good 'hearth.test.run=/dev/vdb loglevel=4'
: > "$w/yes"; mcopy -i "$w/grow.img@@1M" "$w/yes" ::/hearth/grow; truncate -s 60G "$w/grow.img"
steps grow < <(cat <<'S'
[ -f /home/hearth/again ] && { [ -e /boot/efi/hearth/grow ] && exit 1; echo STILL-BIG "$(df -m --output=size /data | tail -1)"; exit 0; }
df -h /data; : > /home/hearth/again; sync; exit 10
S
)
"$here/run-disk.sh" "$w/grow.img" "$w/grow" "$w/grow.steps" || fail "growing"
mb=$(grep -ao 'STILL-BIG.*' "$w/grow.txt" | head -1 | tr -dc '0-9'); [ "${mb:-0}" -gt 45000 ] || fail "the files area is ${mb:-?} MB of a 60 GB stick"
rm -f "${w:?}"/*.img "${w:?}"/*.steps
echo "updates put on top, kept, taken back and removed, a broken one fell back, a forged list and a spoiled file refused; started whole after $cuts power cuts ($new with the new part); started with a full disk; a stick's files area grew to $((mb / 1024)) GB"

#!/usr/bin/env bash
# hearth-boot, the program the PC's firmware starts, updating itself: a newer one is put beside it, tried once and kept; ones that
# don't work (ending at once, hanging, restarting the PC, damaged on the disk) give way to the one before by themselves; the power
# going at any moment, also on a drive that loses what it hadn't written yet; and using the start menu says nothing about Hearth.
#   76-start-program.sh OUT
. "$(dirname "$0")/../install/vm.sh"
test_system
export SYSTEM="$w/system.sqfs"
rustup target add x86_64-unknown-uefi >/dev/null 2>&1 || true
new="$w/new.efi"; { cat "$out/boot/BOOTX64.EFI"; printf 'a newer one'; } > "$new"        # (the same program; its bytes and its sum are others)
for b in ends hangs restarts; do rustc --edition 2021 --target x86_64-unknown-uefi -C panic=abort -O --cfg $b -A warnings -o "$w/$b.efi" "$here/install/test/bad-boot.rs" || fail "making the start program that $b"; done
cargo build -q --release --features test-panic --manifest-path "$here/boot/Cargo.toml" --target x86_64-unknown-uefi --target-dir "$w/panics" && cp "$w/panics/x86_64-unknown-uefi/release/hearth-boot.efi" "$w/panics.efi" || fail "making the start program that panics"
same() { # DISK: what the firmware starts is what the installer put there
  local f; for f in EFI/BOOT/BOOTX64.EFI; do rm -f "$w/now.efi"; mcopy -n -i "$1@@1M" "::/$f" "$w/now.efi"; cmp "$w/now.efi" "$out/boot/BOOTX64.EFI" || fail "$f isn't what it was"; done
}

# ---- a second serial line that's plugged in and nobody reads: the firmware writes there too and can't, and that never keeps the PC from starting
DATA_MIB=1024 "$here/disk.sh" "$out" "$w/sp.img" 'good=a' good 'hearth.test.run=/dev/vdb loglevel=4' >/dev/null
# (that line is filled up by the running Hearth first, until nothing more goes in: the next start has it full from its first letter)
fill='stty -F /dev/ttyS1 115200 2>/dev/null; timeout 8 head -c 3000000 /dev/zero > /dev/ttyS1; [ $? = 124 ] && echo THE-LINE-IS-FULL || { echo "NOT RIGHT: the second line still takes words"; exit 1; }'
steps deaf < <(echo "[ -f /home/hearth/again ] && { echo STARTED-UNHEARD; exit 0; }; $fill; : > /home/hearth/again; sync; exit 10")
unheard() { # NAME DISK STEPS: started with that second serial line; run-disk.sh's answer
  # (with room for a few signs only: the usual 200 KB took everything hearth-boot said, so nothing was ever refused and this showed nothing)
  local nobody r=0 room; rm -f "$w/deaf.sock"; room="$(sysctl -n net.core.wmem_default)"; sudo sysctl -qw net.core.wmem_default=4608
  python3 - "$w/deaf.sock" <<'P' &
import socket, sys, time
s = socket.socket(socket.AF_UNIX)
for _ in range(600):
    try: s.connect(sys.argv[1]); break
    except OSError: time.sleep(0.02)
time.sleep(400)
P
  nobody=$!
  SECONDS_MOST=900 "$here/run-disk.sh" "$2" "$w/$1" "$3" -serial mon:stdio -chardev "socket,id=deaf,path=$w/deaf.sock,server=on,wait=off" -serial chardev:deaf || r=$?
  sudo sysctl -qw net.core.wmem_default="$room"; kill $nobody 2>/dev/null || true; wait $nobody 2>/dev/null || true; return $r
}
unheard deaf "$w/sp.img" "$w/deaf.steps" || fail "a serial line nobody reads kept it from starting"
has deaf THE-LINE-IS-FULL; has deaf STARTED-UNHEARD; hasnt deaf PANIC; hasnt deaf 'a mistake of its own'
# ... and one that panics there says nothing through the line that refused (not even on the one that's read), and still gives way. (Its
# silence is also what shows that the line really refused: it speaks when nothing did, as in the steps further down.)
echo newer > "$w/panic"; mcopy -o -i "$w/sp.img@@1M" "$w/panic" ::/hearth/panic
steps mute "$w/panics.efi" < <(echo "[ -f /home/hearth/put ] || { $fill; }"; cat <<'S'
if [ ! -f /home/hearth/put ]; then hearth-update boot /run/test/panics.efi || exit 1; : > /home/hearth/put; sync; exit 10; fi
[ "$(hearth-update status --json | jq -r '.startProgram | [.running, .failed] | join(" ")')" = "a g1" ] && echo GAVE-WAY-UNHEARD || exit 1
S
)
unheard mute "$w/sp.img" "$w/mute.steps" || fail "a start program that panics with a serial line nobody reads"
has mute GAVE-WAY-UNHEARD; has mute 'trying the newer start program g1'; has mute THE-LINE-IS-FULL; hasnt mute 'a mistake of its own'

# ---- the firmware's own start program panics at every start: a few tries (the other system gets its turn), then the PC is off, never a loop
starts() { said "$1" | grep -c "Hearth's boot loader" || true; }
off_after() { # NAME PLACE STARTS: how often it starts before the PC is off
  local t=$SECONDS; echo "$2" > "$w/panic"; mcopy -o -i "$w/sp.img@@1M" "$w/panic" ::/hearth/panic
  SECONDS_MOST=400 "$here/run-disk.sh" "$w/sp.img" "$w/$1" && fail "$1: it started, though it panics"
  [ $((SECONDS - t)) -lt 390 ] || fail "$1: it never turned the PC off"
  [ "$(starts "$1")" = "$3" ] || fail "$1: it started $(starts "$1") times before the PC was off, not $3"
  has "$1" 'a mistake of its own'; has "$1" 'turning this PC off'; hasnt "$1" '[hearth-init]'; echo "$1: started $3 times, then off"
}
DATA_MIB=1024 "$here/disk.sh" "$out" "$w/sp.img" 'good=a\nbefore=b' good >/dev/null; mcopy -o -i "$w/sp.img@@1M" "$w/panics.efi" ::/EFI/BOOT/BOOTX64.EFI
off_after always-late late 3; has always-late "slot a didn't start twice: back to slot b"
off_after always-late-again late 1
off_after always-early early 1

# ---- a newer one, then one after the other that doesn't work
DATA_MIB=1024 "$here/disk.sh" "$out" "$w/sp.img" 'good=a' good 'hearth.test.run=/dev/vdb loglevel=4'
echo newer > "$w/panic"; mcopy -i "$w/sp.img@@1M" "$w/panic" ::/hearth/panic      # (only the one made to panic reads it)
steps program "$new" "$w/ends.efi" "$w/hangs.efi" "$w/restarts.efi" "$w/panics.efi" < <(cat <<'S'
d=/home/hearth/Documents; n="$(cat $d/step 2>/dev/null || echo 0)"; b=/boot/efi/hearth/boot
me=a; for x in $(cat /proc/cmdline); do case "$x" in hearth.loader=*) me="${x#*=}" ;; esac; done
echo "STEP $n: started by $me"; hearth-update status
next() { echo $((n + 1)) > $d/step; sync; exit 10; }
is() { [ "$me" = "$1" ] || { echo "NOT RIGHT: started by $me, not $1"; exit 1; }; }
put() { hearth-update boot "/run/test/$1.efi" || exit 1; }
case "$n" in
  0) is a; hearth-update boot /bin/hearth-update && exit 1; hearth-update boot /run/test/run.sh && exit 1; echo NOT-A-START-PROGRAM-REFUSED
     hearth-update boot back && exit 1; put new; next ;;
  1) is g1; [ "$(hearth-update status --json | jq -r '.startProgram.main + .startProgram.before')" = g1a ] || exit 1; echo NEWER-ONE-KEPT; put ends; next ;;
  2) is g1; put hangs; next ;;
  3) is g1; put restarts; next ;;
  4) is g1; put panics; next ;;
  5) is g1; put new; for f in $b/g*.efi; do [ "$f" = $b/g1.efi ] || printf x | dd of="$f" bs=1 seek=5000 conv=notrunc 2>/dev/null; done; next ;;
  6) is g1; put new; hearth-update cancel || exit 1; next ;;
  7) is g1; hearth-update boot back || exit 1; next ;;
  8) is a; hearth-update boot back; put new; next ;;
  9) case "$me" in g*) ;; *) is g ;; esac; ls -la $b; [ "$(ls $b/*.efi | wc -l)" -le 2 ] || { echo "NOT RIGHT: old ones pile up"; exit 1; }
     # the one that's used, spoiled where it lies: the next start goes on with the one the firmware has
     printf x | dd of="$b/$me.efi" bs=1 seek=5000 conv=notrunc 2>/dev/null; next ;;
  10) is a; echo ALL-STEPS-DONE ;;
esac
S
)
SECONDS_MOST=900 "$here/run-disk.sh" "$w/sp.img" "$w/program" "$w/program.steps" || fail "the steps of a newer start program"
for t in NOT-A-START-PROGRAM-REFUSED NEWER-ONE-KEPT ALL-STEPS-DONE 'trying the newer start program g1' 'this is the newer start program g1' "the start program g2 ended: going on with the one before it" \
  "the start program g3 didn't get Hearth to the screen: back to g1" "the start program g4 didn't get Hearth to the screen: back to g1" "stopped by a mistake of its own" "the start program g5 didn't get Hearth to the screen: back to g1" "the start program g6 isn't whole: going on with the one before it" 'LOADER-FELL-BACK'; do has program "$t"; done
same "$w/sp.img"

# ---- the start menu: turning off from it, again and again, is no reason to go back to an older start program or an older system
DATA_MIB=1024 "$here/disk.sh" "$out" "$w/sp.img" 'good=b\nbefore=a' good '' >/dev/null
mtype -i "$w/sp.img@@1M" ::/hearth/b/cmdline | tr -d '\n' > "$w/line"; echo ' hearth.test.run=/dev/vdb loglevel=4' >> "$w/line"; mcopy -o -i "$w/sp.img@@1M" "$w/line" ::/hearth/b/cmdline
steps one "$new" < <(cat <<'S'
me=a; for x in $(cat /proc/cmdline); do case "$x" in hearth.loader=*) me="${x#*=}" ;; esac; done
hearth-update status; hearth-update status --json
if [ ! -f /home/hearth/put ]; then hearth-update boot /run/test/new.efi || exit 1; : > /home/hearth/put; sync; exit 10; fi
[ "$me" = g1 ] && [ "$(hearth-update status --json | jq -r '.running.entry')" = b ] || exit 1
echo STILL-THE-SAME-ONES
S
)
"$here/run-disk.sh" "$w/sp.img" "$w/one" "$w/one.steps" || fail "a newer start program on slot b"
for i in 1 2 3; do
  : > "$w/menu$i"
  ( for _ in $(seq 200); do printf ' '; sleep 0.2; grep -aq 'what should start' "$w/menu$i" && break; done; sleep 2; printf '\033[A'; sleep 1; printf '\r'; sleep 20 ) \
    | "$here/run-disk.sh" "$w/sp.img" "$w/menu$i" || true
  has "menu$i" 'picked: Turn off'; hasnt "menu$i" 'starting slot'; has "menu$i" 'this is the newer start program g1'
done
"$here/run-disk.sh" "$w/sp.img" "$w/after-menu" "$w/one.steps" || fail "after turning off from the start menu three times it isn't the same Hearth any more"
has after-menu STILL-THE-SAME-ONES; hasnt after-menu 'back to'
echo "turned off from the start menu three times: still the same start program and system"

# ---- the power goes at any moment while it's put in and tried, together with a system update: the virtual PC's every write is
# kept, and the disk is put together as each cut could have left it, also when the drive lost what it hadn't written yet
part="$w/part"; rm -rf "${w:?}/part" "${w:?}/store"; mkdir -p "$part/usr/share/hearth"; echo two > "$part/usr/share/hearth/test-part"; layer test-part 2 "$part"
rm -rf "${w:?}/part"; mkdir -p "$part/boot"; cp "$out/bzImage" "$part/boot/linux.efi"; layer kernel 99 "$part"
rm -rf "${w:?}/part"; mkdir -p "$part/boot"; cp "$new" "$part/boot/hearth-boot.efi"; layer hearth-boot 2 "$part"
catalog test-part=2 kernel=99 hearth-boot=2
DATA_MIB=1024 "$here/disk.sh" "$out" "$w/before.img" 'good=a' good 'hearth.test.run=/dev/vdb loglevel=4' >/dev/null
steps all "$w/store" < <(cat <<'S'
if [ ! -f /home/hearth/Documents/precious ]; then
  echo "my files" > /home/hearth/Documents/precious; sync
  hearth-update install test-part kernel hearth-boot --from /run/test/store || exit 1; exit 10
fi
hearth-update status --json | jq -c . ; [ "$(hearth-update status --json | jq -r '[.running.entry, .startProgram.main, .startProgram.version, .versions["hearth-boot"]] | join(" ")')" = "g1 g1 2 2" ] || exit 1
[ "$(cat /usr/share/hearth/test-part)" = two ] || exit 1; echo BOTH-UPDATED
S
)
cp --sparse=always "$w/before.img" "$w/writes.img"
WRITES="$w/writes.log" "$here/run-disk.sh" "$w/writes.img" "$w/all" "$w/all.steps" || fail "a system update and a start program from the Store at once"
has all BOTH-UPDATED; same "$w/writes.img"
ls -la "$w/writes.log" | cut -c1-200
rm -f "$w"/cut-*.img; python3 "$here/install/powercut.py" "$w/before.img" "$w/writes.log" --made 7 "$w" > "$w/powercut.txt" 2>&1 || fail "a power cut that leaves a PC that can't start"
cat "$w/powercut.txt"
# (and it can tell: the same writes on a drive nothing had ever been told to keep)
NO_FLUSH=1 python3 "$here/install/powercut.py" "$w/before.img" "$w/writes.log" > "$w/powercut-check.said" 2>&1 && fail "the look for disks that can't start finds none even without a single flush"
grep -m3 WRONG "$w/powercut-check.said" | sed 's/WRONG/found, as it should without flushes:/' || fail "$(tail -3 "$w/powercut-check.said")"
# some of those disks, really started
steps whole < <(cat <<'S'
now="$(cat /usr/share/hearth/test-part 2>/dev/null)"; case "$now" in ''|two) ;; *) exit 1 ;; esac
hearth-update status; echo "STARTED-AFTER-CUT '$now'"
S
)
n=0; for d in "$w"/cut-*.img; do
  "$here/run-disk.sh" "$d" "$w/after-cut" "$w/whole.steps" || fail "it didn't start after a power cut ($(basename "$d"))"
  has after-cut STARTED-AFTER-CUT; same "$d"; n=$((n + 1)); echo "$(basename "$d"): $(said after-cut | grep -aoE "STARTED-AFTER-CUT.*|start program .*" | tr '\n' ' ')"; rm -f "$d"
done
[ $n -ge 3 ] || fail "only $n of those disks were started"
rm -f "${w:?}"/*.img "${w:?}"/*.steps "${w:?}/writes.log"
echo "the start program updates itself: a newer one is kept; five kinds that don't work, and a spoiled one, go back by themselves; the firmware's own is never written to; $(head -1 "$w/powercut.txt"); $n of them really started; turning off from the start menu three times changes nothing; one that panics at every start ends with the PC off, never a loop"

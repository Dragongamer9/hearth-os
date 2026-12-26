#!/usr/bin/env bash
# The power going right after any write to the start-up partition, on one made as a real PC's (by the installer): while Hearth is installed,
# while a whole new system is put on, tried and gone back from, and while Hearth Recovery puts it right. On FAT a file that was just moved to
# its name is empty until its entry is written (found on the stick's log). So at every moment, with what was still on its way to the drive there,
# not there or partly there: what's to be started is whole, by size and by content; and some of those drives are started for real.   85-start-partition-cuts.sh OUT
BIG=1
. "$(dirname "$0")/../install/vm.sh"
tiny_system
SYSTEM="$w/tiny.sqfs" "$here/disk.sh" "$out" "$w/usb.img" 'good=a' empty 'hearth.stick=1 hearth.test.run=/dev/vdb loglevel=4'
pc="$w/sp.img" v="$w/sp.vars"; rm -f "$pc" "$v" "$w"/cut-*.img; truncate -s 64G "$pc"
stick() { # NAME WRITES: from the stick, every write to the PC's drive kept
  # (a start-up list of its own: the one an installing wrote starts the PC's drive, not the stick)
  : > "$2"; rm -f "$w/sp-stick.vars"; SECONDS_MOST=1200 VARS="$w/sp-stick.vars" "$here/run-disk.sh" "$w/usb.img" "$w/$1" "" -drive "file=$w/$1.steps,format=raw,if=virtio,readonly=on" \
    -blockdev "driver=blklogwrites,node-name=t,file.driver=file,file.filename=$pc,log.driver=file,log.filename=$2,log-sector-size=512" -device virtio-blk-pci,drive=t,serial=THEPC,addr=0x1c,request-merging=off; }
rm -f "$w/sp-stick.vars"
steps started < <(echo '[ "$(cat /proc/sys/kernel/hostname)" = sams-pc ] || exit 1; hearth-update status; [ -d /home/sam ] && [ "$(cat /home/sam/mine 2>/dev/null || echo mine)" = mine ] && echo STARTED-AFTER-A-CUT')
try_cuts() { # NAME: starts the drives powercut.py made
  local d n=0; for d in "$w"/cut-*.img; do [ -e "$d" ] || continue
    "$here/run-disk.sh" "$d" "$w/$1-cut" "$w/started.steps" || fail "$1: it didn't start after a power cut ($(basename "$d"))"; has "$1-cut" STARTED-AFTER-A-CUT; n=$((n + 1)); rm -f "$d"; done
  echo "$1: $n of those drives really started"; [ "$n" -ge "$2" ] || fail "$1: only $n were started"; }
look() { # NAME RULE BEFORE WRITES AFTER MADE
  rm -f "$w"/cut-*.img; RULE="$2" AFTER="$5" python3 "$here/install/powercut.py" "$3" "$4" --made "$6" "$w" > "$w/$1.txt" 2>&1 || { cat "$w/$1.txt"; fail "$1: a power cut that leaves a PC that can't start: $(grep -m2 WRONG "$w/$1.txt")"; }
  cat "$w/$1.txt"; }

# ---- installing
steps sp-put < <(echo 'hearth-install run < /run/test/plan.json')
echo '{"mode":"whole","disk":"/dev/vdc","id":"|THEPC|134217728","user":{"name":"sam","full":"Sam","password":"correct horse"},"hostname":"sams-pc","timezone":"UTC","signin":"start","kargs":["console=ttyS0","hearth.test=1","hearth.test.run=/dev/vdb"]}' > "$w/sp-put.d/plan.json"; pack sp-put
cp --sparse=always "$pc" "$w/before.img"; stick sp-put "$w/writes.log" || fail "installing (the list of writes: $(du -m "$w/writes.log" | cut -f1) MB; $(said sp-put | grep -a "I/O error" | head -2 | tr "\n" " " || true))"
look installing install "$w/before.img" "$w/writes.log" "$pc" 2; rm -f "$w"/cut-*.img "$w/writes.log" "$w/before.img"
"$here/run-disk.sh" "$pc" "$w/sp-first" "$w/started.steps" || fail "starting it"

# ---- a whole new system into the other slot, tried and kept; then back
rm -rf "${w:?}/whole"; mkdir -p "$w/whole"; cp "$w/tiny.sqfs" "$w/whole/system.sqfs"; cp "$out/bzImage" "$w/whole/linux.efi"
steps sp-new "$w/whole" < <(cat <<'S'
n="$(cat /data/system/step 2>/dev/null || echo 0)"; next() { echo $((n + 1)) > /data/system/step; sync; exit 10; }; slot="$(hearth-update status --json | jq -r .running.slot)"
echo "STEP $n on $slot"
case "$n" in
  0) [ "$slot" = a ] || exit 1; echo mine > /home/sam/mine; hearth-update apply /run/test/whole/system.sqfs /run/test/whole/linux.efi || exit 1; next ;;
  1) [ "$slot" = b ] || exit 1; hearth-update back || exit 1; next ;;
  2) [ "$slot" = a ] && echo THERE-AND-BACK ;;
esac
S
)
grep -n '"apply"' "$here/init/src/bin/hearth-update.rs" | head -2
cp --sparse=always "$pc" "$w/before.img"
WRITES="$w/writes.log" SECONDS_MOST=1200 VARS="$w/sp.vars" "$here/run-disk.sh" "$pc" "$w/sp-new" "$w/sp-new.steps" || fail "a whole new system and back"; has sp-new THERE-AND-BACK
look updating main "$w/before.img" "$w/writes.log" "$pc" 5; try_cuts updating 3; rm -f "$w/writes.log" "$w/before.img"

# ---- Hearth Recovery puts the system on again, on a PC that still starts: at no moment may that end
steps sp-mend < <(echo 'hearth-recovery update /dev/vdc4 && echo MENDED')
# (an older start program in both places, so that it's written)
printf 'x' > "$w/x"; for f in EFI/BOOT/BOOTX64.EFI EFI/Hearth/hearth-boot.efi; do mcopy -n -i "$pc@@1M" "::/$f" "$w/older.efi" 2>/dev/null; cat "$w/x" >> "$w/older.efi"; mcopy -o -i "$pc@@1M" "$w/older.efi" "::/$f"; rm -f "$w/older.efi"; done
cp --sparse=always "$pc" "$w/before.img"; stick sp-mend "$w/writes.log" || fail "Recovery"; has sp-mend "started from the USB stick"; has sp-mend MENDED
look mending mend "$w/before.img" "$w/writes.log" "$pc" 4; try_cuts mending 1
"$here/run-disk.sh" "$pc" "$w/sp-last" "$w/started.steps" || fail "after Recovery"; has sp-last STARTED-AFTER-A-CUT
# ---- a kernel cut off in the middle (it still begins right), in one system, then in the other: seen, and the other one starts; in both: still tried
for s in a b; do
  mcopy -n -i "$pc@@1M" "::/hearth/$s/linux.efi" "$w/k-$s"; head -c 6000000 "$w/k-$s" > "$w/k-half"; mcopy -o -i "$pc@@1M" "$w/k-half" "::/hearth/$s/linux.efi"
  "$here/run-disk.sh" "$pc" "$w/sp-half-$s" "$w/started.steps" || fail "it doesn't start with half a kernel in system $s"; has "sp-half-$s" STARTED-AFTER-A-CUT
  mcopy -o -i "$pc@@1M" "$w/k-$s" "::/hearth/$s/linux.efi"; done
cat "$w"/sp-half-?.txt | grep -c "kernel isn't whole" | grep -qx 0 && fail "half a kernel isn't noticed"
grep -h "kernel isn't whole" "$w"/sp-half-?.txt | sort | uniq -c
rm -f "$w"/k-?  "$w/k-half"
said_() { head -1 "$w/$1.txt"; }
rm -f "${w:?}"/{sp,usb,before}.img "${w:?}/writes.log" "${w:?}/tiny.sqfs" "${w:?}"/*.steps; rm -rf "${w:?}/whole"
echo "the start-up partition at every moment of installing ($(said_ installing)), of a whole new system and back ($(said_ updating)), and of Recovery ($(said_ mending)): what starts is whole each time, never empty"

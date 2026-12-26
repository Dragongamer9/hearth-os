#!/usr/bin/env bash
# The power going at any moment of the move beside Hearth OS on Debian (init/src/moving.rs): at each of them the drive can be read, every
# file of Debian's and everybody's is what it was, and Debian starts; from there the move goes on to its end, or is undone.   82-move-power-cuts.sh OUT
BIG=1
. "$(dirname "$0")/../install/vm.sh"; . "$(dirname "$0")/../install/vm-move.sh"
if [ "${2:-}" = look ]; then # (movecut.py asks this for every moment)   82-move-power-cuts.sh OUT look IMG NUMBER WORDS
  img="$3" n="$4"; mkdir -p "$w/at"; l="$(sudo losetup -fP --show "$img")"; ok=0
  sudo mount -o ro,subvolid=5 "${l}p3" "$w/at" && (cd "$w/at" && sudo sha256sum --quiet -c "$w/files") && ok=1
  mountpoint -q "$w/at" && sudo umount "$w/at"
  # (its log is played back by an ordinary opening, as Debian's start does, before it's checked)
  [ "$ok" = 1 ] && { sudo mount -o subvolid=5 "${l}p3" "$w/at" && sudo umount "$w/at" && sudo btrfs check --readonly "${l}p3" > "$w/check.txt" 2>&1 || { tail -15 "$w/check.txt"; ok=0; }; }
  sudo losetup -d "$l"; [ "$ok" = 1 ] || exit 1
  [ $((n % 3)) = 1 ] || exit 0
  # some of them for real: Debian starts, and the move is finished, or undone
  v="$w/cut.vars"; cp "$w/pc.vars" "$v"
  debian_starts "cut$n-deb" "$img" "$v"
  if [ $((n % 6)) = 1 ]; then
    from_stick "cut$n-run" "$img" run "$v" || fail "going on after $5"; has "cut$n-run" '"entry":true'
    start_it "cut$n-new" "$img" new "$v" || fail "the new Hearth, after $5"; has "cut$n-new" NEW-STARTED; debian_starts "cut$n-end" "$img" "$v"
  else
    from_stick "cut$n-undo" "$img" undo "$v" || { grep -q 'nothing was moved on this drive' "$w/cut$n-undo.txt" || fail "undoing after $5"; }
    sfdisk -d "$img" | grep -v '^device' | sed "s#$img##" | diff "$w/table.before" - || fail "the partitions, undone after $5"
    # (both copies of the table: the drive's first and last one say the same)
    if grep -q '^UNDONE' "$w/cut$n-undo.txt"; then cmp <(dd if="$img" bs=512 skip=2 count=32 status=none) <(tail -c $((33 * 512)) "$img" | head -c $((32 * 512))) || fail "the table's spare copy, undone after $5"; fi
    debian_starts "cut$n-end" "$img" "$v"
  fi
  exit 0
fi
tiny_system
SYSTEM="$w/tiny.sqfs" "$here/disk.sh" "$out" "$w/stick.img" 'good=a' empty 'hearth.stick=1 hearth.test.run=/dev/vdb loglevel=4'
"$here/install/debian-disk.sh" "$out" "$w/pc.img"; pc="$w/pc.img"; v="$w/pc.vars"; rm -f "$v"
move_steps; steps new < <(echo '[ "$(cat /home/sam/Documents/letter)" = "Dear Mom" ] && [ "$(cat /proc/sys/kernel/hostname)" = sams-tower ] && echo NEW-STARTED')
sfdisk -d "$pc" | grep -v '^device' | sed "s#$pc##" > "$w/table.before"
debian_starts deb "$pc" "$v"
mkdir -p "$w/at"; l="$(sudo losetup -fP --show "$pc")"; sudo mount -o ro,subvolid=5 "${l}p3" "$w/at"
(cd "$w/at" && sudo find root home -type f -exec sha256sum {} +) > "$w/files"; sudo umount "$w/at"; sudo losetup -d "$l"; echo "$(wc -l < "$w/files") files to compare"
cp --sparse=always "$pc" "$w/before.img"
from_stick move "$pc" run "$v.moved" "$w/writes" || fail "the move (the list of writes: $(du -m "$w/writes" | cut -f1) MB; $(said move | grep -a "I/O error" | head -2 | tr "\n" " "))"; has move MOVED; echo "$(du -m "$w/writes" | cut -f1) MB of writes"
rm -f "$pc"
python3 "$here/install/movecut.py" "$w/before.img" "$w/writes" 24 "$w" bash "$0" "$out" look || { echo "FAILED: a power cut (which, and why, is above)"; exit 1; }
rm -f "${w:?}"/{before,kept,stick}.img "${w:?}/writes" "${w:?}/tiny.sqfs" "${w:?}"/*.steps
echo "the power gone at 24 moments of the move: Debian's drive readable and every file the same each time; a third of them started for real, then the move finished or undone"

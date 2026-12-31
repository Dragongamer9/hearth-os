#!/usr/bin/env bash
# The page that looks at Hearth OS on Debian before the move (docs/mockups/move-from-debian/2-the-look.png) used on the stick by hand: put beside with a
# controller alone, started, and taken out with a finger alone; the partitions and every file are what they were.   90-look-by-hand.sh OUT
. "$(dirname "$0")/../install/vm.sh"; . "$(dirname "$0")/../install/vm-move.sh"
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1 tesseract-ocr netpbm python3-virt-firmware; do sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
sudo modprobe vgem 2>/dev/null || true; sudo udevadm settle || true; sudo chmod 666 /dev/dri/* 2>/dev/null || true
rustup target add x86_64-unknown-linux-musl >/dev/null 2>&1; rustc --edition 2024 -O --target x86_64-unknown-linux-musl -o "$w/hands.img" "$here/install/test/hands.rs"; truncate -s 8M "$w/hands.img"
test_system; SYSTEM="$w/system.sqfs" HEARTH_REAL=1 "$here/disk.sh" "$out" "$w/stick.img" 'good=a' empty 'console=ttyS0 hearth.test.shell=ttyS1 hearth.desktop=before'
# (as on a PC whose first Hearth OS was put on by Fedora's installer: its partitions haven't Hearth's names. The owner's laptop was offered only "erase it all")
NAMES=fedora "$here/install/debian-disk.sh" "$out" "$w/pc.img"; sfdisk -d "$w/pc.img" | grep -v '^device' | sed "s#$w/pc.img##" > "$w/table.before"
move_steps; cp /usr/share/OVMF/OVMF_VARS_4M.fd "$w/look.fd"; debian_starts deb0 "$w/pc.img" "$w/look0.fd"
f=0; for how in pad touch; do
  (cd "$w" && timeout 2400 python3 "$here/session/drive_move.py" "$how" stick.img pc.img look.fd hands.img 'correct horse') 2>&1 | tee "$w/look-$how.txt" || true
  grep -q "^drive_move $how: everything worked" "$w/look-$how.txt" || { echo "FAILED: with a $how"; grep -a WRONG "$w/look-$how.txt" | cut -c1-700 | head -6; f=1; break; }
done
[ $f = 0 ] || exit 1
sfdisk -d "$w/pc.img" | grep -v '^device' | sed "s#$w/pc.img##" | diff "$w/table.before" - || fail "the partitions aren't what they were"
rm -f "${w:?}"/{pc,stick,hands}.img; echo "looked at from the stick, put beside with a controller alone and taken out with a finger alone; both Hearths started as the page says; partitions and files as before"

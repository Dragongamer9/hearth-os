#!/usr/bin/env bash
# The move's pages for real, with a screen, a controller and a finger, in a PC that moved here from Hearth OS on Debian (session/moved_pages.py): keep this one; then
# people's files gone: a page instead of the sign-in, and from it Debian starts again in the very same PC, with every file as it was.   89-move-pages.sh OUT
. "$(dirname "$0")/../install/vm.sh"; . "$(dirname "$0")/../install/vm-move.sh"
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1 tesseract-ocr netpbm; do sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
sudo modprobe vgem 2>/dev/null || true; sudo udevadm settle || true; sudo chmod 666 /dev/dri/* 2>/dev/null || true
test_system; export USED=1
rustup target add x86_64-unknown-linux-musl >/dev/null 2>&1; rustc --edition 2024 -O --target x86_64-unknown-linux-musl -o "$w/hands.img" "$here/install/test/hands.rs"; truncate -s 8M "$w/hands.img"
SYSTEM="$w/system.sqfs" "$here/disk.sh" "$out" "$w/stick.img" 'good=a' empty 'hearth.stick=1 hearth.test.run=/dev/vdb loglevel=4'
"$here/install/debian-disk.sh" "$out" "$w/pc.img"; pc="$w/pc.img"; v="$w/pc.vars"; rm -f "$v"
move_steps; debian_starts deb0 "$pc" "$v"
steps try < <(echo "hearth-move look | jq -c '.systems[0] | {disk, id, uuid, kargs: [\"console=ttyS0\", \"hearth.test.shell=ttyS1\", \"hearth.desktop=before\"]}' > /run/plan; hearth-move run < /run/plan && echo MOVED")
from_stick move "$pc" try "$v" || fail "the move"; has move MOVED
(cd "$w" && timeout 1800 python3 "$here/session/moved_pages.py" "$pc" "$v" 'correct horse' hands.img) 2>&1 | tee "$w/used.txt" || true
cp "$w"/hearth-scratch-{moved-keep,files-missing}.png "$out/" 2>/dev/null || true
grep -q '^moved pages: everything worked' "$w/used.txt" || { grep -a "WRONG" "$w/used.txt" | cut -c1-900 | head -8; echo "FAILED: the move's pages"; exit 1; }
rm -f "${w:?}"/{pc,stick}.img "${w:?}"/*.steps
echo "keep this one, try again and go back, with a controller and with a finger: $(grep -c ' ok ' "$w/used.txt") things looked at, and Debian starts from the page for files that can't be opened"

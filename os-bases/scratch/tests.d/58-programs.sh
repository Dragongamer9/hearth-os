#!/usr/bin/env bash
# The programs controls start (programs/README.md): their words are the ones Hearth's helpers read, and a normal person uses them on the
# desktop of a virtual PC with a USB stick (programs/test/person.py).   58-programs.sh OUT
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"
python3 -B "$here/../../hosts/linux/test/test_scratch_programs.py" || exit 1
drives() {
  rm -f programs-*.img; truncate -s 12G programs-disk.img; truncate -s 300M programs-stick.img
  printf 'label: gpt\nstart=2048, size=25161728, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, name="HEARTH-DATA"\n' | sfdisk -q programs-disk.img
  mkfs.ext4 -q -F -L HEARTH-DATA -E offset=1048576 programs-disk.img 12580864k
  printf 'label: dos\nstart=2048, type=c\n' | sfdisk -q programs-stick.img
  mkfs.vfat -F 32 -n "FROM SHOP" --offset 2048 programs-stick.img 306176 >/dev/null
}
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1 tesseract-ocr netpbm; do
  sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
sudo modprobe vgem 2>/dev/null || true; sudo udevadm settle 2>/dev/null || true; sudo chmod 666 /dev/dri/* 2>/dev/null
[ -e /dev/dri/renderD128 ] || { echo "WRONG: no render node on this machine: the desktop couldn't be tried"; exit 1; }
# (75: QEMU itself says its card stopped drawing. Everything again on a fresh virtual PC then, and only then: about one
# in three does. What passes is always one whole try with nothing wrong; a card that breaks four times is red.)
for try in 1 2 3 4; do
  drives; timeout 1500 python3 "$here/programs/test/person.py" "$out" programs-disk.img programs-stick.img; c=$?
  [ $c = 75 ] || break; echo "the virtual card broke (try $try)"
done
[ $c != 75 ] || echo "WRONG: the build machine's virtual card broke four times: the programs weren't tried"
rm -f programs-*.img; exit $c

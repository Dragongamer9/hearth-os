#!/usr/bin/env bash
# Mantel used by mouse and keyboard in a virtual PC with a 3D card (the build machine's, lent to it), and pictured (qt/use.py).
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1 tesseract-ocr; do
  sudo apt-get install -y -qq "$p" >/dev/null 2>apt.err || echo "couldn't install $p: $(grep '^E:' apt.err | head -2)"; done
sudo modprobe vgem 2>/dev/null || true; sudo udevadm settle 2>/dev/null || true; sudo chmod 666 /dev/dri/* 2>/dev/null
[ -e /dev/dri/renderD128 ] || { echo "WRONG: no render node on this machine: Mantel couldn't be tried"; exit 1; }
d=qt-disk.img; rm -f $d; truncate -s 40G $d
printf 'label: gpt\nstart=2048, size=83881984, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, name="HEARTH-DATA"\n' | sfdisk -q $d
mkfs.ext4 -q -F -L HEARTH-DATA -E offset=1048576 $d 41940992k
timeout 3600 python3 "$here/qt/use.py" "$out" $d; c=$?
rm -f $d; exit $c

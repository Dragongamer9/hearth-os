#!/usr/bin/env bash
# (only on hearth/stick-try) qt/start_again.py with the drives it needs.   start-again.sh OUT kernel|stick MINUTES
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1 tesseract-ocr; do
  sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
sudo modprobe vgem 2>/dev/null || true; sudo udevadm settle 2>/dev/null || true; sudo chmod 666 /dev/dri/* 2>/dev/null
[ -e /dev/dri/renderD128 ] || { echo "WRONG: no render node on this machine"; exit 1; }
if [ "$2" = kernel ]; then
  # as 34-qt-day.sh and 52-store.sh make them for store-home
  d=day-disk.img.new; truncate -s 40G $d; truncate -s 8G home-drive.img.new
  printf 'label: gpt\nstart=2048, size=83881984, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, name="HEARTH-DATA"\n' | sfdisk -q $d
  mkfs.ext4 -q -F -L HEARTH-DATA -E offset=1048576 $d 41940992k || exit 1
  exec python3 "$here/qt/start_again.py" kernel "$out" day-disk.img home-drive.img "$3"
fi
HEARTH_REAL=1 "$here/disk.sh" "$out" again-stick.img 'good=a' empty 'console=ttyS0 hearth.test.shell=ttyS1' || { echo "WRONG: no stick"; exit 1; }
rm -f "$out/system-real.sqfs"; truncate -s 64G again-empty.img; df -h . | tail -1
exec python3 "$here/qt/start_again.py" stick again-stick.img again-empty.img again.vars "$3"

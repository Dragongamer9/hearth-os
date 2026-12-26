#!/usr/bin/env bash
# Switch to Game Mode and back (games/switch.py), in a virtual PC with a screen that draws in 3D, as in 30-session.sh.
set -euo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl libgl1-mesa-dri libegl1 libgbm1 netpbm tesseract-ocr; do
  sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
sudo modprobe vgem 2>/dev/null || true; sudo udevadm settle 2>/dev/null || true; sudo chmod 666 /dev/dri/* 2>/dev/null || true
[ -e /dev/dri/renderD128 ] || { echo "WRONG: no render node on this machine: the desktop couldn't be tried"; exit 1; }
mkdir -p gm-drive/t; bash "$here/games/tests/lavapipe.sh" "$out" gm-drive/t; rm -rf gm-drive/t/lvp32; sudo apt-get install -y -qq libx11-dev >/dev/null; for p in xwin xpicture; do gcc -o gm-drive/t/$p "$here/games/tests/$p.c" -lX11; done; chmod -R a+rX gm-drive
truncate -s 1500M gm-games.img; mkfs.ext4 -q -L GAMESTEST -d gm-drive gm-games.img
truncate -s 4G gm-data.img
printf 'label: gpt\nstart=2048, size=8384512, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, name="HEARTH-DATA"\n' | sfdisk -q gm-data.img
mkfs.ext4 -q -F -L HEARTH-DATA -E offset=1048576 gm-data.img 1048064k
r=0; timeout 3000 python3 "$here/games/switch.py" "$out" gm-data.img gm-games.img || r=$?
rm -rf gm-drive gm-games.img gm-data.img; exit $r

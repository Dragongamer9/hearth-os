#!/usr/bin/env bash
# Brackhorn Desktop, the desktop people get: signed in to and used, on a graphics card without 3D (with a second screen plugged in) and on one
# with it (session/brackhorn_desk.py). The other tests use the desktop from before (session/pc.py: hearth.desktop=before).   31-brackhorn-desktop.sh OUT
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"
if [ -d "$out/root" ] && [ ! -x "$out/root/usr/lib/brackhorn/brackhorn" ]; then echo "WRONG: Brackhorn Desktop isn't in this build"; exit 1; fi
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1 tesseract-ocr netpbm; do
  sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
sudo modprobe vgem 2>/dev/null; sudo udevadm settle 2>/dev/null; sudo chmod 666 /dev/dri/* 2>/dev/null
fail=0
for how in soft card; do
  echo "== Brackhorn Desktop, $how"
  timeout 1500 python3 "$here/session/brackhorn_desk.py" "$out" "$how" || fail=1
  rm -f d.img qmp.sock
done
exit $fail

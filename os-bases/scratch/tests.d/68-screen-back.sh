#!/usr/bin/env bash
# The picture is there again after sleeping and after the screen was unplugged, and so are Mantel's own windows, on Firebox and on stock labwc (session/screen_back.py).
#   68-screen-back.sh OUT [std|virtio|std:windows ...]
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1 tesseract-ocr netpbm; do
  sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
sudo modprobe vgem 2>/dev/null; sudo udevadm settle 2>/dev/null; sudo chmod 666 /dev/dri/* 2>/dev/null
[ -e /dev/dri/renderD128 ] || { echo "WRONG: no render node on this machine: Firebox couldn't be tried"; exit 1; }
bad=0
shift; for try in ${*:-${SCREEN_TRIES:-std virtio std:windows}}; do card=${try%%:*}; what=${try#$card}
  rm -f back.img; DATA_MIB=3072 "$here/disk.sh" "$out" back.img 'good=a' empty || exit 1
  at=$((2048 * 512)); mcopy -n -i "back.img@@$at" ::/hearth/a/cmdline back.cmd || exit 1
  sed 's/hearth.test=1//; s/$/ hearth.test.shell=ttyS1 hearth.desktop=before/' back.cmd | tr -d '\n' > back.new && mcopy -o -i "back.img@@$at" back.new ::/hearth/a/cmdline || exit 1
  cp /usr/share/OVMF/OVMF_VARS_4M.fd back.vars; rm -f back.cmd
  timeout 5400 python3 "$here/session/screen_back.py" back.img back.vars "$card" ${what:+windows} || bad=1
done
rm -f back.img; [ "$bad" = 0 ] && echo "the picture comes back after sleeping and after the screen was unplugged, on Firebox and on labwc"; exit "$bad"

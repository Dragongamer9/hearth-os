#!/usr/bin/env bash
# A long day in an hour: sleeping, plugging in and out, signing out and in, too little memory, a full disk (session/soak.py).
#   67-soak.sh OUT      (SOAK_ROUNDS: how many rounds, 12)
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1 tesseract-ocr netpbm; do
  sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
sudo modprobe vgem 2>/dev/null; sudo udevadm settle 2>/dev/null; sudo chmod 666 /dev/dri/* 2>/dev/null
[ -e /dev/dri/renderD128 ] || { echo "WRONG: no render node on this machine: Firebox couldn't be tried"; exit 1; }
DATA_MIB=6144 "$here/disk.sh" "$out" soak.img 'good=a' empty || exit 1
at=$((2048 * 512)); mcopy -n -i "soak.img@@$at" ::/hearth/a/cmdline soak.cmd || exit 1
sed 's/hearth.test=1//; s/$/ hearth.test.shell=ttyS1 hearth.desktop=before/' soak.cmd | tr -d '\n' > soak.new && mcopy -o -i "soak.img@@$at" soak.new ::/hearth/a/cmdline || exit 1
cp /usr/share/OVMF/OVMF_VARS_4M.fd soak.vars
timeout 6600 python3 "$here/session/soak.py" soak.img soak.vars "${SOAK_ROUNDS:-12}"

#!/usr/bin/env bash
# The one log (LOGS.md) and the apps and helpers: Settings, a web app and helpers used and broken in a virtual PC, each thing
# then looked for (session/one_log_apps.py).   97-one-log-apps.sh OUT [measure]
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"; shift
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1 tesseract-ocr; do
  sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
sudo modprobe vgem 2>/dev/null; sudo udevadm settle 2>/dev/null; sudo chmod 666 /dev/dri/* 2>/dev/null
[ -e /dev/dri/renderD128 ] || { echo "WRONG: no render node on this machine: Firebox couldn't be tried"; exit 1; }
rm -f log-apps.*; DATA_MIB=6144 "$here/disk.sh" "$out" log-apps.img 'good=a' empty || exit 1
at=$((2048 * 512)); mcopy -n -i "log-apps.img@@$at" ::/hearth/a/cmdline log-apps.cmd || exit 1
sed 's/hearth.test=1//; s/$/ hearth.test.shell=ttyS1 hearth.desktop=before/' log-apps.cmd | tr -d '\n' > log-apps.new && mcopy -o -i "log-apps.img@@$at" log-apps.new ::/hearth/a/cmdline || exit 1
cp /usr/share/OVMF/OVMF_VARS_4M.fd log-apps.vars
timeout 1700 python3 "$here/session/one_log_apps.py" log-apps.img log-apps.vars "$@"; c=$?
rm -f log-apps.*; exit $c

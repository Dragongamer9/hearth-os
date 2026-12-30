#!/usr/bin/env bash
# Signed in and left alone, on a PC that started from its drive: how much memory everything holds, and how busy it is, program by
# program (session/atrest.py).   33-session-at-rest.sh OUT
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1; do
  sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
sudo modprobe vgem 2>/dev/null; sudo udevadm settle 2>/dev/null; sudo chmod 666 /dev/dri/* 2>/dev/null
[ -e /dev/dri/renderD128 ] || { echo "WRONG: no render node on this machine: Firebox couldn't be tried"; exit 1; }
DATA_MIB=6144 "$here/disk.sh" "$out" atrest.img 'good=a' empty || exit 1
# as a real PC starts, and the test's shell on a line of its own
at=$((2048 * 512)); mcopy -n -i "atrest.img@@$at" ::/hearth/a/cmdline atrest.cmd || exit 1
sed 's/hearth.test=1//; s/$/ hearth.test.shell=ttyS1 hearth.desktop=before/' atrest.cmd | tr -d '\n' > atrest.new && mcopy -o -i "atrest.img@@$at" atrest.new ::/hearth/a/cmdline || exit 1
cp /usr/share/OVMF/OVMF_VARS_4M.fd atrest.vars
timeout 1200 python3 "$here/session/atrest.py" atrest.img atrest.vars; r=$?
rm -f atrest.img atrest.vars atrest.cmd atrest.new
exit $r

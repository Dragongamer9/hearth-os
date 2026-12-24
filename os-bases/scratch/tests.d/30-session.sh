#!/usr/bin/env bash
# Signing in and the session, used in a virtual PC with a screen the way a person does (session/drive.py). Twice: with a graphics
# card that draws in 3D (the build machine's, lent to the virtual PC: Firebox), and with one that doesn't (the login screen
# has to come up anyway). Its pictures are left where the workflow picks them up (hearth-scratch-*.png).
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"
fail=0
data() { # a disk with only a data partition, named the way hearth-init looks for it
  rm -f "$1"; truncate -s 4G "$1"
  printf 'label: gpt\nstart=2048, size=8384512, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, name="HEARTH-DATA"\n' | sfdisk -q "$1"
  mkfs.ext4 -q -F -L HEARTH-DATA -E offset=1048576 "$1" 1048064k
}
# A render node for the virtual card's 3D (Mesa draws it in software on this machine).
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1 tesseract-ocr; do
  sudo apt-get install -y -qq "$p" >/dev/null 2>apt.err || echo "couldn't install $p: $(grep '^E:' apt.err | head -2)"; done
sudo modprobe vgem 2>/dev/null || true; sudo udevadm settle 2>/dev/null || true
sudo chmod 666 /dev/dri/* 2>/dev/null; ls -la /dev/dri 2>&1
if [ -e /dev/dri/renderD128 ]; then
  data session-disk.img
  timeout 1500 python3 "$here/session/drive.py" "$out" session-disk.img 2>&1 | tee -a session-said.log; [ "${PIPESTATUS[0]}" = 0 ] || fail=1
else echo "WRONG: no render node on this machine: Firebox couldn't be tried"; fail=1; fi
data session-disk2.img
timeout 500 python3 "$here/session/drive.py" "$out" session-disk2.img --no-3d 2>&1 | tee -a session-said.log; [ "${PIPESTATUS[0]}" = 0 ] || fail=1
rm -f session-disk.img session-disk2.img
cat session-said.log 2>/dev/null | grep -aE "WRONG|^drive" | cut -c1-500; rm -f session-said.log
exit $fail

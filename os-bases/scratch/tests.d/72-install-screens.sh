#!/usr/bin/env bash
# The USB stick in a virtual PC, used the way a person does: it starts, the installer is on the screen, and Hearth is really
# installed onto an empty drive by using the installer itself: with a controller alone, with a finger alone, and up to the
# install with a mouse alone on a small laptop's screen, 1366x768. (With a keyboard
# alone, and then that drive started, signed in to and used: 80-everything.sh.)   72-install-screens.sh OUT [keys pad touch mouse]
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"; shift; [ $# -gt 0 ] || set -- pad touch mouse
if [ -d "$out/root" ] && [ ! -e "$out/root/usr/libexec/hearth/hearth-stage" ]; then
  echo "::warning title=The installer wasn't used::this build has no screen for it (session/hearth-stage, the session part): 72-install-screens was SKIPPED"; exit 0
fi
# (what the virtual card's 3D needs, for the installed desktop; and reading what's written on the screen)
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1 tesseract-ocr netpbm; do
  sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
sudo modprobe vgem 2>/dev/null; sudo udevadm settle 2>/dev/null; sudo chmod 666 /dev/dri/* 2>/dev/null
rm -f screens-stick.img screens-hands.img
rustc --edition 2024 -O --target x86_64-unknown-linux-musl -o screens-hands.img "$here/install/test/hands.rs" && truncate -s 8M screens-hands.img || exit 1
HEARTH_REAL=1 "$here/disk.sh" "$out" screens-stick.img 'good=a' empty 'console=ttyS0 hearth.test.shell=ttyS1 hearth.desktop=before' || exit 1
fail=0
for how in "$@"; do
  echo "== the installer, with: $how"
  rm -f screens-drive.img; truncate -s 80G screens-drive.img; cp /usr/share/OVMF/OVMF_VARS_4M.fd screens.vars
  timeout 2400 python3 "$here/session/drive_install.py" "$how" screens-stick.img screens-drive.img screens.vars screens-hands.img || fail=1
done
rm -f screens-stick.img screens-drive.img screens-hands.img screens.vars installed-cmdline
exit $fail

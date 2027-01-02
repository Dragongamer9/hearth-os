#!/bin/bash
# lumen-held.sh RUNNER BIN OUT   The mouse held in place on Brackhorn's own desktop. That only happens when the desktop has the mouse itself, so here it has a screen
# of its own, which the kernel makes up (vkms), and a mouse and a keyboard that aren't there (uinput). Ends with 3 where such a screen can't be had.
r=$1; bin=$2; out=$3; here=$(cd "$(dirname "$0")" && pwd); w=/tmp/windows; g=x86_64-w64-mingw32; mkdir -p $w "$out"; cd "$here"
$g-gcc -O2 -mwindows -o $w/look.exe look.c -ldinput8 -ldxguid || exit 2
ls /dev/dri 2>/dev/null; sudo modprobe vkms || { sudo apt-get install -y -qq linux-modules-extra-$(uname -r) >/dev/null 2>&1; sudo modprobe vkms; } || { echo "no screen can be made up here"; exit 3; }
[ -e /dev/uinput ] || sudo modprobe uinput; [ -e /dev/uinput ] || { echo "no mouse can be made up here"; exit 3; }
sleep 1; ls -l /dev/dri; sudo chmod a+rw /dev/uinput /dev/dri/*; sudo env SEATD_VTBOUND=0 seatd -u "$(id -un)" > "$out/held-seatd.txt" 2>&1 & sleep 1
export HOME=/tmp/held XDG_RUNTIME_DIR=/tmp/held-run LIBSEAT_BACKEND=seatd SEATD_VTBOUND=0 LIBGL_ALWAYS_SOFTWARE=1 PATH=$bin:$PATH XDG_CURRENT_DESKTOP=Brackhorn
unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_STATE_HOME XDG_CACHE_HOME WAYLAND_DISPLAY DISPLAY; rm -rf $HOME $XDG_RUNTIME_DIR; mkdir -p $HOME/.config/brackhorn; mkdir -m 700 $XDG_RUNTIME_DIR
printf '[input]\npointer_accel = 0.0\naccel_profile = "flat"\n' > $HOME/.config/brackhorn/config.toml
timeout 150 dbus-run-session -- python3 -B lumen-held.py "$r" $w "$out"; c=$?
sudo pkill seatd; exit $c

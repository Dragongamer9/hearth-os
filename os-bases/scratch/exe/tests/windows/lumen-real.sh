#!/bin/bash
# lumen-real.sh RUNNER BIN OUT held|big   Brackhorn's own desktop on a screen of its own: the mouse held in place (that only happens when the desktop has the
# mouse itself), or everything at 150 % in the light look. It's a screen which the kernel makes up (vkms), with a mouse and a keyboard that aren't there (uinput). Ends with 3 where such a screen can't be had.
r=$1; bin=$2; out=$3; here=$(cd "$(dirname "$0")" && pwd); w=/tmp/windows; g=x86_64-w64-mingw32; mkdir -p $w "$out"; cd "$here"
$g-gcc -O2 -mwindows -o $w/look.exe look.c -ldinput8 -ldxguid && $g-windres sketcher.rc $w/sketcher.o && $g-gcc -O2 -mwindows -o $w/sketcher.exe sketcher.c $w/sketcher.o -lcomctl32 -lcomdlg32 -lgdi32 || exit 2
ls /dev/dri 2>/dev/null; sudo modprobe vkms || { sudo apt-get install -y -qq linux-modules-extra-$(uname -r) >/dev/null 2>&1; sudo modprobe vkms; } || { echo "no screen can be made up here"; exit 3; }
[ -e /dev/uinput ] || sudo modprobe uinput; [ -e /dev/uinput ] || { echo "no mouse can be made up here"; exit 3; }
sleep 1; ls -l /dev/dri; sudo chmod a+rw /dev/uinput /dev/dri/*; sudo env SEATD_VTBOUND=0 seatd -u "$(id -un)" > "$out/$4-seatd.txt" 2>&1 & sleep 1
export HOME=/tmp/held XDG_RUNTIME_DIR=/tmp/held-run LIBSEAT_BACKEND=seatd SEATD_VTBOUND=0 LIBGL_ALWAYS_SOFTWARE=1 PATH=$bin:$PATH XDG_CURRENT_DESKTOP=Brackhorn
unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_STATE_HOME XDG_CACHE_HOME WAYLAND_DISPLAY DISPLAY; rm -rf $HOME $XDG_RUNTIME_DIR; mkdir -p $HOME/.config/brackhorn; mkdir -m 700 $XDG_RUNTIME_DIR
printf '[input]\npointer_accel = 0.0\naccel_profile = "flat"\n' > $HOME/.config/brackhorn/config.toml
mkdir -p $HOME/Documents; for i in 'River house.skt' 'Trip plan.txt' 'Costs.csv'; do echo x > "$HOME/Documents/$i"; done
# (what such a screen is called differs from machine to machine)
[ "$4" != big ] || { printf '[appearance]\naccent = "#F7630C"\ndark = false\n'; for n in Unknown-1 Unknown-2 Virtual-1 Virtual-2 Virtual-3; do printf '[display.%s]\nscale = 1.5\nmode = "1920x1080"\n' $n; done; } >> $HOME/.config/brackhorn/config.toml
timeout 150 dbus-run-session -- python3 -B lumen-$4.py "$r" $w "$out"; c=$?
sudo pkill seatd; exit $c

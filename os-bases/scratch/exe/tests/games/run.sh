#!/bin/bash
# run.sh RUNNER HAND OUT   real games as their makers publish them, played on a desktop without a screen: with keys, a mouse, sound and pictures.
# Nothing of them is kept in the repo. Chocolate Doom 3.1.0 (GPL-2.0-or-later, github.com/chocolate-doom/chocolate-doom), GZDoom 4.12.2 (GPL-3.0,
# github.com/ZDoom/gzdoom), and for both what there is to play: Freedoom 0.13.0 (BSD-3-Clause, github.com/freedoom/freedoom).
r=$1; hand=$2; out=$3; here=$(cd "$(dirname "$0")" && pwd); w=/tmp/games; mkdir -p $w "$out"; cd $w
get() { [ -s "$1" ] || curl -fsSL --retry 3 -m 120 -o "$1" "$3" || { echo "$1 couldn't be had"; return 1; }; echo "$2  $1" | sha256sum -c --quiet || { rm -f "$1"; return 1; }; }
G=https://github.com
get dxvk.tgz d8e6ef7d1168095165e1f8a98c7d5a4485b080467bb573d2a9ef3e3d79ea1eb8 $G/doitsujin/dxvk/releases/download/v2.5.3/dxvk-2.5.3.tar.gz || exit 2
get freedoom.zip 3f9b264f3e3ce503b4fb7f6bdcb1f419d93c7b546f4df3e874dd878db9688f59 $G/freedoom/freedoom/releases/download/v0.13.0/freedoom-0.13.0.zip || exit 2
get choc64.zip 7de2fc8cc891773df4c67698174ad16167ad3d0cead793f7d7e9438abb2e2fd2 $G/chocolate-doom/chocolate-doom/releases/download/chocolate-doom-3.1.0/chocolate-doom-3.1.0-win64.zip || exit 2
get choc32.zip 240909f7d161dbc71793dc79bb3e43100bf6cee5a2e3fcf8d1b2451fc47ff1ee $G/chocolate-doom/chocolate-doom/releases/download/chocolate-doom-3.1.0/chocolate-doom-3.1.0-win32.zip || exit 2
get gzdoom.zip 9548f7bb7d62b13f914e6be653570ac0c4e8b95e11105f00c62362a5bdf5a6fc $G/ZDoom/gzdoom/releases/download/g4.12.2/gzdoom-4-12-2-windows.zip || exit 2
mkdir -p dlls dlls32; tar xzf dxvk.tgz && cp dxvk-*/x64/*.dll dlls/ && cp dxvk-*/x32/*.dll dlls32/; unzip -qoj freedoom.zip '*/freedoom1.wad' -d wads; for g in choc64 choc32 gzdoom; do unzip -qo $g.zip -d $g; cp wads/freedoom1.wad $g/; done
bash "$here/linux.sh" $w "$here" > "$out/linux.txt" 2>&1 || { echo "The games for Linux weren't made:"; tail -n 15 "$out/linux.txt"; }
x86_64-w64-mingw32-g++ -O2 -w -static -o pictures.exe "$here/pictures.cpp" -ld3d9 && i686-w64-mingw32-g++ -O2 -w -static -o pictures32.exe "$here/pictures.cpp" -ld3d9 || exit 2
needs() { echo "$(basename "$1") needs: $($r --can "$1" 2>&1 | awk '{if ($1 != d) {printf "%s%s: ", (d ? " | " : ""), $1; d = $1} printf "%s ", $2}')"; }
needs choc64/chocolate-doom.exe; BRACKHORN_DLLS=$w/dlls32 needs choc32/chocolate-doom.exe; for f in gzdoom/gzdoom.exe gzdoom/*.dll; do needs $f; done
export XDG_RUNTIME_DIR=/tmp/runtime; mkdir -p -m 700 $XDG_RUNTIME_DIR; rm -rf "$HOME/.local/share/brackhorn/windows"
cat > sway.conf <<'C'
output * resolution 1280x800 scale 1
output * background #2a1a18 solid_color
default_floating_border normal 1
font Inter 11
client.focused #19191b #19191b #ececee #19191b #303032
for_window [app_id=".*"] floating enable
focus_follows_mouse no
C
WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman sway -c sway.conf > "$out/sway.txt" 2>&1 & s=$!
for i in $(seq 50); do export SWAYSOCK=$(ls $XDG_RUNTIME_DIR/sway-ipc.*.sock 2>/dev/null | head -1); [ -n "$SWAYSOCK" ] && swaymsg -t get_version >/dev/null 2>&1 && break; sleep 0.1; done
export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep '^wayland-[0-9]*$' | head -1)
pulseaudio -n --daemonize=no --exit-idle-time=-1 -L module-native-protocol-unix -L "module-null-sink sink_name=null rate=48000" > "$out/pulse.txt" 2>&1 & q=$!
for i in $(seq 50); do pactl info >/dev/null 2>&1 && break; sleep 0.1; done
export BRACKHORN_DLLS=$w/dlls DXVK_LOG_PATH=none DXVK_NO_VR=1 DXVK_LOG_LEVEL=warn BRACKHORN_EXE_LOG=1
timeout 1200 python3 "$here/play.py" "$r" "$hand" $w "$out"; c=$?
kill $s $q; exit $c

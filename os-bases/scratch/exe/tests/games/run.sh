#!/bin/bash
# run.sh RUNNER HAND OUT PART   real games as their makers publish them, played on a desktop without a screen: with keys, a mouse, sound and pictures.
# PART: doom (two Dooms) | more (games with other engines) | asked (what modern games and what comes with them ask for that's missing) | timed (what a
# picture costs, beside the same on Linux). Nothing of them is kept in the repo.
# Chocolate Doom 3.1.0 (GPL-2.0-or-later, github.com/chocolate-doom/chocolate-doom), GZDoom 4.12.2 (GPL-3.0, github.com/ZDoom/gzdoom), and for both what
# there is to play: Freedoom 0.13.0 (BSD-3-Clause, github.com/freedoom/freedoom). Taisei 1.4.2 (MIT, pictures and music CC-BY, github.com/taisei-project/taisei):
# SDL2 and OpenGL. Kenney's Starter Kit FPS (MIT, CC0, github.com/KenneyNL/Starter-Kit-FPS), made into a Windows game here by Godot 4.6 (MIT). Daggerfall
# Unity 1.1.1 (MIT, github.com/Interkarma/daggerfall-unity): Unity and Direct3D 11. Jumpy 0.12.2 (MIT or Apache-2.0, github.com/fishfolk/jumpy): Bevy and wgpu.
r=$1; hand=$2; out=$3; part=${4:-doom}; here=$(cd "$(dirname "$0")" && pwd); w=/tmp/games; mkdir -p $w "$out"; cd $w
get() { [ -s "$1" ] || curl -fsSL --retry 3 -m 400 -o "$1" "$3" || { echo "$1 couldn't be had"; return 1; }; echo "$2  $1" | sha256sum -c --quiet || { rm -f "$1"; return 1; }; }
needs() { $r --can "$1" 2>&1 | sed "s#^#$(basename "$1") #" >> all-needs.txt; echo "$(basename "$1") needs: $($r --can "$1" 2>&1 | awk '{if ($1 != d) {printf "%s%s: ", (d ? " | " : ""), $1; d = $1} printf "%s ", $2}' | cut -c1-1500)"; }
G=https://github.com; GODOT=$G/godotengine/godot/releases/download/4.6-stable/Godot_v4.6-stable
get dxvk.tgz d8e6ef7d1168095165e1f8a98c7d5a4485b080467bb573d2a9ef3e3d79ea1eb8 $G/doitsujin/dxvk/releases/download/v2.5.3/dxvk-2.5.3.tar.gz || exit 2
get vkd3d.tzst ac70ccfe01d610b51ca67a0a44e4f24f5da29c665facc0c2faf47e0818d23168 $G/HansKristian-Work/vkd3d-proton/releases/download/v2.14.1/vkd3d-proton-2.14.1.tar.zst || exit 2
mkdir -p dlls dlls32; tar xzf dxvk.tgz && cp dxvk-*/x64/*.dll dlls/ && cp dxvk-*/x32/*.dll dlls32/; tar --zstd -xf vkd3d.tzst && cp vkd3d-proton-*/x64/*.dll dlls/ && cp vkd3d-proton-*/x86/*.dll dlls32/
dooms() {
  get freedoom.zip 3f9b264f3e3ce503b4fb7f6bdcb1f419d93c7b546f4df3e874dd878db9688f59 $G/freedoom/freedoom/releases/download/v0.13.0/freedoom-0.13.0.zip || exit 2
  get choc64.zip 7de2fc8cc891773df4c67698174ad16167ad3d0cead793f7d7e9438abb2e2fd2 $G/chocolate-doom/chocolate-doom/releases/download/chocolate-doom-3.1.0/chocolate-doom-3.1.0-win64.zip || exit 2
  get choc32.zip 240909f7d161dbc71793dc79bb3e43100bf6cee5a2e3fcf8d1b2451fc47ff1ee $G/chocolate-doom/chocolate-doom/releases/download/chocolate-doom-3.1.0/chocolate-doom-3.1.0-win32.zip || exit 2
  unzip -qoj freedoom.zip '*/freedoom1.wad' -d wads; for g in choc64 choc32; do unzip -qo $g.zip -d $g; cp wads/freedoom1.wad $g/; done; }
# What's had for this part. (one that can't be had stops only its own game)
case $part in
doom) dooms
  get gzdoom.zip 9548f7bb7d62b13f914e6be653570ac0c4e8b95e11105f00c62362a5bdf5a6fc $G/ZDoom/gzdoom/releases/download/g4.12.2/gzdoom-4-12-2-windows.zip || exit 2
  unzip -qo gzdoom.zip -d gzdoom; cp wads/freedoom1.wad gzdoom/
  # The same GZDoom for Linux: what it does there with what it's told is what it has to do here.
  get gzdoom.deb c173bcbf8a3e6a4885b6f5d75173160af3a2344c290bc342a3542dcc0a283475 $G/ZDoom/gzdoom/releases/download/g4.12.2/gzdoom_4.12.2_amd64.deb && dpkg -x gzdoom.deb gzlinux && { ldd $(find gzlinux -name gzdoom -type f -perm -1) | grep 'not found'; }
  needs choc64/chocolate-doom.exe; BRACKHORN_DLLS=$w/dlls32 needs choc32/chocolate-doom.exe; for f in gzdoom/gzdoom.exe gzdoom/*.dll; do needs $f; done;;
more) dooms
  get taisei.zip ce78461fc535095c4e3e0a9be89b659fe0bd18a28c6e023e3c0c63a65aea2586 $G/taisei-project/taisei/releases/download/v1.4.2/Taisei-1.4.2-windows-x86_64.zip && unzip -qo taisei.zip -d taisei && rm taisei.zip
  get unity.zip a2584d57e7d9b0ba3cdde9b75b0db2a818b5327af657b2833c03759148fe557e $G/Interkarma/daggerfall-unity/releases/download/v1.1.1/dfu_windows_64bit-v1.1.1.zip && unzip -qo unity.zip -d unity
  get jumpy.zip fe5bb3e70d1f1a5083e3e8e21ae0dc33ed3d5b3335e8efae72d1f6e2655e14e1 $G/fishfolk/jumpy/releases/download/v0.12.2/jumpy-v0.12.2-x86_64-pc-windows-msvc.zip && unzip -qo jumpy.zip -d jumpy
  # (what a program asks for to turn its HLSL into what a card runs: Microsoft's own, which games bring along, out of Electron's)
  [ -s jumpy/jumpy-v0.12.2/d3dcompiler_47.dll ] || python3 "$here/piece.py" $G/electron/electron/releases/download/v33.2.0/electron-v33.2.0-win32-x64.zip d3dcompiler_47.dll jumpy/jumpy-v0.12.2/d3dcompiler_47.dll af7b99be1b8770c0e4d18e43b04e81d11bdeb667fa6b07ade7a88f4c5676bf9a
  # Godot makes a Windows game of a project on any system: its own finished .exe, and beside it the game's things in a .pck.
  get godot.zip 6bcc59dfd1d670e918c77eae06e82b9dc5699de13d353dc3a4b3b6b307b6dc06 ${GODOT}_linux.x86_64.zip && get shooter.tgz ca318b98891362aba3c5f47ac28f4196d5038ed3e0827a65ebe6cf7c74f60a41 $G/KenneyNL/Starter-Kit-FPS/archive/185fd2326d74a5cf858cffc616f87cf9696f9cc0.tar.gz && { [ -s godot.exe ] || python3 "$here/piece.py" ${GODOT}_export_templates.tpz templates/windows_release_x86_64.exe godot.exe f9cb815a32a1ae3a73ad8699ed2b068cb76fe01636d7e8538243056fac05f37b; } && {
    unzip -qo godot.zip; mkdir -p shooter shooter-from; tar xzf shooter.tgz -C shooter-from --strip-components=1
    printf '[preset.0]\nname="Windows"\nplatform="Windows Desktop"\nrunnable=true\nexport_filter="all_resources"\ninclude_filter=""\nexclude_filter=""\nexport_path=""\n\n[preset.0.options]\ncustom_template/release="%s"\nbinary_format/embed_pck=false\nbinary_format/architecture="x86_64"\ntexture_format/s3tc_bptc=true\n' $w/godot.exe > shooter-from/export_presets.cfg
    { timeout 300 ./Godot_v4.6-stable_linux.x86_64 --headless --path shooter-from --import; timeout 300 ./Godot_v4.6-stable_linux.x86_64 --headless --path shooter-from --export-release Windows $w/shooter/shooter.exe; } > "$out/godot-makes.txt" 2>&1; ls -l shooter; [ -s shooter/shooter.pck ] || tail -n 15 "$out/godot-makes.txt"; }
  for f in taisei/taisei.exe shooter/*.exe unity/*.exe unity/UnityPlayer.dll unity/MonoBleedingEdge/*/*.dll jumpy/*/jumpy.exe; do [ -f "$f" ] && needs "$f"; done;;
asked) bash "$here/asked.sh" "$r" $w; exit;;
timed) dooms
  bash "$here/linux.sh" $w "$here" > "$out/linux.txt" 2>&1 || { echo "The games for Linux weren't made:"; tail -n 15 "$out/linux.txt"; }
  x86_64-w64-mingw32-g++ -O2 -w -static -o pictures.exe "$here/pictures.cpp" -ld3d9 && i686-w64-mingw32-g++ -O2 -w -static -o pictures32.exe "$here/pictures.cpp" -ld3d9 || exit 2;;
esac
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
timeout 1500 python3 "$here/play.py" "$r" "$hand" $w "$out" $part; c=$?
kill $s $q; exit $c

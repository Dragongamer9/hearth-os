#!/bin/bash
# run.sh RUNNER HAND OUT [32]   makes the programs (for 32 bit Windows when that's said), starts a desktop without a screen and uses them on it
r=$1; hand=$2; out=$3; here=$(cd "$(dirname "$0")" && pwd); w=/tmp/windows$4; mkdir -p $w "$out"; g=x86_64-w64-mingw32; x=x64; site=w64; [ "$4" != 32 ] || { g=i686-w64-mingw32; x=x32; site=w32; }; cd "$here"
$g-gcc -O2 -o $w/first.exe first.c -lgdi32 && $g-gcc -O2 -o $w/draw.exe draw.c -lgdi32 -lmsimg32 && $g-gcc -O2 -o $w/parts.exe parts.c -lcomctl32 -lgdi32 && $g-gcc -O2 -o $w/files.exe files.c -lcomctl32 -lshell32 -lgdi32 && $g-gcc -O2 -o $w/props.exe props.c -lcomctl32 -lgdi32 && $g-gcc -O2 -w -o $w/drag.exe drag.c -lole32 -lshell32 -lgdi32 -luuid && $g-windres sketcher.rc $w/sketcher.o && $g-gcc -O2 -mwindows -o $w/sketcher.exe sketcher.c $w/sketcher.o -lcomctl32 -lcomdlg32 -lgdi32 || exit 2
$g-gcc -O2 -w -o $w/veil.exe veil.c -lgdi32 && $g-gcc -O2 -w -o $w/tray.exe tray.c -lgdi32 -lshell32 || exit 2
$g-gcc -O2 -w -o $w/mixer.exe mixer.c -lcomctl32 -lgdi32 && $g-gcc -O2 -w -o $w/asks.exe asks.c -lcomctl32 -lcomdlg32 -lgdi32 -lwinspool && $g-gcc -O2 -w -o $w/veil.exe veil.c -lgdi32 && $g-gcc -O2 -w -o $w/tray.exe tray.c -lgdi32 -lshell32 || exit 2
python3 -I ../graphics/shaders.py $w/shaders.h && $g-gcc -O2 -w -I$w -o $w/game.exe game.c -ld3d11 -ldxgi -lopengl32 -lgdi32 && $g-gcc -O2 -mwindows -o $w/keys.exe keys.c -ldinput8 -ldxguid && $g-gcc -O2 -mwindows -o $w/look.exe look.c -ldinput8 -ldxguid && $g-gcc -O2 -w -o $w/lists.exe lists.c -lcomctl32 -lgdi32 || exit 2
# DXVK's finished .dlls (zlib license), unchanged, as in the graphics job.
mkdir -p $w/dlls; ( cd $w && curl -fsSL --retry 3 -o dxvk.tgz https://github.com/doitsujin/dxvk/releases/download/v2.5.3/dxvk-2.5.3.tar.gz && echo "d8e6ef7d1168095165e1f8a98c7d5a4485b080467bb573d2a9ef3e3d79ea1eb8  dxvk.tgz" | sha256sum -c && tar xzf dxvk.tgz && cp dxvk-*/$x/*.dll dlls/ ) || exit 2
for p in first draw parts files props drag sketcher; do echo "$p: $($r --can $w/$p.exe | tr '\n' ' ')"; done
# Real programs, as their makers publish them. (a site that doesn't answer stops nothing)
mkdir -p $w/real; cd $w/real
get() { [ -s "$1" ] || curl -fsSL --retry 2 -m 60 -o "$1" "$2" || { rm -f "$1"; echo "$1 couldn't be had: $2"; return 1; }; }
needs() { echo "$1 needs: $($r --can "$2" 2>&1 | awk '{if ($1 != d) {printf "%s%s: ", (d ? " | " : ""), $1; d = $1} printf "%s ", $2}')"; }
for p in puttygen putty pageant; do get $p.exe https://the.earth.li/~sgtatham/putty/latest/$site/$p.exe && needs $p $p.exe; done
if [ "$4" = 32 ]; then
get 7z-setup.exe https://github.com/ip7z/7zip/releases/download/24.09/7z2409.exe && needs 7z-setup 7z-setup.exe
# (the two kinds of installer most programs have: made with Inno Setup, and made with NSIS)
get putty-setup.exe https://the.earth.li/~sgtatham/putty/0.67/x86/putty-0.67-installer.exe && needs putty-setup putty-setup.exe
get nsis-setup.exe "https://downloads.sourceforge.net/project/nsis/NSIS%203/3.10/nsis-3.10-setup.exe" && needs nsis-setup nsis-setup.exe
else
get notepad2.zip https://github.com/XhmikosR/notepad2-mod/releases/download/4.2.25.998/Notepad2-mod.4.2.25.998_x64.zip && unzip -qo notepad2.zip -d notepad2 && needs notepad2 "$(find notepad2 -iname 'notepad2*.exe' | head -1)"
get winmerge.zip https://github.com/WinMerge/winmerge/releases/download/v2.16.44/winmerge-2.16.44-x64-exe.zip && unzip -qo winmerge.zip -d winmerge && needs winmerge "$(find winmerge -name WinMergeU.exe | head -1)"
get everything.zip https://www.voidtools.com/Everything-1.4.1.1026.x64.zip && unzip -qo everything.zip -d everything && needs everything everything/Everything.exe
get rufus.exe https://github.com/pbatard/rufus/releases/download/v4.5/rufus-4.5p.exe && needs rufus rufus.exe
fi
cd "$here"
export XDG_RUNTIME_DIR=/tmp/runtime; mkdir -p -m 700 $XDG_RUNTIME_DIR; rm -rf "$HOME/.local/share/brackhorn/windows"
cat > $w/sway.conf <<'C'
output * resolution 1280x800 scale 1
output * background #2a1a18 solid_color
default_border normal 1
default_floating_border normal 1
font Inter 11
client.focused #19191b #19191b #ececee #19191b #303032
client.unfocused #19191b #19191b #a3a3a8 #19191b #303032
for_window [app_id=".*"] floating enable
focus_follows_mouse no
seat * pointer_constraint enable
C
WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman sway -c $w/sway.conf > "$out/sway.txt" 2>&1 & s=$!
for i in $(seq 50); do export SWAYSOCK=$(ls $XDG_RUNTIME_DIR/sway-ipc.*.sock 2>/dev/null | head -1); [ -n "$SWAYSOCK" ] && swaymsg -t get_version >/dev/null 2>&1 && break; sleep 0.1; done
export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep '^wayland-[0-9]*$' | head -1)
timeout 800 python3 use.py "$r" "$hand" $w "$out"; c=$?
kill $s
# What a program was doing when it stopped, in the machine's words.
for t in "$out"/*.txt; do x=$(grep -o '([^ ()]*\.exe+0x[0-9a-f]*)' "$t" | head -1 | tr -d '()'); [ -n "$x" ] || continue; f=$(find $w -name "${x%+*}" | head -1); b=$(objdump -p "$f" | awk '/^ImageBase/ {print $2}'); a=$((16#$b + ${x#*+})); echo "$x:"; objdump -d -M intel --start-address=$((a - 200)) --stop-address=$((a + 40)) "$f" | tail -n +7; done
# And when it was in our own runner: which of our functions.
grep -ho '(0x[0-9a-f]*, in our runner)' "$out"/*.txt | tr -d '(,' | cut -d' ' -f1 | sort -u | head -8 | while read -r a; do echo "in our runner, $a: $(addr2line -f -i -C -e "$r" "$a" | paste -sd' ')"; done
exit $c

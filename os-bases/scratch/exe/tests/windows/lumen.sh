#!/bin/bash
# lumen.sh RUNNER BIN OUT   Windows programs on Brackhorn's own desktop: BIN has its finished programs. It runs in a window of 1920 x 1080 on a screen that isn't there.
r=$1; bin=$2; out=$3; here=$(cd "$(dirname "$0")" && pwd); w=/tmp/windows; g=x86_64-w64-mingw32; mkdir -p $w/real "$out"; cd "$here"
$g-windres sketcher.rc $w/sketcher.o && $g-gcc -O2 -mwindows -o $w/sketcher.exe sketcher.c $w/sketcher.o -lcomctl32 -lcomdlg32 -lgdi32 || exit 2
[ -s $w/real/putty.exe ] || curl -fsSL --retry 2 -m 60 -o $w/real/putty.exe https://the.earth.li/~sgtatham/putty/latest/w64/putty.exe || { echo "putty.exe couldn't be had"; exit 2; }
# Installers people download: made with Inno Setup, with NSIS, and 7-Zip's own.
get() { [ -s "$w/real/$1" ] || curl -fsSL --retry 2 -m 60 -o "$w/real/$1" "$2" || { rm -f "$w/real/$1"; echo "$1 couldn't be had"; }; }
get putty-setup.exe https://the.earth.li/~sgtatham/putty/0.67/x86/putty-0.67-installer.exe
get nsis-setup.exe "https://downloads.sourceforge.net/project/nsis/NSIS%203/3.10/nsis-3.10-setup.exe"
get 7z-setup.exe https://github.com/ip7z/7zip/releases/download/24.09/7z2409.exe
$g-gcc -O2 -w -o $w/veil.exe veil.c -lgdi32 && $g-gcc -O2 -w -mwindows -o $w/tray.exe tray.c -lgdi32 -lshell32 || exit 2
# Its window to open and save, as its installer puts it into a system.
p=/usr/share/xdg-desktop-portal; sudo mkdir -p $p/portals
printf '[portal]\nDBusName=org.freedesktop.impl.portal.desktop.brackhorn\nInterfaces=org.freedesktop.impl.portal.FileChooser;\nUseIn=Brackhorn;\n' | sudo tee $p/portals/brackhorn.portal >/dev/null
printf '[preferred]\ndefault=none\norg.freedesktop.impl.portal.FileChooser=brackhorn\n' | sudo tee $p/brackhorn-portals.conf >/dev/null
printf '[D-BUS Service]\nName=org.freedesktop.impl.portal.desktop.brackhorn\nExec=%s/brackhorn-portal\n' "$bin" | sudo tee /usr/share/dbus-1/services/org.freedesktop.impl.portal.desktop.brackhorn.service >/dev/null
export BRACKHORN_TEST_TRAY=1 BRACKHORN_TEST_NOTIFY=1 HOME=/tmp/person XDG_RUNTIME_DIR=/tmp/person-run LIBGL_ALWAYS_SOFTWARE=1 PATH=$bin:$(dirname "$r"):$PATH XDG_CURRENT_DESKTOP=Brackhorn DISPLAY=:9
unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_STATE_HOME XDG_CACHE_HOME WAYLAND_DISPLAY; rm -rf $HOME $XDG_RUNTIME_DIR; mkdir -p $HOME/Documents $HOME/Pictures $HOME/Games $HOME/Music $HOME/Downloads; mkdir -m 700 $XDG_RUNTIME_DIR
for i in 'River house.skt' 'Trip plan.txt' 'Costs.csv'; do echo x > "$HOME/Documents/$i"; done
Xvfb :9 -screen 0 1920x1080x24 >/dev/null 2>&1 & x=$!; sleep 2
cp $w/real/*-setup.exe $HOME/Downloads/
timeout 620 dbus-run-session -- python3 -B "$here/lumen.py" "$r" "$w" "$out"; c=$?
kill $x; exit $c

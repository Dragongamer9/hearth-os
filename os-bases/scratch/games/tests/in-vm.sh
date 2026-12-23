#!/bin/sh
# Run by tests.d/40-games.sh inside a started Hearth, as a service, with a test drive opened as D: (Ubuntu's software Vulkan
# driver for this test only, small Windows programs, Steam's launcher). Says GOOD / BAD / SKIP lines, then turns off.
exec > /dev/console 2>&1
D=/run/media/hearth/D; n=0
while [ ! -d $D/t ] && [ $n -lt 120 ]; do sleep 1; n=$((n+1)); done
[ -d $D/t ] || { echo "GAMES BAD the test drive isn't D:"; echo "GAMES DONE"; echo o > /proc/sysrq-trigger; sleep 60; }
R=/run/user/1000; mkdir -p $R; chown 1000:1000 $R; chmod 700 $R; mkdir -p $D/back; chown 1000:1000 $D/back; mkdir -p /tmp/.X11-unix; chmod 1777 /tmp/.X11-unix
chmod 666 /dev/dri/renderD* 2>/dev/null
VK=$D/t/lvp64/lvp.json:$D/t/lvp32/lvp.json
# as the person, with the software card
me() { chroot --userspec=1000:1000 --groups=1000,29,44,104 / /usr/bin/env -i PATH=/home/hearth/.local/bin:/usr/bin:/bin:/sbin HOME=/home/hearth USER=hearth LANG=en_US.UTF-8 XDG_RUNTIME_DIR=$R \
  VK_DRIVER_FILES=$VK LD_LIBRARY_PATH=$D/t/lvp64:$D/t/lvp32 "$@"; }
say() { echo "GAMES $*"; }
judge() { # name, exit code, log
  if [ "$2" = 0 ]; then say "GOOD $1: $(grep -v '^$' "$3" | tail -1 | cut -c1-300)"; else say "BAD $1 (ended with $2)"; tail -25 "$3" | cut -c1-300 | sed 's/^/   /'; fi
}
C=/usr/share/hearth/checks.d/games
for b in 64 32; do me $C/vkdraw$b > $D/back/vkdraw$b.log 2>&1; judge "Vulkan draws, $b-bit" $? $D/back/vkdraw$b.log; done
me vulkaninfo --summary > $D/back/vulkaninfo.log 2>&1; judge "vulkaninfo" $? $D/back/vulkaninfo.log
# gamescope with a program in it, without a screen
if [ -x /bin/Xwayland ]; then
  me timeout 90 gamescope --backend headless -W 1280 -H 720 -- /bin/sh -c "$C/xnames > /dev/null && echo inside; vkcube --c 300 & sleep 12; gamescopectl screenshot $D/back/gamescope.png; sleep 5; kill %1; echo done" > $D/back/gamescope.log 2>&1
  grep -q '^inside' $D/back/gamescope.log; judge "gamescope runs an X11 program" $? $D/back/gamescope.log
else say "SKIP gamescope: no Xwayland in this system (the session's part)"; fi
# Proton, offline, without Steam: hearth-proton-run, the way every part of Hearth starts Windows programs
if [ -x /bin/python3 ]; then
  for b in 64 32; do
    me WINEPREFIX=/home/hearth/proton-test$b DXVK_LOG_PATH=none WINEDEBUG=-all PROTON_LOG=0 timeout 600 hearth-proton-run $D/t/d3d11-$b.exe "Z:\\run\\media\\hearth\\D\\back\\d3d11-$b.bmp" > $D/back/proton$b.log 2>&1
    grep -q 'd3d11: .*right$\|d3d11: .*, right' $D/back/proton$b.log && ! grep -q WRONG $D/back/proton$b.log; judge "Proton runs a $b-bit Windows program that draws (DXVK)" $? $D/back/proton$b.log
  done
else say "SKIP Proton: no Python in this system (the qt part)"; fi
# Steam: Valve's launcher sets itself up, updates itself and gets to its sign-in window. Never signed in to.
if [ -x /bin/Xwayland ] && [ -x /bin/tar ]; then
  mkdir -p /home/hearth/.cache/hearth/steam; cp $D/t/steam-launcher.tar.gz /home/hearth/.cache/hearth/steam/; chown -R 1000:1000 /home/hearth/.cache/hearth
  me HEARTH_STEAM_SHA256="$(cat $D/t/steam.sha256)" hearth-steam get > $D/back/steam-get.log 2>&1; judge "Steam is set up (hearth-steam get)" $? $D/back/steam-get.log
  me timeout 1500 gamescope --backend headless -W 1280 -H 800 --xwayland-count 2 -- /bin/sh -c "hearth-steam run -cef-disable-gpu > $D/back/steam.log 2>&1 & s=0; while [ \$s -lt 140 ]; do sleep 10; s=\$((s+1)); $C/xnames > $D/back/windows.txt 2>&1; grep -qi 'shown Sign in to Steam' $D/back/windows.txt && { sleep 25; gamescopectl screenshot $D/back/steam.png; sleep 5; echo SIGN-IN; break; }; done; hearth-steam run -shutdown; sleep 5" > $D/back/steam-gamescope.log 2>&1
  grep -q '^SIGN-IN' $D/back/steam-gamescope.log; judge "Steam updates itself and reaches its sign-in window" $? $D/back/steam-gamescope.log
  cat $D/back/windows.txt; tail -15 $D/back/steam.log; cp /home/hearth/.local/share/Steam/logs/*.txt $D/back/ 2>/dev/null
  ls /home/hearth/.local/share/Steam/config/loginusers.vdf 2>/dev/null && say "BAD a Steam account is here: there must never be one"
else say "SKIP Steam: this system has no Xwayland or tar yet"; fi
say "DONE"
sync; sleep 2; echo s > /proc/sysrq-trigger; sleep 1; echo u > /proc/sysrq-trigger; sleep 1; echo o > /proc/sysrq-trigger; sleep 60

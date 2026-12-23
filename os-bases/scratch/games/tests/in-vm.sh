#!/bin/sh
# Run by tests.d/40-games.sh inside a started Hearth, as a service, with a test drive opened as D: (Ubuntu's software Vulkan
# driver for this test only, small Windows programs, Steam's launcher). Says GOOD / BAD / SKIP lines, then turns off.
exec > /dev/console 2>&1
D=/run/media/hearth/D; n=0
while [ ! -d $D/t ] && [ $n -lt 120 ]; do sleep 1; n=$((n+1)); done
[ -d $D/t ] || { echo "GAMES BAD the test drive isn't D:"; echo "GAMES DONE"; echo o > /proc/sysrq-trigger; sleep 60; }
R=/run/user/1000; mkdir -p $R; chown 1000:1000 $R; chmod 700 $R; mkdir -p $D/back; chown 1000:1000 $D/back; mkdir -p /tmp/.X11-unix; chmod 1777 /tmp/.X11-unix
# (what udev and logind give the person signed in; nobody signs in here)
chmod 666 /dev/dri/renderD* /dev/udmabuf /dev/ntsync 2>/dev/null; ls -l /dev/udmabuf /dev/ntsync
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
gs=1
if [ -x /bin/Xwayland ]; then
  me timeout 90 gamescope --backend headless -W 1280 -H 720 -- /bin/sh -c "$C/xnames > /dev/null && echo inside; $C/xwin & sleep 8; $C/xnames; gamescopectl screenshot $D/back/gamescope.png; sleep 5; kill %1; echo finished" > $D/back/gamescope.log 2>&1
  grep -q '^inside' $D/back/gamescope.log && grep -q 'shown Hearth in gamescope' $D/back/gamescope.log; gs=$?; judge "gamescope runs an X11 program" $gs $D/back/gamescope.log
  # A plain X display too (Xwayland in a window of Hearth's compositor), so Proton and Steam are tried whatever gamescope said.
  me firehold-comp --headless --size 1280x800 --socket games-test --no-xwayland -- sleep 100000 > $D/back/firehold.log 2>&1 &
  sleep 8; me WAYLAND_DISPLAY=games-test Xwayland :9 -geometry 1280x800 -noreset > $D/back/xwayland.log 2>&1 &
  sleep 8; me DISPLAY=:9 $C/xnames > /dev/null 2>&1 && say "GOOD a plain X display" || { say "BAD a plain X display"; tail -5 $D/back/firehold.log; tail -5 $D/back/xwayland.log; }
else say "SKIP gamescope: no Xwayland in this system (the session's part)"; fi
# Proton, offline, without Steam: hearth-proton-run, the way every part of Hearth starts Windows programs
if [ -x /bin/python3 ]; then
  for b in 64 32; do
    t0=$(cut -d. -f1 /proc/uptime)
    me DISPLAY=:9 WINEPREFIX=/home/hearth/proton-test$b WINEDEBUG=err+all,fixme-all PROTON_LOG=1 PROTON_LOG_DIR=$D/back timeout 300 hearth-proton-run $D/t/d3d11-$b.exe "Z:\\run\\media\\hearth\\D\\back\\d3d11-$b.bmp" > $D/back/proton$b.log 2>&1
    c=$?; echo "proton ended with $c after $(( $(cut -d. -f1 /proc/uptime) - t0 )) s"; [ $c = 0 ] || ps -eo pid,etimes,args 2>/dev/null | grep -iE 'wine|\.exe|proton' | cut -c1-200 | head -20
    cat $D/back/d3d11-$b.bmp.txt >> $D/back/proton$b.log 2>/dev/null
    grep -q ', right' $D/back/d3d11-$b.bmp.txt 2>/dev/null; judge "Proton runs a $b-bit Windows program that draws (DXVK)" $? $D/back/proton$b.log
    pkill -9 -f wineserver; pkill -9 -f '\.exe'; sleep 2
  done
else say "SKIP Proton: no Python in this system (the qt part)"; fi
# Steam: Valve's launcher sets itself up, updates itself and gets to its sign-in window. Never signed in to.
if [ -x /bin/Xwayland ] && [ -x /bin/tar ]; then
  mkdir -p /home/hearth/.cache/hearth/steam; cp $D/t/steam-launcher.tar.gz /home/hearth/.cache/hearth/steam/; chown -R 1000:1000 /home/hearth/.cache/hearth
  me hearth-steam get > $D/back/steam-get.log 2>&1; judge "Steam is set up (hearth-steam get)" $? $D/back/steam-get.log
  cat > /tmp/steam-try.sh <<S
unset VK_DRIVER_FILES LD_LIBRARY_PATH
hearth-steam run -cef-disable-gpu > $D/back/steam.log 2>&1 &
s=0; while [ \$s -lt 110 ]; do sleep 10; s=\$((s+1)); $C/xnames > $D/back/windows.txt 2>&1
  [ \$s = 30 ] && $C/xshot $D/back/steam-5min.ppm
  if grep -qiE 'shown Sign in to Steam' $D/back/windows.txt; then sleep 30; $C/xshot $D/back/steam.ppm; echo SIGN-IN; break; fi
done
[ -e $D/back/steam.ppm ] || $C/xshot $D/back/steam.ppm
hearth-steam run -shutdown; sleep 8
S
  if [ $gs = 0 ]; then me timeout 1300 gamescope --backend headless -W 1280 -H 800 -- /bin/sh /tmp/steam-try.sh > $D/back/steam-try.log 2>&1
  else me DISPLAY=:9 timeout 1300 /bin/sh /tmp/steam-try.sh > $D/back/steam-try.log 2>&1; fi
  grep -q '^SIGN-IN' $D/back/steam-try.log; judge "Steam updates itself and reaches its sign-in window" $? $D/back/steam-try.log
  echo "its windows:"; cat $D/back/windows.txt; tail -40 $D/back/steam.log | cut -c1-250; cp /home/hearth/.local/share/Steam/logs/*.txt $D/back/ 2>/dev/null
  ls /home/hearth/.local/share/Steam/config/loginusers.vdf 2>/dev/null && say "BAD a Steam account is here: there must never be one"
else say "SKIP Steam: this system has no Xwayland or tar yet"; fi
say "DONE"
sync; sleep 2; echo s > /proc/sysrq-trigger; sleep 1; echo u > /proc/sysrq-trigger; sleep 1; echo o > /proc/sysrq-trigger; sleep 60

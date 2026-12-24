#!/bin/sh
# Run by tests.d/40-games.sh inside a started Hearth, as a service, with a test drive opened as D: (Ubuntu's software Vulkan
# driver for this test only, small Windows programs, Steam's launcher). Says GOOD / BAD / SKIP lines, then turns off.
exec > /dev/console 2>&1
# its drive, by its name, at a place of its own (hearth-drives may open it as D: too)
D=/run/games; mkdir -p $D; n=0
while [ ! -d $D/t ] && [ $n -lt 60 ]; do for d in /dev/vd?; do [ "$(blkid -s LABEL -o value $d 2>/dev/null)" = GAMESTEST ] && mount -t ext4 $d $D; done; [ -d $D/t ] || sleep 1; n=$((n+1)); done
[ -d $D/t ] || { echo "GAMES BAD the test drive isn't there: $(blkid)"; echo "GAMES DONE"; echo o > /proc/sysrq-trigger; sleep 60; }
# somebody to play, made the way the first start makes them
echo '{"name":"player","full":"Test Player","password":"a test only","mode":"start"}' | hearth-people first
U=$(id -u player); G=$(id -g player); H=/home/player
R=/run/games-run; mkdir -p $R; chown $U:$G $R; chmod 700 $R; mkdir -p $D/back; chown -R $U:$G $D/back; mkdir -p /tmp/.X11-unix; chmod 1777 /tmp/.X11-unix
# (what udev and logind give the person signed in; nobody signs in here)
udevadm settle --timeout=30 2>/dev/null; sleep 2; chmod 666 /dev/dri/renderD* /dev/udmabuf /dev/ntsync 2>/dev/null; echo "GAMES devices: $(ls -l /dev/udmabuf /dev/ntsync 2>&1 | tr '\n' ' ')"
VK=$D/t/lvp64/lvp.json:$D/t/lvp32/lvp.json
# as the person, with the software card
me() { chroot --userspec=$U:$G --groups=$G,29,44,104 / /usr/bin/env -i PATH=$H/.local/bin:/usr/bin:/bin:/sbin HOME=$H USER=player LANG=en_US.UTF-8 XDG_RUNTIME_DIR=$R DBUS_SESSION_BUS_ADDRESS=unix:path=$R/bus \
  VK_DRIVER_FILES=$VK LD_LIBRARY_PATH=$D/t/lvp64:$D/t/lvp32 "$@"; }
# the session's message bus, which signing in starts (Steam's own box asks for it)
me dbus-daemon --session --nofork --nopidfile --address=unix:path=$R/bus > $D/back/bus.log 2>&1 &
say() { echo "GAMES $*"; }
judge() { # name, exit code, log
  if [ "$2" = 0 ]; then say "GOOD $1: $(grep -v '^$' "$3" | tail -1 | cut -c1-300)"; else say "BAD $1 (ended with $2): $(grep -aiE 'assert|abort|gone|WRONG|not inside|gamescope_xwayland' "$3" | tail -1 | cut -c1-300)"; tail -25 "$3" | cut -c1-300 | sed 's/^/   /'; fi
}
C=/usr/share/hearth/checks.d/games
for b in 64 32; do me $C/vkdraw$b > $D/back/vkdraw$b.log 2>&1; judge "Vulkan draws, $b-bit" $? $D/back/vkdraw$b.log; done
me vulkaninfo --summary > $D/back/vulkaninfo.log 2>&1; judge "vulkaninfo" $? $D/back/vulkaninfo.log
# gamescope with a program in it, without a screen
chmod 666 /dev/udmabuf
if [ -x /bin/Xwayland ]; then
  me timeout 90 gamescope --backend headless -W 1280 -H 720 -- /bin/sh -c "$C/xnames > /dev/null && echo inside; $C/xwin & sleep 8; $C/xnames; gamescopectl screenshot $D/back/gamescope.png; sleep 5; kill %1; echo finished" > $D/back/gamescope.log 2>&1
  grep -q '^inside' $D/back/gamescope.log && grep -q 'shown Hearth in gamescope' $D/back/gamescope.log; judge "gamescope runs an X11 program" $? $D/back/gamescope.log
  # A window whose surface is gone while the keyboard or the pointer goes to it: gamescope goes on (it stopped with an assert, and
  # Game Mode with it: Dec 24, 2026; recipes/patches/gamescope-no-surface.patch).
  for k in pointer keyboard; do
    me timeout 90 gamescope --backend headless -W 1280 -H 720 -- $C/xnosurface $k > $D/back/gamescope-no-surface-$k.log 2>&1
    grep -q '^still here' $D/back/gamescope-no-surface-$k.log; judge "gamescope goes on when the $k goes to a window without a surface" $? $D/back/gamescope-no-surface-$k.log
  done
  # A plain desktop too (labwc without a screen, which starts Xwayland), so Proton and Steam are tried whatever gamescope said.
  me WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 WLR_HEADLESS_OUTPUTS=1 labwc -C /nonexistent -s "/bin/sh -c 'echo \$DISPLAY > $R/display; exec sleep 100000'" > $D/back/labwc.log 2>&1 &
  sleep 10; X=$(cat $R/display 2>/dev/null); me DISPLAY=$X $C/xnames > /dev/null 2>&1 && say "GOOD a plain X display ($X)" || { say "BAD a plain X display ($X)"; tail -15 $D/back/labwc.log; }
else say "SKIP gamescope: no Xwayland in this system (the session's part)"; fi
# Proton, offline, without Steam: hearth-proton-run, the way every part of Hearth starts Windows programs
if [ -x /bin/python3 ]; then
  for b in 64 32; do
    t0=$(cut -d. -f1 /proc/uptime)
    me DISPLAY=$X WINEPREFIX=$H/proton-test$b WINEDEBUG=err+all,fixme-all,+loaddll PROTON_LOG=1 PROTON_LOG_DIR=$D/back timeout 300 hearth-proton-run $D/t/d3d11-$b.exe "Z:\\run\\games\\back\\d3d11-$b.bmp" > $D/back/proton$b.log 2>&1
    c=$?; echo "proton ended with $c after $(( $(cut -d. -f1 /proc/uptime) - t0 )) s"; [ $c = 0 ] || ps -eo pid,etimes,args 2>/dev/null | grep -iE 'wine|\.exe|proton' | cut -c1-200 | head -20
    cat $D/back/d3d11-$b.bmp.txt >> $D/back/proton$b.log 2>/dev/null
    grep -q 'as painted' $D/back/d3d11-$b.bmp.txt 2>/dev/null && ! grep -q WRONG $D/back/d3d11-$b.bmp.txt; judge "Proton runs a $b-bit Windows program that draws (DXVK)" $? $D/back/proton$b.log
    pkill -9 -f wineserver; pkill -9 -f '\.exe'; sleep 2
    # The same in Game Mode: in gamescope, its second display for the game as Steam does it, and gamescope's own Vulkan layer on.
    me timeout 330 gamescope --backend headless -W 1280 -H 720 --xwayland-count 2 -- /usr/bin/env ENABLE_GAMESCOPE_WSI=1 WINEPREFIX=$H/proton-test$b WINEDEBUG=err+all,fixme-all PROTON_LOG=1 PROTON_LOG_DIR=$D/back timeout 300 hearth-proton-run $D/t/d3d11-$b.exe "Z:\\run\\games\\back\\d3d11-gm$b.bmp" > $D/back/proton-gm$b.log 2>&1
    cat $D/back/d3d11-gm$b.bmp.txt >> $D/back/proton-gm$b.log 2>/dev/null
    grep -q 'as painted' $D/back/d3d11-gm$b.bmp.txt 2>/dev/null && ! grep -q WRONG $D/back/d3d11-gm$b.bmp.txt; judge "Proton runs it in gamescope too, $b-bit (Game Mode)" $? $D/back/proton-gm$b.log
    pkill -9 -f wineserver; pkill -9 -f '\.exe'; sleep 2
  done
else say "SKIP Proton: no Python in this system (the qt part)"; fi
# the network, as NetworkManager set it up
n=0; while [ $n -lt 45 ] && ! getent hosts client-update.steamstatic.com > /dev/null 2>&1; do sleep 1; n=$((n+1)); done
getent hosts client-update.steamstatic.com > $D/back/network.log 2>&1; judge "the internet answers (after $n s)" $? $D/back/network.log
{ nmcli -t device; cat /etc/resolv.conf; cat /proc/net/route; } 2>&1 | head -30
# Steam: Valve's launcher sets itself up, updates itself and gets to its sign-in window. Never signed in to.
if [ -x /bin/Xwayland ] && [ -x /bin/tar ]; then
  me mkdir -p $H/.cache/hearth/steam; me cp $D/t/steam-launcher.tar.gz $H/.cache/hearth/steam/
  me hearth-steam get > $D/back/steam-get.log 2>&1; judge "Steam is set up (hearth-steam get)" $? $D/back/steam-get.log
  # $1: the window waited for, $2: its picture's name, the rest: Steam's options
  cat > /tmp/steam-try.sh <<S
# (no graphics card with Vulkan for Steam in here, which its box would have to bring along: gamescope's Vulkan layer stays out)
unset VK_DRIVER_FILES LD_LIBRARY_PATH; export DISABLE_GAMESCOPE_WSI=1
want="\$1"; pic="\$2"; shift 2
picture() { if [ -n "\$GAMESCOPE_WAYLAND_DISPLAY" ]; then gamescopectl screenshot $D/back/\$1.png; sleep 4; else $C/xshot $D/back/\$1.ppm; fi; }
hearth-steam run -cef-disable-gpu -nobreakpad "\$@" >> $D/back/steam.log 2>&1 & p=\$!
s=0; while [ \$s -lt 60 ]; do sleep 10; s=\$((s+1)); $C/xnames > $D/back/windows-\$pic.txt 2>&1
  { echo "-- \$pic \$((s*10)) s"; cat $D/back/windows-\$pic.txt; } >> $D/back/steam-steps.log
  if grep -q "shown \$want" $D/back/windows-\$pic.txt; then sleep 30; picture \$pic; echo "SHOWN \$want after \$((s*10)) s"; break; fi
  kill -0 \$p 2>/dev/null || { echo "Steam ended by itself after \$((s*10)) s"; break; }
done
[ -e $D/back/\$pic.ppm ] || [ -e $D/back/\$pic.png ] || picture \$pic-at-the-end
hearth-steam run -shutdown; n=0; while [ \$n -lt 20 ] && kill -0 \$p 2>/dev/null; do sleep 1; n=\$((n+1)); done
S
  me DISPLAY=$X timeout 800 /bin/sh /tmp/steam-try.sh "Sign in to Steam" steam-sign-in > $D/back/steam-try.log 2>&1
  grep -q '^SHOWN Sign in to Steam' $D/back/steam-try.log; judge "Steam updates itself and reaches its sign-in window" $? $D/back/steam-try.log
  # Steam looks for missing 32-bit libraries at each start; a complaint is a window in the way of whoever starts it
  L=$H/.local/share/Steam/logs/console-linux.txt; { [ -s $L ] && ! grep -A2 'missing the following' $L; } > $D/back/steam-libraries.log 2>&1; judge "Steam misses no library" $? $D/back/steam-libraries.log
  me timeout 800 gamescope --backend headless -W 1280 -H 800 --xwayland-count 2 -e -- /bin/sh /tmp/steam-try.sh "Steam Big Picture Mode" steam-big-picture -gamepadui > $D/back/steam-gamescope.log 2>&1
  grep -q '^SHOWN Steam Big Picture Mode' $D/back/steam-gamescope.log; judge "Steam's big screen in gamescope (Game Mode)" $? $D/back/steam-gamescope.log
  echo "its windows:"; cat $D/back/windows-*.txt; tail -40 $D/back/steam.log | cut -c1-250; cp $H/.local/share/Steam/logs/*.txt $D/back/ 2>/dev/null
  ls $H/.local/share/Steam/config/loginusers.vdf 2>/dev/null && say "BAD a Steam account is here: there must never be one"
else say "SKIP Steam: this system has no Xwayland or tar yet"; fi
say "DONE"
sync; sleep 2; echo s > /proc/sysrq-trigger; sleep 1; echo u > /proc/sysrq-trigger; sleep 1; echo o > /proc/sysrq-trigger; sleep 60

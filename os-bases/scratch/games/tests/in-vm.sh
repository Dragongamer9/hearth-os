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
# A handheld's memory card, in when the PC started: opened, and given to Steam once Steam runs (a stand-in that writes down what it's
# asked; the real one comes later). Taken out and put in again, the same. Never written over: the part with nothing on it stays empty.
empty() { dd if=/dev/mmcblk0p4 bs=1M count=8 2>/dev/null | tr -d '\0' | wc -c; }
told() { for p in 1 2 3; do at="$(findmnt -n -o TARGET --source /dev/mmcblk0p$p)"; [ -n "$at" ] && grep -qxF -- "-ifrunning steam://addlibraryfolder/$at" $H/card-calls 2>/dev/null || return 1; done; }
cards() { # all three given to Steam, each by the folder it's open at
  n=0; while [ $n -lt 60 ] && ! told; do sleep 1; n=$((n+1)); done; { cat $H/card-calls; findmnt -n -o SOURCE,TARGET,FSTYPE,OPTIONS -t ext4,btrfs,exfat | grep mmcblk; tail -12 /run/log/drives.log; } > $D/back/card.log 2>&1; told; }
me mkdir -p $H/.local/bin; printf '#!/bin/sh\n[ "$1" = -ifrunning ] && { echo "$*" >> $HOME/card-calls; exit 0; }\nsleep 1000 & wait\n' > $H/.local/bin/steam; chmod 755 $H/.local/bin/steam
sleep 3; [ ! -e $H/card-calls ]; judge "Steam isn't running: the card waits" $? /dev/null
me $H/.local/bin/steam & cards; judge "a card that was in at the start goes to Steam (ext4, Btrfs, exFAT)" $? $D/back/card.log
for p in 1 3; do at="$(findmnt -n -o TARGET --source /dev/mmcblk0p$p)"; me /bin/sh -c "echo a game > '$at/mine' && cat '$at/mine'"; done > $D/back/card-write.log 2>&1; [ "$(grep -c '^a game$' $D/back/card-write.log)" = 2 ]; judge "the person can put games on it" $? $D/back/card-write.log
# (three times: a card is pulled out at any moment, also just after something was written)
c="$(ls /sys/bus/mmc/drivers/mmcblk | grep '^mmc')"; out=0; in=0
for r in 1 2 3; do
  echo "$c" > /sys/bus/mmc/drivers/mmcblk/unbind; n=0; while [ $n -lt 20 ] && findmnt -n -t ext4,btrfs,exfat | grep -q mmcblk; do sleep 1; n=$((n+1)); done; sleep 1
  { echo "-- $r: the reader: $c, the card's parts here: $(ls /sys/class/block | grep mmcblk | tr '\n' ' ')"; findmnt -n -t ext4,btrfs,exfat | grep mmcblk; ls -d /run/media/*/*; tail -5 /run/log/drives.log; } >> $D/back/card-out.log 2>&1
  findmnt -n -t ext4,btrfs,exfat | grep -q mmcblk || ls -d /run/media/*/[D-Y] 2>/dev/null | grep -q . || out=$((out+1))
  rm -f $H/card-calls; echo "$c" > /sys/bus/mmc/drivers/mmcblk/bind; cards && in=$((in+1)); sleep 7
done
say "said: card out $out, in $in of 3; last: $(tail -1 $D/back/card-out.log)"
[ $out = 3 ]; judge "taken out, it's closed and its folders are gone" $? $D/back/card-out.log; [ $in = 3 ]; judge "put in again, Steam is told again" $? $D/back/card.log
at="$(findmnt -n -o TARGET --source /dev/mmcblk0p1)"; [ "$(cat "$at/mine")" = 'a game' ] && [ "$(empty)" = 0 ] && [ -z "$(blkid -s TYPE -o value /dev/mmcblk0p4)" ]; judge "what was on it is still there, and the empty part was never formatted" $? $D/back/card.log
pkill -x steam; rm -f $H/.local/bin/steam $H/card-calls
# Game cores (Task Manager's): while a game runs it has cores of its own and the PC's services the others; after it, or when what
# looks after it dies, everybody has every core again.
# (this test is a service of the PC's itself: a game is started where signing in puts people's programs)
P=/sys/fs/cgroup/hearth/login; mkdir -p $P; put() { sleep 1; GM=$(pgrep -n -u player -x python3); echo $GM > $P/cgroup.procs; }
on() { sed -n 's/^Cpus_allowed_list:[[:space:]]*//p' /proc/$1/status; }; until_on() { n=0; while [ $n -lt 25 ]; do [ "$(on $1)" = "$2" ] && return 0; sleep 1; n=$((n+1)); done; return 1; }
systemd-run --quiet --unit=t-service sleep 3000; sleep 1; S=$(systemctl show -p MainPID --value t-service)
mkdir -p /etc/hearth; cp -a /etc/hearth/hardware.json /tmp/hardware.json 2>/dev/null; python3 - <<'PY'
import importlib.machinery, importlib.util, json
l = importlib.machinery.SourceFileLoader('hw', '/usr/libexec/nimbus/hearth-hwset'); s = importlib.util.spec_from_loader('hw', l); m = importlib.util.module_from_spec(s); l.exec_module(m)
json.dump({'game.cores': '2-3'}, open(m.SETTINGS, 'w')); print('GAMES said: Game cores are kept in', m.SETTINGS)
PY
systemd-run --quiet --unit=t-gamecores --property=Restart=no python3 /usr/libexec/nimbus/hearth-hwset gamecores; sleep 2
{ echo "service $S on $(on $S)"; me HEARTH_GAME=1 python3 -c 'import time; time.sleep(3000)' & } >> $D/back/cores.log 2>&1; put
until_on $S 0-1 && until_on $GM 2-3; c=$?; systemd-run --quiet --unit=t-later sleep 3000; sleep 1; L=$(systemctl show -p MainPID --value t-later)
{ echo "game $GM on $(on $GM), service on $(on $S), one started now on $(on $L), Hearth itself on $(on 1), this one on $(on $$)"; tail -5 /run/log/t-gamecores.log; } >> $D/back/cores.log 2>&1
say "said: $(grep '^game ' $D/back/cores.log)"
[ $c = 0 ] && [ "$(on $L)" = 0-1 ] && [ "$(on 1)" = 0-3 ]; judge "a game has its own cores, the PC's services the others" $? $D/back/cores.log
kill $GM; until_on $S 0-3 && until_on $L 0-3; judge "after the game every service has every core again" $? $D/back/cores.log
me HEARTH_GAME=1 python3 -c 'import time; time.sleep(3000)' & put; until_on $S 0-1; c=$?; kill -9 $(systemctl show -p MainPID --value t-gamecores); until_on $S 0-3; c=$c$?; echo "$c: service on $(on $S)" >> $D/back/cores.log; [ $c = 00 ]; judge "and when Game cores itself is killed in the middle of a game" $? $D/back/cores.log
systemctl set-property --runtime system.slice AllowedCPUs=9 > $D/back/cores-wrong.log 2>&1; [ $? != 0 ] && grep -q "aren't cores of this PC" $D/back/cores-wrong.log && [ "$(on $S)" = 0-3 ]; judge "cores the PC hasn't got are refused" $? $D/back/cores-wrong.log
kill $GM; systemctl stop t-service t-later t-gamecores; rm -f /etc/hearth/hardware.json; [ -e /tmp/hardware.json ] && cp -a /tmp/hardware.json /etc/hearth/hardware.json
# MangoHud's layer goes into a program that asks for it, of both kinds, and its preload for OpenGL finds the right one by itself
for b in 64 32; do
  me MANGOHUD=1 MANGOHUD_CONFIG=fps_only VK_LOADER_DEBUG=layer $C/vkdraw$b > $D/back/mangohud$b.log 2>&1; c=$?
  [ $c = 0 ] && grep -q "Insert instance layer.*[Mm]ango[Hh]ud" $D/back/mangohud$b.log && grep -q "/usr/lib$([ $b = 32 ] && echo 32)/mangohud/libMangoHud.so" $D/back/mangohud$b.log; judge "MangoHud is in a $b-bit Vulkan program" $? $D/back/mangohud$b.log
done
for p in $C/hello32 /bin/true; do me mangohud $p > $D/back/mangohud-gl.log 2>&1; [ $? = 0 ] && ! grep -q "cannot be preloaded" $D/back/mangohud-gl.log; judge "mangohud $(basename $p)" $? $D/back/mangohud-gl.log; done
# GameMode: your message bus starts it when a game asks, and it knows the game is gone afterwards
# (a program that uses the system's C library, as games do: Hearth's own sleep and sh are whole by themselves, nothing can be put into them)
me gamemoderun python3 -c 'import time; time.sleep(8)' > $D/back/gamemode-run.log 2>&1 & g=$!
sleep 3; { me gamemoded -s; me gamemodelist; cat $D/back/gamemode-run.log; } > $D/back/gamemode.log 2>&1; grep -q 'gamemode is active' $D/back/gamemode.log; judge "GameMode is on while a game runs" $? $D/back/gamemode.log; wait $g
sleep 1; me gamemoded -s > $D/back/gamemode-after.log 2>&1; grep -q 'gamemode is inactive' $D/back/gamemode-after.log; judge "and off after it" $? $D/back/gamemode-after.log
me LD_PRELOAD=libgamemodeauto.so.0 $C/hello32 > $D/back/gamemode32.log 2>&1; [ $? = 0 ] && ! grep -q 'cannot be preloaded' $D/back/gamemode32.log; judge "GameMode's 32-bit half" $? $D/back/gamemode32.log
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
  me WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 WLR_HEADLESS_OUTPUTS=1 labwc -C /nonexistent -s "/bin/sh -c 'echo \$DISPLAY > $R/display; echo \$WAYLAND_DISPLAY > $R/wayland; exec sleep 100000'" > $D/back/labwc.log 2>&1 &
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
  grep -q '"percent": 100' $D/back/steam-get.log; judge "and it says how far it is" $? $D/back/steam-get.log
  # $1: the window waited for, $2: its picture's name, the rest: Steam's options
  cat > /tmp/steam-try.sh <<S
# (no graphics card with Vulkan for Steam in here, which its box would have to bring along: gamescope's Vulkan layer stays out)
unset VK_DRIVER_FILES LD_LIBRARY_PATH; export DISABLE_GAMESCOPE_WSI=1
want="\$1"; pic="\$2"; shift 2
picture() { if [ -n "\$GAMESCOPE_WAYLAND_DISPLAY" ]; then gamescopectl screenshot $D/back/\$1.png; sleep 4; else WAYLAND_DISPLAY=\$(cat $R/wayland) grim $D/back/\$1.png; fi; }   # (the X display has no picture of its own there: its windows are labwc's)
hearth-steam run -cef-disable-gpu -nobreakpad "\$@" >> $D/back/steam.log 2>&1 & p=\$!
s=0; while [ \$s -lt 60 ]; do sleep 10; s=\$((s+1)); $C/xnames > $D/back/windows-\$pic.txt 2>&1
  { echo "-- \$pic \$((s*10)) s"; cat $D/back/windows-\$pic.txt; } >> $D/back/steam-steps.log
  if grep -q "shown \$want" $D/back/windows-\$pic.txt; then hearth-steam status > $D/back/status-open.txt; sleep 30; picture \$pic; echo "SHOWN \$want after \$((s*10)) s"; break; fi
  kill -0 \$p 2>/dev/null || { echo "Steam ended by itself after \$((s*10)) s"; break; }
done
[ -e $D/back/\$pic.ppm ] || [ -e $D/back/\$pic.png ] || picture \$pic-at-the-end
hearth-steam run -shutdown; n=0; while [ \$n -lt 20 ] && kill -0 \$p 2>/dev/null; do sleep 1; n=\$((n+1)); done
S
  # Decky Loader beside the real Steam, as in Game Mode (nimbus-session starts it the same way, and Steam's flag for it is set first):
  # Steam has to come up the same.
  me mkdir -p $H/homebrew; me touch $H/.steam/steam/.cef-enable-remote-debugging; systemctl start hearth-decky@player.service
  me DISPLAY=$X timeout 800 /bin/sh /tmp/steam-try.sh "Sign in to Steam" steam-sign-in > $D/back/steam-try.log 2>&1
  grep -q '^SHOWN Sign in to Steam' $D/back/steam-try.log; judge "Steam updates itself and reaches its sign-in window" $? $D/back/steam-try.log
  grep -q '"running": true' $D/back/status-open.txt; judge "hearth-steam says Steam is open while it is" $? $D/back/status-open.txt
  systemctl is-active hearth-decky@player.service > $D/back/decky.log 2>&1; c=$?; cat /run/log/hearth-decky@player.log >> $D/back/decky.log; judge "Decky Loader runs beside Steam" $c $D/back/decky.log
  grep -iE 'inject|connect|sharedjs|tab' $D/back/decky.log | tail -5 | cut -c1-250 | sed 's/^/GAMES said by Decky: /'
  # Every 32-bit file of Steam's and Proton's: is what it's linked to here?
  python3 /usr/share/hearth/libs32.py $H/.local/share/Steam /usr/share/hearth/proton > $D/back/libs32.log 2>&1; judge "the 32-bit libraries Steam and Proton are linked to are all here" $? $D/back/libs32.log; sed 's/^/GAMES libs32: /' $D/back/libs32.log | cut -c1-1500
  # Steam looks for missing 32-bit libraries at each start; a complaint is a window in the way of whoever starts it
  L=$H/.local/share/Steam/logs/console-linux.txt; { [ -s $L ] && ! grep -A2 'missing the following' $L; } > $D/back/steam-libraries.log 2>&1; judge "Steam misses no library" $? $D/back/steam-libraries.log
  me timeout 800 gamescope --backend headless -W 1280 -H 800 --xwayland-count 2 -e -- /bin/sh /tmp/steam-try.sh "Steam Big Picture Mode" steam-big-picture -gamepadui > $D/back/steam-gamescope.log 2>&1
  grep -q '^SHOWN Steam Big Picture Mode' $D/back/steam-gamescope.log; judge "Steam's big screen in gamescope (Game Mode)" $? $D/back/steam-gamescope.log
  # Off again: Steam goes, what's yours stays (never while it's open).
  me mkdir -p $H/.local/share/Steam/steamapps; me touch $H/.local/share/Steam/steamapps/mine; systemctl stop hearth-decky@player.service
  me hearth-steam remove > $D/back/steam-remove.log 2>&1; c=$?; [ $c = 0 ] && [ ! -e $H/.local/share/Steam/steam.sh ] && [ -e $H/.local/share/Steam/steamapps/mine ] && me hearth-steam status | grep -q '"installed": false'; judge "hearth-steam remove takes Steam off and leaves the games" $? $D/back/steam-remove.log
  echo "its windows:"; cat $D/back/windows-*.txt; tail -40 $D/back/steam.log | cut -c1-250; cp $H/.local/share/Steam/logs/*.txt $D/back/ 2>/dev/null
  ls $H/.local/share/Steam/config/loginusers.vdf 2>/dev/null && say "BAD a Steam account is here: there must never be one"
else say "SKIP Steam: this system has no Xwayland or tar yet"; fi
say "DONE"
sync; sleep 2; echo s > /proc/sysrq-trigger; sleep 1; echo u > /proc/sysrq-trigger; sleep 1; echo o > /proc/sysrq-trigger; sleep 60

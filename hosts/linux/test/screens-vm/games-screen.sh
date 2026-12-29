#!/bin/bash
# What the virtual PC shows about the screen games open on (games-screen-vm.yml). ok/BAD lines are the results.
R=$XDG_RUNTIME_DIR; C=$(ls -d /sys/class/drm/card*-Virtual-1 | head -1); CARD=$(basename "$C" -Virtual-1)
TV=Virtual-1; LCD=Virtual-2
ok() { echo "ok $*"; }; bad() { echo "BAD $*"; }
is() { if [ "$2" = "$3" ]; then ok "$1: $2"; else bad "$1: '$2', should be '$3'"; fi; }
poke() { udevadm trigger --action=change "/sys/class/drm/$CARD"; }
unplug() { echo off > "/sys/class/drm/$CARD-$1/status"; poke; }
plug() {   # back in, with its EDID (the virtual card reads it again only when the host changes something; labwc waits meanwhile)
  kill -STOP $LAB 2>/dev/null; echo detect > "/sys/class/drm/$CARD-$1/status"; echo AGAIN
  for i in $(seq 40); do [ "$(wc -c < "/sys/class/drm/$CARD-$1/edid")" = 128 ] && break; sleep 0.25; done
  echo detect > "/sys/class/drm/$CARD-$1/status"; [ "$(wc -c < "/sys/class/drm/$CARD-$1/edid")" = 128 ] || echo "note: $1 is back without its EDID"
  kill -CONT $LAB 2>/dev/null; poke; }
D=$(ls -d /sys/kernel/debug/dri/*/$TV | head -1); D=${D%/*}
cat /ci/tv.bin > "$D/$TV/edid_override"; cat /ci/cooler.bin > "$D/$LCD/edid_override"
for i in $(seq 60); do [ "$(python3 /repo/hosts/linux/desktop/shell/hearth_main_screen.py coolers)" = $LCD ] && head -1 "/sys/class/drm/$CARD-$TV/modes" | grep -q 3840x2160 && break; sleep 2; done
echo EDIDS-READ; sleep 10
is "the kernel knows the cooler by its name" "$(python3 /repo/hosts/linux/desktop/shell/hearth_main_screen.py coolers)" "$LCD"
Xwayland -version 2>&1 | head -1

export LIBSEAT_BACKEND=builtin SEATD_VTBOUND=0 WLR_RENDERER=pixman HEARTH_WM=labwc XDG_CURRENT_DESKTOP=Nimbus:wlroots XDG_SESSION_TYPE=wayland QT_QPA_PLATFORM=wayland QT_QUICK_BACKEND=software
mkdir -p ~/.config/nimbus ~/.config/labwc; cp /repo/hosts/linux/desktop/labwc/rc.xml ~/.config/labwc/
echo '{"on":true}' > ~/.config/nimbus/cooler-screen.json
saved() {   # his screens: the TV at 640,0, the cooler's far to the right. $1: "Put my screen settings back"
  echo '{"version":1,"reconnectRestore":'$1',"outputs":{"'$TV'":{"enabled":true,"mode":{"w":2560,"h":1440,"r":119.998},"scale":1.5,"pos":{"x":640,"y":0},"rotation":"normal"},"'$LCD'":{"enabled":true,"scale":1,"pos":{"x":3688,"y":0},"rotation":"normal"}}}' > ~/.config/nimbus/screens.json; }
layout() {   # layout COOLER-POS TV-MODE TV-SCALE TV-POS
  wlr-randr --output $TV --on --mode $2 --scale $3 --pos $4 || echo "note: the TV didn't take $*"
  wlr-randr --output $LCD --on --pos $1 || wlr-randr --output $LCD --on || echo "note: the cooler's screen didn't go on: $(grep -aiE 'error|fail' /tmp/labwc.log | tail -3 | cut -c1-200 | tr '\n' '|')"
  sleep 1; }
start() {   # start COPY true|false: signing in, up to Mantel being there
  saved $2; unset WAYLAND_DISPLAY DISPLAY
  for t in 1 2 3; do
  rm -f $R/wayland-*; labwc -d > /tmp/labwc.log 2>&1 & LAB=$!
  for i in $(seq 40); do W=$(ls $R 2>/dev/null | grep -E '^wayland-[0-9]+$' | head -1); [ -n "$W" ] && break; kill -0 $LAB 2>/dev/null || break; sleep 0.5; done
  [ -n "$W" ] && break; echo "note: labwc try $t: $(tail -5 /tmp/labwc.log | cut -c1-160 | tr '\n' '|')"; sleep 5; done
  export WAYLAND_DISPLAY=$W DISPLAY=:0 LABWC_PID=$LAB HEARTH_DESKTOP_PID=$LAB; sleep 2
  [ -n "$W" ] || { bad "labwc didn't start"; return 1; }
  unplug $TV; sleep 2; plug $TV; sleep 2      # (the TV comes on after the cooler's screen, so X11 lists the cooler's first, as on his PC)
  layout 3688,0 2560x1440@119.998Hz 1.5 640,0
  is "both screens are on" "$(wlr-randr --json | python3 -c 'import json,sys;print(*sorted(o["name"] for o in json.load(sys.stdin) if o["enabled"]))')" "$TV $LCD"
  quickshell -p "$1/hosts/linux/desktop/shell" > /tmp/qs.log 2>&1 & QS=$!
  for i in $(seq 90); do grep -q 'Mantel: loaded in' /tmp/qs.log && break; kill -0 $QS 2>/dev/null || break; sleep 1; done
  grep -o 'Mantel: loaded in.*' /tmp/qs.log | head -1; sleep 8; }
end() { kill $LAB; wait $LAB 2>/dev/null; for i in 1 2 3 4 5 6 7 8; do pgrep -x labwc > /dev/null || break; sleep 1; done; pkill -9 -x labwc; sleep 3
  echo "after signing out: watchers $(pgrep -fc 'hearth-screens xwatch')"; kill $QS 2>/dev/null; pkill -9 Xwayland; rm -f /tmp/.X0-lock /tmp/.X11-unix/X0; sleep 2; }
game() { python3 /ci/xgame.py "$@" 2>&1 | tail -1; }
open() { python3 /ci/xgame.py 9999 > /tmp/open.txt 2>&1 & OPEN=$!; sleep 3; }     # a program that stays open, as Steam does
shut() { kill $OPEN 2>/dev/null; wait $OPEN 2>/dev/null; }
mons() { xrandr --listmonitors 2>&1 | awk 'NR>1{print $2}' | tr -d + | tr '\n' ' ' | sed 's/ $//'; }                    # "*Virtual-1" is the primary
gone() { for i in $(seq $1); do pgrep -x Xwayland > /dev/null || { echo "ended after $i s"; return; }; sleep 1; done; echo "still there after $1 s"; }
star() { mons | tr ' ' '\n' | grep '^\*' || echo none; }

# The TV's size as the desktop gives it to X11 programs (2560 x 1440 at 150 %: 1706 x 960)
want() { wlr-randr --json | python3 -c '
import json, sys
o = next(x for x in json.load(sys.stdin) if x["name"] == "'$TV'"); m = next(m for m in o["modes"] if m["current"])
print("%dx%d" % (m["width"] / o["scale"], m["height"] / o["scale"]))'; }
fits() { is "$1" "$(game)" "$(want) primary $TV"; }
crash() {   # crash LABEL COPY: Xwayland crashes with a program open; does labwc live, and is the next one right?
  local n=0 good=0
  for i in 1 2 3 4 5; do
    open; sleep 3; pkill -9 -x Xwayland; sleep 3; shut
    if kill -0 $LAB 2>/dev/null; then open; [ "$(star)" = "*$TV" ] && good=$((good+1)); shut; else n=$((n+1)); tail -3 /tmp/labwc.log | cut -c1-200; end; start $2 true || return; fi; done
  echo "RESULT $1: Xwayland crashed 5 times: labwc itself ended $n times; the TV was primary on the next one $good times"; CRASHED=$n; GOOD=$good; }
echo "== before"
start /repo-old true || exit 0
open; echo "monitors: $(mons)"; FAULT=
none() { python3 -c 'from Xlib import display as d; x = d.Display(); x.screen().root.xrandr_set_output_primary(0); x.sync()'; }
while read -r l; do   # xrandr moves the screens so that they begin at 0,0 and asks for a new screen size: refused where they don't
  layout $l; none; sleep 1; echo "without a primary: $(mons); a game: $(game)"; e=$(xrandr --output $TV --primary 2>&1 | tr '\n' ' ' | tr -s ' ' | cut -c1-130)
  echo "xrandr --primary, cooler and TV $l: $(mons) ${e:-no error}; $(xrandr 2>/dev/null | head -1)"
  [ -n "$e" ] && [ -z "$FAULT" ] && FAULT=$l
done <<'L'
3688,0 2560x1440@119.998Hz 1.5 640,0
3688,0 2560x1440@119.998Hz 1.25 640,0
0,0 2560x1440@119.998Hz 1.25 640,0
2048,0 2560x1440@119.998Hz 1.25 0,0
0,600 2560x1440@119.998Hz 1.25 640,600
L
[ -n "$FAULT" ] && { layout $FAULT; none; sleep 1; }
echo "before: $(python3 /repo-old/hosts/linux/desktop/shell/hearth-screens xprimary 2>&1 | tail -1 | cut -c1-400)"
B=$(game); echo "RESULT before, $FAULT: a game opens at $B; primary $(star)"
case "$B" in 640x480*) ok "the fault shows as the owner had it: $B" ;; *) bad "the fault didn't show: $B" ;; esac
if [ -n "$FAULT" ]; then
  python3 /repo/hosts/linux/desktop/shell/hearth-screens xprimary 2>/dev/null | cut -c1-300; fits "the same Xwayland, the new way: a game"; fi
shut; crash before /repo-old; end

try() {   # try LABEL true|false
  echo "== $1"
  start /repo $2 || return
  is "$1: one watcher" "$(pgrep -fc 'hearth-screens xwatch')" 1; P=$(pgrep -f 'hearth-screens xwatch' | head -1)
  echo "$1: Xwayland with no X11 program open: $(gone 14)"
  is "$1: Xwayland isn't started for it" "$(pgrep -xc Xwayland)" 0
  open; is "$1: the first program at sign-in; then the primary" "$(star)" "*$TV"; echo "$1: that very first program itself got $(cat /tmp/open.txt)"; echo "monitors: $(mons)"
  fits "$1: a game"
  echo "$1: hearth-screens xprimary: $(python3 /repo/hosts/linux/desktop/shell/hearth-screens xprimary 2>/dev/null | cut -c1-300)"
  unplug $TV; sleep 4; echo "$1: the TV is off: monitors $(mons)"; is "$1: the TV off, the cooler's isn't primary" "$(star)" none
  plug $TV; sleep 1; echo "$1: 1 s after it's back: $(mons)"; sleep 5; is "$1: the TV is back" "$(star)" "*$TV"; [ $2 = true ] && { sleep 6; fits "$1: a game after that"; }
  unplug $TV; sleep 1; plug $TV; sleep 2; unplug $TV; sleep 1; plug $TV; sleep 8; is "$1: off and on twice" "$(star)" "*$TV"
  python3 - <<P
from Xlib import display
d = display.Display(); r = d.screen().root; res = r.xrandr_get_screen_resources_current()
r.xrandr_set_output_primary(next(o for o in res.outputs if d.xrandr_get_output_info(o, res.config_timestamp).name == '$LCD')); d.sync()
P
  sleep 3; is "$1: another program made the cooler's primary: not for long" "$(star)" "*$TV"
  shut; G=$(gone 20); echo "$1: the last program closed: Xwayland $G"; is "$1: the watcher doesn't keep Xwayland open" "$(pgrep -xc Xwayland)" 0
  open; is "$1: Xwayland again, the next one" "$(star)" "*$TV"; fits "$1: a game on it"
  a=$(awk '{print $14+$15}' /proc/$P/stat); v=$(awk '/ctxt/{n+=$2} END{print n}' /proc/$P/status); sleep 20
  is "$1: at rest, 20 s: ticks and wake-ups" "$(( $(awk '{print $14+$15}' /proc/$P/stat) - a )) $(( $(awk '/ctxt/{n+=$2} END{print n}' /proc/$P/status) - v ))" "0 0"
  echo "$1: the watcher's memory: $(awk '/RssAnon|VmRSS/{printf "%s %d MB ", $1, $2/1024}' /proc/$P/status)"
  shut; }
try after true
echo "== a program that looks the very moment Xwayland starts"
for w in 0 0 0 0 0 0.05 0.05 0.2 0.2 0.5; do gone 20 > /dev/null; echo "looks after $w s: $(game 0 $w)"; done
echo "== a program open for a moment only"; gone 20 > /dev/null; xrandr > /dev/null 2>&1; sleep 1; echo "Xwayland $(gone 20)"; is "a short program: Xwayland still ends" "$(pgrep -xc Xwayland)" 0
crash after /repo; is "after a crash of Xwayland the next one is right" "$((GOOD + CRASHED))" 5
for i in 1 2; do end; start /repo true; echo "the first program at a new sign-in, looking at once: $(game 0)"; done
grep 'Games screen' ~/.local/state/nimbus/settings-events.log | tail -30 | cut -c1-200
end; is "no watcher after signing out" "$(pgrep -fc 'hearth-screens xwatch')" 0
try "signed in again, settings not put back" false
end; is "no watcher after signing out again" "$(pgrep -fc 'hearth-screens xwatch')" 0
echo "EVERYTHING-TRIED"

#!/bin/bash
# What the virtual PC shows (screens-vm.yml). ok/BAD lines are the results.
R=$XDG_RUNTIME_DIR; C=$(ls -d /sys/class/drm/card*-Virtual-1 | head -1); CARD=$(basename "$C" -Virtual-1)
TV=Virtual-1; LCD=Virtual-2
ok() { echo "ok $*"; }; bad() { echo "BAD $*"; }
is() { if [ "$2" = "$3" ]; then ok "$1: $2"; else bad "$1: '$2', should be '$3'"; fi; }
poke() { udevadm trigger --action=change "/sys/class/drm/$CARD"; }
unplug() { echo off > "/sys/class/drm/$CARD-$1/status"; poke; }
# Back in, with its EDID: the virtual card forgets it when a screen is forced off, and reads it again only when the host
# changes something. labwc waits meanwhile, so it sees what a real card gives: a screen that is there, with its modes.
plug() {
  kill -STOP $LAB 2>/dev/null; echo detect > "/sys/class/drm/$CARD-$1/status"; echo AGAIN
  for i in $(seq 40); do [ "$(wc -c < "/sys/class/drm/$CARD-$1/edid")" = 128 ] && break; sleep 0.25; done
  echo detect > "/sys/class/drm/$CARD-$1/status"; [ "$(wc -c < "/sys/class/drm/$CARD-$1/edid")" = 128 ] || echo "note: $1 is back without its EDID"
  kill -CONT $LAB 2>/dev/null; poke; }
D=$(ls -d /sys/kernel/debug/dri/*/$TV | head -1); D=${D%/*}
cat /ci/tv.bin > "$D/$TV/edid_override"; cat /ci/cooler.bin > "$D/$LCD/edid_override"
for i in $(seq 60); do [ "$(python3 /repo/hosts/linux/desktop/shell/hearth_main_screen.py coolers)" = $LCD ] && head -1 "/sys/class/drm/$CARD-$TV/modes" | grep -q 3840x2160 && break; sleep 2; done
echo EDIDS-READ; sleep 10
for s in $TV $LCD; do echo "screen $s $(cat /sys/class/drm/$CARD-$s/status) $(wc -c < /sys/class/drm/$CARD-$s/edid) $(head -3 /sys/class/drm/$CARD-$s/modes | tr '\n' ' ')"; done
is "the kernel knows the cooler by its name" "$(python3 /repo/hosts/linux/desktop/shell/hearth_main_screen.py coolers)" "$LCD"

export LIBSEAT_BACKEND=builtin SEATD_VTBOUND=0 WLR_RENDERER=pixman HEARTH_WM=labwc XDG_CURRENT_DESKTOP=Nimbus:wlroots XDG_SESSION_TYPE=wayland QT_QPA_PLATFORM=wayland QT_QUICK_BACKEND=software
mkdir -p ~/.config/nimbus ~/.config/labwc
saved() { echo '{"version":1,"outputs":{"'$TV'":{"enabled":true,"mode":{"w":2560,"h":1440,"r":119.998},"scale":1.25,"pos":{"x":640,"y":0},"rotation":"normal"}}}' > ~/.config/nimbus/screens.json; }
saved
mkfifo /tmp/mouse; python3 /ci/mouse.py < /tmp/mouse > /tmp/mouse.log 2>&1 & exec 7> /tmp/mouse; sleep 1
start() {   # start: a fresh labwc
  unset WAYLAND_DISPLAY DISPLAY       # (the last desktop's: labwc would try to open inside it)
  for t in 1 2 3; do
  rm -f $R/wayland-*; labwc -d > /tmp/labwc.log 2>&1 & LAB=$!
  for i in $(seq 40); do W=$(ls $R 2>/dev/null | grep -E '^wayland-[0-9]+$' | head -1); [ -n "$W" ] && break; kill -0 $LAB 2>/dev/null || break; sleep 0.5; done
  [ -n "$W" ] && break; echo "note: labwc try $t: $(grep -iE 'error|fail' /tmp/labwc.log | head -6 | cut -c1-160 | tr '\n' '|')"; sleep 5; done
  export WAYLAND_DISPLAY=$W DISPLAY=:0 LABWC_PID=$LAB HEARTH_DESKTOP_PID=$LAB; sleep 2
  [ -n "$W" ] || { bad "labwc didn't start: $(tail -5 /tmp/labwc.log | tr '\n' '|')"; return 1; }
}
end() { kill $LAB; wait $LAB 2>/dev/null; for i in 1 2 3 4 5 6 7 8; do pgrep -x labwc > /dev/null || break; sleep 1; done; pkill -9 -x labwc; pkill -9 Xwayland; rm -f /tmp/.X0-lock /tmp/.X11-unix/X0; sleep 2; }
# "2560x1440@120 1.25 640,0", or off / gone
now() { wlr-randr --json 2>/dev/null | python3 -c '
import json, sys
o = next((x for x in json.load(sys.stdin) if x["name"] == sys.argv[1]), None)
m = next((m for m in (o or {}).get("modes", []) if m.get("current")), None)
print("gone" if o is None else "off" if not o["enabled"] or not m else "%dx%d@%d %g %d,%d" % (m["width"], m["height"], round(m["refresh"]), o["scale"], o["position"]["x"], o["position"]["y"]))' "$1" 2>/dev/null || echo "no desktop"; }
GOOD="2560x1440@120 1.25 640,0"
# Where the pointer is, from the graphics card itself (its cursor plane): "Virtual-1 at 700,300", or "nowhere"
pointer() { python3 - "$D/state" <<'P'
import re, sys
t = open(sys.argv[1]).read()
crtc = dict(re.findall(r'connector\[\d+\]: (\S+)\n\s+crtc=(\S+)', t))
on = {v: k for k, v in crtc.items()}
for p in re.split(r'\n(?=plane\[)', t):
    c, pos = re.search(r'\n\s+crtc=(crtc-\d+)', p), re.search(r'crtc-pos=(\d+)x(\d+)([+-]\d+)([+-]\d+)', p)
    if p.startswith('plane[') and c and pos and int(pos[1]) <= 256 and not re.search(r'\n\s+fb=0\b', p):
        print('%s at %d,%d' % (on.get(c[1], c[1]), int(pos[3]), int(pos[4])))
        break
else:
    print('nowhere')
P
}
cursor() {   # is the pointer on this screen? (a screen the desktop doesn't have can't even be pictured)
  grim -o "$1" -t ppm /tmp/a.ppm 2>/dev/null || { echo "no such screen"; return; }
  case "$(pointer)" in "$1 "*) echo yes ;; *) echo no ;; esac; }

mantel() {  # mantel DIR: start its taskbar and all from that copy
  quickshell -p "$1/hosts/linux/desktop/shell" > /tmp/qs.log 2>&1 & QS=$!
  for i in $(seq 90); do grep -q 'Mantel: loaded in' /tmp/qs.log && break; kill -0 $QS 2>/dev/null || break; sleep 1; done
  grep -o 'Mantel: loaded in.*' /tmp/qs.log | head -1; sleep 8; }

why() {   # the mode didn't come back: what the desktop says, and what it does when asked again by hand
  echo "why $1: now $(now $TV); modes $(wlr-randr --output $TV | grep Hz | tr -s ' ' | tr '\n' ';')"
  tail -4 ~/.local/state/hearth/*.log ~/.local/share/nimbus/*.log 2>/dev/null | cut -c1-500 | sed "s/^/why $1: /"
  grep -aE 'ERROR|INFO|commit|mode' /tmp/labwc.log | tail -25 | cut -c1-200 | sed "s/^/why $1: labwc /"
  n=$(wc -l < /tmp/labwc.log); wlr-randr --output $TV --mode 2560x1440@119.998Hz 2>&1 | sed "s/^/why $1: wlr-randr /"; sleep 2
  echo "why $1: asked by hand: $(now $TV)"; tail -n +$((n+1)) /tmp/labwc.log | tail -12 | cut -c1-220 | sed "s/^/why $1: then /"; }
morning() {   # morning COPY LABEL
  O1=none; O2=none; saved; start || return; python3 "$1/hosts/linux/desktop/shell/hearth-screens" restore > /dev/null; sleep 1
  echo "$2: labwc lists $(wlr-randr --output $TV 2>/dev/null | grep -c Hz) modes"; is "$2: at the start" "$(now $TV)" "$GOOD"
  mantel "$1"
  is "$2: Mantel is up" "$(now $TV)" "$GOOD"
  unplug $TV; sleep 3; echo "$2: the TV is off: $(now $TV)"; plug $TV; sleep 1; echo "$2: 1 s after it's back: $(now $TV)"; sleep 11
  echo "RESULT $2, away once: $(now $TV)"; O1=$(now $TV); [ "$O1" = "$GOOD" ] || why "$2"
  sleep 5
  unplug $TV; sleep 2; plug $TV; sleep 4; unplug $TV; sleep 1; plug $TV; sleep 15
  echo "RESULT $2, away twice within 10 s: $(now $TV)"; O2=$(now $TV)
}
morning /repo-old before
case "$O2" in "$GOOD") echo "note: the fault didn't show" ;; *) ok "the fault shows as the owner had it: $O2" ;; esac
kill $QS; end
morning /repo after
is "after: away once" "$O1" "$GOOD"; is "after: away twice" "$O2" "$GOOD"
is "the saved settings aren't touched" "$(python3 -c 'import json;print(json.load(open("/root/.config/nimbus/screens.json"))["outputs"]["'$TV'"]["mode"]["w"])')" 2560
fresh() { rm -f $R/hearth/screens-now.json; }     # (each part by itself: not counted with the ones before)
fresh
# lost its settings without going away (as if another program did): once, and not again
wlr-randr --output $TV --mode 3840x2160 --scale 1 --pos 0,0; sleep 8; is "after: reset without going away" "$(now $TV)" "$GOOD"
wlr-randr --output $TV --mode 3840x2160 --scale 1 --pos 0,0; sleep 8; is "after: asked for again: left alone" "$(now $TV)" "3840x2160@60 1 0,0"
python3 /repo/hosts/linux/desktop/shell/hearth-screens restore > /dev/null; sleep 1
fresh
# trying 4K in Settings > Display (apply, not kept) while the TV blinks because of it
python3 /repo/hosts/linux/desktop/shell/hearth-screens apply '{"outputs":{"'$TV'":{"mode":{"w":3840,"h":2160,"r":60},"scale":2}}}' > /dev/null
unplug $TV; sleep 1; plug $TV; sleep 8; is "after: what you're trying comes back, not the saved one" "$(now $TV)" "3840x2160@60 2 640,0"
python3 /repo/hosts/linux/desktop/shell/hearth-screens restore > /dev/null; sleep 1
# a TV that drops out every time: it stops
fresh; n=0; for i in 1 2 3 4 5 6; do unplug $TV; sleep 1; plug $TV; sleep 6; [ "$(now $TV)" = "$GOOD" ] && n=$((n+1)); done; echo "RESULT a TV that keeps dropping: put back $n of 6 times"; [ $n -le 3 ] && ok "it doesn't go round in circles" || bad "put back $n times"
sleep 140; is "after: still for a while: one more try" "$(now $TV)" "$GOOD"
grep -iE 'error|reconnect' /tmp/qs.log | grep -iE 'shell.qml|reconnect|variants' | head -5
kill $QS; end

echo "== the cooler's screen"
[ -x /ci/hearth-cooler-kms ] || exit 0
saved; start || exit 0
python3 /repo/hosts/linux/desktop/shell/hearth-screens restore > /dev/null
wlr-randr --output $LCD --on --pos 3688,0; sleep 1
echo "as it is today: TV $(now $TV), cooler $(now $LCD)"; echo "SHOT today"; sleep 3
echo "0 0" >&7; echo "-9000 200" >&7; echo "9 9 12" >&7; sleep 1; echo "today: the pointer is $(pointer)"; echo "mouse: $(tail -2 /tmp/mouse.log | tr '\n' ' ') $(grep -c 'CI mouse' /tmp/labwc.log); today: the pointer on the cooler's screen: $(cursor $LCD)"
echo "9000 0" >&7; echo "-9 0 12" >&7; sleep 1; P=$(cursor $LCD); [ "$P" = yes ] && ok "the fault shows: one quick move jumps the 1000 px gap" || echo "note: the pointer is $(pointer); on the cooler's screen after a quick move: $P"
xrandr --listmonitors 2>&1 | head -4 | sed 's/^/today, X11: /'
python3 - > /ci/face.bgrx <<'P'
import sys
sys.stdout.buffer.write(b''.join(bytes((40 + y // 4, 120, 230 if (x // 80 + y // 80) % 2 else 60, 255)) for y in range(480) for x in range(640)))
P
F=$R/hearth/cooler-frame; mkdir -p $R/hearth
face() { cp /ci/face.bgrx $F.tmp; mv $F.tmp $F; }
python3 /ci/cooler-screen-probe.py 2>&1 | sed 's/^/probe: /'; is "the probe changed nothing" "$(now $LCD)" "640x480@60 1 3688,0"
/ci/hearth-cooler-kms --offers | sed 's/^/offered: /'
lend() { /ci/hearth-cooler-kms --wayland --connector $LCD 2>> /tmp/kms.log & K=$!; for i in 1 2 3 4 5 6 7 8 9 10; do [ -e $F.leased ] && break; sleep 0.5; done; }
lend; is "lent by stock labwc" "$(head -1 $F.leased 2>/dev/null)" "$LCD"
face; sleep 2; [ -s $F.taken ] && ok "the face is drawn" || bad "no face: $(tail -3 /tmp/kms.log)"
echo "SHOT lent"; sleep 3
echo "lent: TV $(now $TV), cooler $(now $LCD)"
grep -E 'crtc\[|active=|fb=' "$D/state" 2>/dev/null | tr '\n' ' ' | tr -s '\t ' | cut -c1-600
one() {  # nothing on the desktop has it
  is "$1: wlr-randr lists" "$(wlr-randr --json | python3 -c 'import json,sys;print(" ".join(o["name"] for o in json.load(sys.stdin) if o["enabled"]))')" "$TV"
  is "$1: X11 programs see" "$(xrandr --listmonitors 2>/dev/null | awk 'NR>1{print $NF}' | tr '\n' ' ')" "$TV "
  is "$1: a screenshot of it" "$(cursor $LCD)" "no such screen"
  for v in "9000 0" "0 9000" "-9000 0" "0 -9000" "9000 0" "700 30 40" "-9 -9 12"; do echo "$v" >&7; done; sleep 2
  echo "$1: the pointer is $(pointer)"; is "$1: the pointer stays on the TV" "$(cursor $TV)" yes; }
one lent
python3 /ci/seen.py | sed 's/^/a Wayland program sees: /'
wlopm --off '*' ; sleep 1; wlopm --on '*'; sleep 2; is "after the screens were off and on" "$(head -1 $F.leased) $(kill -0 $K 2>/dev/null && echo runs)" "$LCD runs"; one "after off and on"
python3 /repo/hosts/linux/desktop/shell/hearth-screens restore reconnect '{"back":["'$TV'"],"reset":[]}' | cut -c1-200; one "after a restore"
unplug $TV; sleep 3; plug $TV; sleep 3; is "the TV went and came: still lent" "$(head -1 $F.leased) $(kill -0 $K 2>/dev/null && echo runs)" "$LCD runs"; one "after the TV came back"
t0=$(awk '{print $14+$15}' /proc/$K/stat); sleep 10; t1=$(awk '{print $14+$15}' /proc/$K/stat); echo "at rest: $((t1-t0)) ticks in 10 s"
is "the mark names its process" "$(tail -1 $F.leased)" "$K"
# Settings > Power's screens off, with "Turn off with the other screens when the PC is idle" on, then off
P=/repo/hosts/linux/desktop/shell/hearth-screen-power; echo '{"on":true,"offIdle":true}' > ~/.config/nimbus/cooler-screen.json
sh $P off; [ -e $F.off ] && ok "goes off with the others when chosen" || bad "doesn't go off with the others"; sh $P on; [ -e $F.off ] && bad "stayed off" || ok "and on again"
echo '{"on":true}' > ~/.config/nimbus/cooler-screen.json; sh $P off; [ -e $F.off ] && bad "went off though not chosen" || ok "stays on when not chosen"; sh $P on; sleep 1
touch $F.off; sleep 1; echo "SHOT off"; sleep 3; rm $F.off; sleep 1; echo "SHOT on-again"; sleep 3
kill -9 $K; sleep 3; echo "the helper was killed: cooler $(now $LCD)"; rm -f $F.leased; lend; face; sleep 1; is "lent again after a crash" "$(head -1 $F.leased 2>/dev/null)" "$LCD"; one "after a crash"
unplug $LCD; sleep 3; echo "the cooler unplugged: helper $(kill -0 $K 2>/dev/null && echo runs || echo ended), mark $(head -1 $F.leased 2>/dev/null)"; plug $LCD; sleep 3; echo "plugged in: cooler $(now $LCD)"
kill $K 2>/dev/null; wait $K 2>/dev/null; rm -f $F.leased; lend; is "lent again after a hot-plug" "$(head -1 $F.leased 2>/dev/null)" "$LCD"; one "after a hot-plug"
face; sleep 1
echo "SHOT tv-before-sleep"; sleep 3
rtcwake -m mem -s 12 > /tmp/wake.log 2>&1; echo "slept: $? $(tail -1 /tmp/wake.log) ($(cat /sys/power/mem_sleep))"; sleep 6; echo "SHOT tv-after-sleep"; sleep 3
if ! kill -0 $K 2>/dev/null; then echo "after sleep the helper had ended"; rm -f $F.leased; lend; fi
head -c 1228800 /dev/zero > $F.tmp; mv $F.tmp $F; sleep 1; face; sleep 1; is "after sleep" "$(head -1 $F.leased 2>/dev/null) $(kill -0 $K 2>/dev/null && echo runs)" "$LCD runs"; echo "SHOT after-sleep"; sleep 3; one "after sleep"
kill $K; wait $K; sleep 3; echo "turned off: cooler $(now $LCD), mark '$(head -1 $F.leased 2>/dev/null)'"
is "turned off: not a desktop screen" "$(now $LCD)" off
python3 /repo/hosts/linux/desktop/shell/hearth-screens apply '{"outputs":{"'$LCD'":{"enabled":true}}}' | python3 -c 'import json,sys;print("asked for as a desktop screen:", json.load(sys.stdin)["problem"])'
grep -iE 'lease' /tmp/labwc.log | sort | uniq -c | head -8; kill -0 $LAB && ok "labwc is still running"
end; start; wlr-randr --output $LCD --on --pos 3688,0; sleep 1; case "$(now $LCD)" in 640x480*) ok "from the next sign-in the old way works: $(now $LCD)" ;; *) bad "the old way: $(now $LCD)" ;; esac
sed 's/^/kms: /' /tmp/kms.log | sort | uniq -c | head -20
end

[ -x /ci/hearth-cooler-screen-app ] && . /ci/app.sh

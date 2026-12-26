#!/bin/bash
# firebox.yml, inside Hearth OS's image: dwell click and a mouse's extra buttons on Firebox for real, with the settings
# files Settings writes, changed live, and a mouse of the test's own (virtual-pointer.py).
#   firebox-pointer-test.sh HOW     HOW: how Firebox came up ("drm:/dev/dri/card0", "headless:..." or "headless")
# Writes /shots/pointer.txt (one line a check: "name: what happened", in alphabetical order, as each thing that happens
# is a program of its own), and the pictures pointer-ring.png and pointer-ring-double.png.
how="$1"
here="$(dirname "$(readlink -f "$0")")"
mouse() { python3 "$here/virtual-pointer.py" "$@" 2>> /shots/pointer-errors.txt; }
unset WLR_DRM_DEVICES WLR_RENDER_DRM_DEVICE
case "$how" in
  drm:*) export WLR_BACKENDS=drm WLR_DRM_DEVICES="${how#drm:}" ;;
  headless:*) export WLR_BACKENDS=headless WLR_HEADLESS_OUTPUTS=1 WLR_RENDER_DRM_DEVICE="${how#headless:}" ;;
  *) export WLR_BACKENDS=headless WLR_HEADLESS_OUTPUTS=1 ;;
esac
said=/tmp/pointer-said
rm -f /shots/pointer.txt /shots/pointer-errors.txt "$XDG_RUNTIME_DIR"/wayland-*
mkdir -p "$HOME/.config/nimbus" "$HOME/.config/hearth" /tmp/pointer-conf
rm -f "$HOME/.config/nimbus/accessibility.json" "$HOME/.config/kcminputrc"
cp "$HOME/.config/hearth/firebox.conf" /tmp/pointer-firebox.conf 2>/dev/null
printf 'blur=0\nring=#ff8a3d\n' > "$HOME/.config/hearth/firebox.conf"
run() { printf '<action name="Execute" command="sh -c &quot;echo %s >> %s&quot;"/>' "$1" "$said"; }
on() { printf '<mousebind button="%s" action="%s">%s</mousebind>' "$1" "$2" "$(run "$3")"; }
key() { printf '<keybind key="%s">%s</keybind>' "$1" "$(run "$2")"; }
{ printf '<labwc_config><keyboard>'
  key F9 f9; key C-F9 ctrl-f9; key W-Tab super-tab; key XF86AudioRaiseVolume volume; key Escape esc
  printf '</keyboard><mouse><context name="Root">'
  on Left Press left; on Left Release left-up; on Left DoubleClick double; on Right Press right; on Middle Press middle
  on Middle Release middle-up; on Side Press side; on Extra Press extra
  printf '</context></mouse><windowRules><windowRule identifier="snap-test"><action name="MoveTo" x="100" y="100"/><action name="ResizeTo" width="600" height="300"/></windowRule></windowRules></labwc_config>'; } > /tmp/pointer-conf/rc.xml
: > /tmp/pointer-conf/autostart
# Mantel's stand-in, for the snap choices under Maximize: what Firebox tells it
mkdir -p /tmp/pointer-bin; rm -f "$XDG_RUNTIME_DIR/hearth-snap-hover"
printf '#!/bin/sh\necho "$3 $4 $5 $9" | sed "s/ *$//" >> %s\n' "$said" > /tmp/pointer-bin/hearth-mantel-ipc
chmod +x /tmp/pointer-bin/hearth-mantel-ipc
PATH="/tmp/pointer-bin:$PATH" /fb/firebox -C /tmp/pointer-conf > /shots/firebox-pointer.log 2>&1 &
for i in $(seq 1 20); do ls "$XDG_RUNTIME_DIR"/wayland-? > /dev/null 2>&1 && break; sleep 1; done
WAYLAND_DISPLAY=$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-? 2>/dev/null | head -1)"); export WAYLAND_DISPLAY
sleep 2
again() { pkill -HUP -x firebox; sleep 1; : > "$said"; }
note() { sleep 0.6; echo "$1: $(sort "$said" | tr '\n' ' ')" >> /shots/pointer.txt; : > "$said"; }
# saved the way Hearth saves settings (this branch's helper, merged into the file, atomic)
dwell() {
  python3 -B -c 'import json, os, sys
sys.path.insert(0, "/mantel/desktop/shell")
import hearth_settings_io as h
h.merge_json(os.path.expanduser("~/.config/nimbus/accessibility.json"), json.loads(sys.argv[1]))' "$1" 2>> /shots/pointer-errors.txt
  again
}
buttons() { { echo '[Mouse]'; echo 'cursorSize=24'; echo; echo '[ButtonRebinds][Mouse]'; printf '%s\n' "$@"; } > "$HOME/.config/kcminputrc"; again; }

# ---- dwell click
: > "$said"
mouse to 300 300 sleep 1500; note "dwell off"
dwell '{"dwellClick": true, "dwellDelay": 500, "filter": "none"}'
sleep 1.2; note "dwell where it was turned on"
mouse move 200 0 sleep 2500; note "dwell left, once"
mouse move 4 3 sleep 1200; note "dwell a wobble"
mouse move 200 0 sleep 350 move 100 0 sleep 350 move -100 0 sleep 60 press 272 release 272 sleep 1200; note "dwell moved away, then a real click"
dwell '{"dwellClick": true, "dwellDelay": 2000}'
mouse move 200 0 sleep 600; wtype -k Escape; sleep 2.5; note "dwell Esc stops the ring"
wtype -k Escape; note "Esc without a ring"
dwell '{"dwellClick": true, "dwellDelay": 500}'
mouse press 272 move 150 0 sleep 1200 release 272 sleep 1000; note "dwell while a button is held"
dwell '{"dwellClick": true, "dwellDelay": 500, "dwellClickType": "right"}'
mouse move -300 0 sleep 1500; note "dwell right"
dwell '{"dwellClick": true, "dwellDelay": 500, "dwellClickType": "middle"}'
mouse move 200 0 sleep 1500; note "dwell middle"
dwell '{"dwellClick": true, "dwellDelay": 500, "dwellClickType": "double"}'
mouse move -200 0 sleep 1500; note "dwell double"
dwell '{"dwellClick": true, "dwellDelay": 1500, "dwellClickType": "left"}'
mouse move 200 0 sleep 600; dwell '{"dwellClick": false, "dwellDelay": 1500}'; sleep 1.5; note "dwell turned off while the ring fills"
mouse move 200 0 sleep 2000; note "dwell off again"

# ---- a mouse's extra buttons
mouse click 275 click 276 click 274; note "buttons as they are"
buttons 'ExtraButton1=Key,Ctrl+F9' 'ExtraButton2=MouseButton,274' 'MiddleButton=Disabled' 'ExtraButton3=Key,Meta+Tab' \
  'ExtraButton4=Key,Volume Up' 'ExtraButton5=Nonsense' 'LeftButton=Disabled' 'RightButton=Key,F9'
mouse click 275; note "back is Ctrl+F9"
wtype -k F9; note "Ctrl is let go after it"
mouse click 276; note "forward is a middle click"
mouse click 274; note "the middle button does nothing"
mouse click 279; note "extra 3 is Super+Tab"
mouse click 280; note "extra 4 is a volume key"
mouse click 272; note "left is always left"
mouse click 273; note "right is always right"
buttons 'BackButton=Key,F9'
mouse click 275 click 276 click 274; note "only the back button (its other name)"

# ---- resting on a window's Maximize button (the Windows 11 style's snap choices)
rm -f "$HOME/.config/kcminputrc"; again
foot -a snap-test -T "--A 'title'" sh -c 'sleep 60' > /dev/null 2>&1 &
sleep 3; grim /shots/pointer-snap.png
mouse to 663 114 sleep 1200 move 0 150 sleep 300; note "Maximize, when Mantel didn't ask"
: > "$XDG_RUNTIME_DIR/hearth-snap-hover"
mouse to 663 114 sleep 200 move 0 150 sleep 700; note "Maximize, only passing by"
mouse to 663 114 sleep 1200; note "Maximize, resting"
mouse move 0 150 sleep 300; note "Maximize, left"
mouse to 637 114 sleep 1200 move 0 150 sleep 300; note "Minimize, resting"
rm -f "$XDG_RUNTIME_DIR/hearth-snap-hover"; pkill -x foot; sleep 1

# ---- Tile windows (GNOME style): one window fills the screen, two share it, and nothing moves without the file
wide() { foot -a "tile-$1" sh -c "sleep $2; stty size | cut -d' ' -f2 > /tmp/tile-$1; sleep 60" > /dev/null 2>&1 & }
rm -f /tmp/tile-*; wide z 2; sleep 3; pkill -x foot; sleep 1
: > "$XDG_RUNTIME_DIR/hearth-tile"
wide a 2; sleep 3; one=$(cat /tmp/tile-a 2>/dev/null); wide b 2; sleep 3; grim /shots/pointer-tile.png
two=$(cat /tmp/tile-b 2>/dev/null); free=$(cat /tmp/tile-z 2>/dev/null)
echo "tile: $(awk -v f="${free:-0}" -v o="${one:-0}" -v t="${two:-0}" 'BEGIN { print (o > f * 1.2 ? "one fills" : "one " o " free " f), (t > o * 0.4 && t < o * 0.55 ? "two halves" : "two " t " one " o) }')" >> /shots/pointer.txt
rm -f "$XDG_RUNTIME_DIR/hearth-tile"; pkill -x foot; sleep 1

# ---- what an app gets, and pictures of the ring over it
rm -f "$HOME/.config/kcminputrc"; again
foot --fullscreen -o colors.background=f5f1e8 -o colors.foreground=111111 \
  sh -c 'stty raw -echo; printf "\033[?1000h  An app under the pointer"; head -c 12 | od -An -v -tu1 -w12 > /tmp/pointer-app' > /dev/null 2>&1 &
sleep 3
dwell '{"dwellClick": true, "dwellDelay": 500}'
mouse to 500 300 move 100 40 sleep 1800
echo "app gets a press and a release: $(awk '{print $1, $2, $3, $4 - 32, "/", $7, $8, $9, $10 - 32}' /tmp/pointer-app 2>/dev/null)" >> /shots/pointer.txt
pkill -x foot; sleep 1
buttons 'ExtraButton1=Key,Ctrl+C'
foot --fullscreen -o colors.background=f5f1e8 -o colors.foreground=111111 \
  sh -c 'stty raw -echo; printf "  An app under the pointer"; head -c 2 | od -An -tx1 > /tmp/pointer-app; sleep 60' > /dev/null 2>&1 &
sleep 3
mouse click 275; sleep 0.3; wtype c; sleep 1
echo "app gets Ctrl+C, then a plain c:$(cat /tmp/pointer-app 2>/dev/null)" >> /shots/pointer.txt
dwell '{"dwellClick": true, "dwellDelay": 3000}'
mouse to 500 300 move 100 40 sleep 2000; grim -g "400,190 400x300" /shots/pointer-ring.png
mouse move 200 0 sleep 100
dwell '{"dwellClick": true, "dwellDelay": 3000, "dwellClickType": "double"}'
mouse to 500 300 move 100 40 sleep 2000; grim -g "400,190 400x300" /shots/pointer-ring-double.png
pkill -x foot; pkill -x firebox
rm -f "$HOME/.config/nimbus/accessibility.json" "$HOME/.config/kcminputrc" "$HOME/.config/hearth/firebox.conf"
mv /tmp/pointer-firebox.conf "$HOME/.config/hearth/firebox.conf" 2>/dev/null
sleep 1; rm -f "$XDG_RUNTIME_DIR"/wayland-*

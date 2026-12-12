# Every Hearth app's window moves when its header is dragged (the owner, Dec 12, 2026, of the Store: "users can't move
# it around"; red flag 23). The Store's top bar is the switcher, the search, Library, the gear and the window buttons:
# only its 44 px mark used to move it. Now the whole bar does (hearth_ui::ui::header), so a press on the bar's own
# padding, between the controls, starts the desktop's move (xdg_toplevel.move; sway here, labwc and Firebox on the PC).
# Each window opens floating at 100,80, a real drag (wl-drag.py, wlroots' virtual pointer) presses on a spot that
# isn't a control and goes 200 right and 140 down; the window must have followed (else ::error). A drag on the search
# button (Minimize: sway leaves it as it is) must NOT move it. At 100 % and at 150 % (1920 x 1080), as red flag 16 asks. Pictures: window-move-*.
wm_rect() { # appid -> "x y w h" (the window's place in points)
  swaymsg -t get_tree | python3 -c '
import json, sys
t = json.load(sys.stdin); want = sys.argv[1]
def walk(n):
    if n.get("app_id") == want: return n["rect"]
    for k in n.get("nodes", []) + n.get("floating_nodes", []):
        r = walk(k)
        if r: return r
r = walk(t); print("%d %d %d %d" % (r["x"], r["y"], r["width"], r["height"]) if r else "0 0 0 0")' "$1"
}
wm_one() { # tag appid FROM_X FROM_Y MUST_MOVE(1/0) binary args...  (FROM: points from the window's top left)
  tag=$1; id=$2; fx=$3; fy=$4; must=$5; shift 5
  "$@" >"/tmp/wm-$tag.log" 2>&1 &
  pid=$!
  for i in $(seq 1 600); do mapped "$id" && break; kill -0 $pid 2>/dev/null || break; sleep 0.01; done
  swaymsg "[app_id=\"^$id\$\"] floating enable, resize set 1240 700, move position 100 80" >/dev/null 2>&1
  sleep 2.5
  set -- $(swaymsg -t get_outputs | python3 -c 'import json,sys; o=json.load(sys.stdin)[0]["rect"]; print(o["width"], o["height"])')
  sw=$1; sh=$2
  set -- $(wm_rect "$id"); x0=$1; y0=$2
  if [ "$x0" = 0 ] && [ "$y0" = 0 ]; then
    echo "::error title=window move $tag::the window didn't open: $(tail -c 400 /tmp/wm-$tag.log | tr '\n' '|')"
  else
    grim "$ROOT/shots/window-move-$tag-before.png" 2>/dev/null
    python3 "$ROOT/.github/scripts/wl-drag.py" "$sw" "$sh" "$((x0 + fx)),$((y0 + fy))" "$((x0 + fx + 200)),$((y0 + fy + 140))" --steps 24 --hold-ms 120 >/tmp/wm-drag.log 2>&1 \
      || echo "::warning title=window move $tag::the drag couldn't be made: $(tr '\n' '|' < /tmp/wm-drag.log)"
    sleep 0.8
    set -- $(wm_rect "$id"); x1=$1; y1=$2
    grim "$ROOT/shots/window-move-$tag-after.png" 2>/dev/null
    dx=$((x1 - x0)); dy=$((y1 - y0))
    if [ "$must" = 1 ]; then
      if [ $dx -ge 150 ] && [ $dx -le 250 ] && [ $dy -ge 100 ] && [ $dy -le 180 ]; then
        echo "::notice title=window move $tag::dragged by its header from $x0,$y0 to $x1,$y1: it moved"
      else
        echo "::error title=window move $tag::dragged by its header (at $fx,$fy in the window) 200 right and 140 down, it went $dx,$dy (from $x0,$y0 to $x1,$y1): it can't be moved"
      fi
    else
      if [ $dx -eq 0 ] && [ $dy -eq 0 ]; then
        echo "::notice title=window move $tag::a drag on a control in the header left the window where it was"
      else
        echo "::error title=window move $tag::a drag on a control (at $fx,$fy) moved the window by $dx,$dy"
      fi
    fi
  fi
  kill $pid 2>/dev/null; wait $pid 2>/dev/null; sleep 0.3
}
for scr in "1280x800 1 100" "1920x1080 1.5 150"; do
  set -- $scr; swaymsg output HEADLESS-1 resolution "$1" scale "$2" >/dev/null 2>&1; sleep 0.6; s=$3
  # The Store: its top bar's top padding (16 points, under the 5-point resize edge) in the middle, over the search:
  # the bar's own room, not a control. It moved nothing before the fix (only the mark did).
  wm_one "$s-store-bar-padding" hearth-store 620 10 1 "$BIN/hearth-store-app"
  # its name, as before
  wm_one "$s-store-name" hearth-store 120 38 1 "$BIN/hearth-store-app"
  # its Minimize button (a control in the bar): pressing it never starts a move
  wm_one "$s-store-minimize" hearth-store 1090 40 0 "$BIN/hearth-store-app"
  # Settings (describe::title_bar) and Resource monitor (its own bar): the empty bar
  wm_one "$s-settings" hearth-settings 600 20 1 "$BIN/hearth-settings-app"
  wm_one "$s-resmon" hearth-resmon 600 20 1 "$BIN/hearth-resmon-app"
done
swaymsg output HEADLESS-1 resolution 1280x800 scale 1 >/dev/null 2>&1; sleep 0.5

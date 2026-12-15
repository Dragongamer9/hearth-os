# Every app fits its screen at any scale (the owner, Dec 3, 2026: "Scaling for our Apps That neeeeds to be fixed"):
# Hearth apps opened floating, as labwc opens them, on a 1080p screen at 150 % (1280 x 720 points) and a handheld's
# 1280 x 800 at 200 % (640 x 400 points). Each window must lie inside the screen (else ::error) and is pictured as
# scale-<screen>-<app>; Text size Largest (1.5) once. Runs last (zz-): it puts the screen back as it was.
scale_one() { # tag appid binary args...
  tag=$1; id=$2; shift 2
  "$@" >"/tmp/scale-$tag.log" 2>&1 &
  pid=$!
  for i in $(seq 1 600); do mapped "$id" && break; kill -0 $pid 2>/dev/null || break; sleep 0.01; done
  swaymsg "[app_id=\"^$id\$\"] floating enable, move position 0 0" >/dev/null 2>&1
  sleep 2.5
  r=$(swaymsg -t get_tree | python3 -c '
import json, sys
t = json.load(sys.stdin); want = sys.argv[1]
def walk(n):
    if n.get("app_id") == want: return n["rect"]
    for k in n.get("nodes", []) + n.get("floating_nodes", []):
        r = walk(k)
        if r: return r
r = walk(t); print("%d %d" % (r["width"], r["height"]) if r else "0 0")' "$id")
  said=$(grep -m1 "hearth-ui: window" "/tmp/scale-$tag.log" | sed 's/.*hearth-ui: //')
  echo "::notice title=scale $tag (the app)::$said"
  python3 - "$said" "$tag" <<'PY'
import re, sys
m = re.search(r"window ([\d.]+) x ([\d.]+), smallest ([\d.]+) x ([\d.]+), maximized (\w+), screen ([\d.]+) x ([\d.]+)", sys.argv[1])
if not m: print("::error title=scale %s::the app didn't say its size or didn't see the screen: %s" % (sys.argv[2], sys.argv[1])); sys.exit()
w, h, mw, mh, _, sw, sh = m.groups(); w, h, mw, mh, sw, sh = map(float, (w, h, mw, mh, sw, sh))
if w > sw or h > sh or mw > sw or mh > sh: print("::error title=scale %s::window %g x %g (smallest %g x %g) is bigger than the screen (%g x %g points)" % (sys.argv[2], w, h, mw, mh, sw, sh))
PY
  sw=$(swaymsg -t get_outputs | python3 -c 'import json,sys; o=json.load(sys.stdin)[0]["rect"]; print(o["width"], o["height"])')
  set -- $r $sw
  if [ "$1" -eq 0 ]; then echo "::warning title=scale $tag::it didn't open: $(tail -c 400 /tmp/scale-$tag.log | tr '\n' '|')"
  elif [ "$1" -gt "$3" ] || [ "$2" -gt "$4" ]; then echo "::error title=scale $tag::window $1 x $2 is bigger than the screen ($3 x $4 points)"
  else echo "::notice title=scale $tag::window $1 x $2 fits the screen ($3 x $4 points)"; fi
  grim "$ROOT/shots/zz-scale-$tag.png" 2>/dev/null
  kill $pid 2>/dev/null; wait $pid 2>/dev/null; sleep 0.3
}
command -v wlr-randr >/dev/null || echo "::warning title=scale::wlr-randr isn't installed: the apps can't see the screen's size"
swaymsg floating_maximum_size -1 x -1 >/dev/null 2>&1
for scr in "1920x1080 1.5 150" "1280x800 2 200"; do
  set -- $scr; swaymsg output HEADLESS-1 resolution "$1" scale "$2" >/dev/null 2>&1; sleep 0.6; s=$3
  scale_one "$s-store" hearth-store "$BIN/hearth-store-app"
  scale_one "$s-settings" hearth-settings "$BIN/hearth-settings-app"
  scale_one "$s-passwords" hearth-passwords "$BIN/hearth-passwords-app"
  scale_one "$s-lights" hearth-lights "$BIN/hearth-lights-app"
  scale_one "$s-home" hearth-home "$BIN/hearth-home-app"
  scale_one "$s-notes" hearth-notes "$BIN/hearth-notes-app"
  [ -d /tmp/pilot-home ] && scale_one "$s-pilot" hearth-pilot env HOME=/tmp/pilot-home XDG_CONFIG_HOME=/tmp/pilot-home/.config XDG_DATA_HOME=/tmp/pilot-home/.local/share "$BIN/hearth-pilot"
  [ -d /tmp/helper-home ] && scale_one "$s-helper" hearth-helper env HOME=/tmp/helper-home XDG_CONFIG_HOME=/tmp/helper-home/.config XDG_DATA_HOME=/tmp/helper-home/.local/share "$BIN/hearth-helper"
done
swaymsg output HEADLESS-1 resolution 1920x1080 scale 1.5 >/dev/null 2>&1; sleep 0.6
HEARTH_TEXT_SCALE=1.5 scale_one "150-settings-largest-text" hearth-settings env HEARTH_TEXT_SCALE=1.5 "$BIN/hearth-settings-app"
swaymsg output HEADLESS-1 resolution 1280x800 scale 1 >/dev/null 2>&1; sleep 0.5

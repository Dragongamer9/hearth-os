# Hearth Settings › Personalization › Themes (cats/pers/themes.rs; mockup docs/mockups/whole-themes/themes-1-pick.webp): the
# page as it opens, and with a theme being tried (its question, while it counts down). Sourced by hearth-apps-rust-test.sh.
S="$BIN/hearth-settings-app"
export NIMBUS_SHARE="$ROOT/hosts/linux"
mkdir -p "$HOME/.local/share/nimbus" "$HOME/.config/nimbus/themes"
rm -f "$HOME/.config/nimbus/themes/state.json"*
python3 - "$HOME" <<'PY'
import json, os, sys
d = os.path.join(sys.argv[1], ".local/share/nimbus/desktop.json")
if not os.path.exists(d):
    json.dump({"look": "hearth", "mode": "dark"}, open(d, "w"))
PY
run themes-01-pick hearth-settings 0 "$S" --page themes
printf '{"trying":{"to":"windows11","from":"hearth","until":%s,"before":{"desktop":{},"bar":{},"look":{"look":"hearth","mode":"dark"}}}}\n' "$(( $(date +%s) + 9000 ))" >"$HOME/.config/nimbus/themes/state.json"
run themes-02-keep hearth-settings 0 "$S" --page themes
rm -f "$HOME/.config/nimbus/themes/state.json"*
# Personalization's front page in the taskbar theme (cats/pers/win.rs; mockup windows11-3-yours.webp)
cp "$HOME/.local/share/nimbus/desktop.json" /tmp/themes-desktop-before.json
python3 - "$HOME" <<'PY'
import json, os, sys
p = os.path.join(sys.argv[1], ".local/share/nimbus/desktop.json"); d = json.load(open(p))
d.update({"theme": "windows11", "look": "_windows11", "mode": "dark", "accent": "", "wallpaper": ""})
t = p + ".new"; json.dump(d, open(t, "w")); os.replace(t, p)
PY
run themes-03-personalization hearth-settings 0 "$S" --page sec-pers
# the same windows as each desktop draws them (docs/mockups/whole-themes, mantel-rise, android-style): Files as its board has
# it, the theme's own Settings page, Routines; then all of it on a screen at 150 %
FI="$BIN/hearth-files-app"
python3 - "$HOME" "$ROOT" <<'PY'
import json, os, struct, sys, time
from PIL import Image, ImageDraw, ImageFilter
home, root = sys.argv[1:]
D = os.path.join(home, "Documents")
for d in ("Games", "Iron Horizon/Models", "Iron Horizon/Builds", "Iron Horizon/Cab textures", "Notes", "Truck"):
    os.makedirs(os.path.join(D, d), exist_ok=True)
def glb(path, x, y, z, n):   # a model with nothing in it but its size and how many points it has
    j = json.dumps({"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0}],
                    "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
                    "accessors": [{"componentType": 5126, "type": "VEC3", "count": n, "min": [0, 0, 0], "max": [x, y, z]}]}).encode()
    j += b" " * (-len(j) % 4)
    open(path, "wb").write(struct.pack("<III", 0x46546C67, 2, 20 + len(j)) + struct.pack("<II", len(j), 0x4E4F534A) + j)
M = os.path.join(D, "Iron Horizon/Models")
for n, s in (("lantern", (.3, .175, .18)), ("signal", (.4, 1.2, .4)), ("engine", (2, 1.4, 6)), ("boxcar", (2, 1.6, 7))):
    glb(os.path.join(M, n + ".glb"), *s, 24120)
glb(os.path.join(D, "lantern.glb"), .3, .175, .18, 24120)
im = Image.new("RGB", (640, 480), (70, 34, 14)); g = ImageDraw.Draw(im); g.ellipse((180, 90, 460, 370), fill=(230, 160, 70)); im = im.filter(ImageFilter.GaussianBlur(50))
for f in ("labyrinth-07.png", "Iron Horizon/depot.png", "Iron Horizon/yard.png"):
    im.save(os.path.join(D, f))
for f, t in (("Fix list.md", "# Fix list\n- [ ] Truck bars\n"), ("Resume.docx", "x"), ("Iron Horizon/To do.md", "# To do\n")):
    open(os.path.join(D, f), "w").write(t)
now = time.time()
for i, f in enumerate(("lantern.glb", "Fix list.md", "labyrinth-07.png")):
    os.utime(os.path.join(D, f), (now - 720 * (6 ** i),) * 2)
r = os.path.join(home, ".local/share/nimbus/routines.json")
json.dump({"list": [{"id": "r1", "name": "", "on": True, "when": {"k": "unplugged"}, "then": [{"k": "bright", "v": 40}], "back": True},
                    {"id": "r2", "name": "Bedtime", "on": True, "when": {"k": "time", "v": "22:30"}, "then": [{"k": "night", "v": True}]},
                    {"id": "r3", "name": "", "on": False, "when": {"k": "app", "v": "hearth-files"}, "then": [{"k": "quiet", "v": True}]}]}, open(r, "w"))
b = os.path.join(home, ".config/nimbus/bar.json")
json.dump({"items": json.load(open(os.path.join(root, "hosts/hearth-layout/themes/windows11.json")))["layout"]["bar"]}, open(b, "w"))
PY
theme_on() { python3 - "$HOME" "$1" "$2" "$ROOT" <<'PY'
import json, os, sys
home, t, mode, root = sys.argv[1:]
p = os.path.join(home, ".local/share/nimbus/desktop.json"); d = json.load(open(p))
th = json.load(open(os.path.join(root, "hosts/hearth-layout/themes", t + ".json")))
d.pop("glassMaterial", None); d.update(th["look"]); d["theme"] = t; d["mode"] = mode
b = th["layout"].get("windowButtons") or {}
side, l = b.get("side", "right"), ",".join(b.get("buttons", ["iconify", "max", "close"]))
d["windowButtons"] = l + ":" if side == "left" else ":" + l
n = p + ".new"; json.dump(d, open(n, "w")); os.replace(n, p)
PY
}
theme_shots() { # tag theme
  case "$2" in
    windows11) own=bar-dock; set -- "$1" "$2" "$HOME/Documents" --view details --show select ;;
    macos) own=bar-dock; set -- "$1" "$2" "$HOME/Documents/Iron Horizon/Models" --view columns --show select ;;
    gnome) own=appearance; set -- "$1" "$2" "$HOME" ;;
    plasma) own=appearance; set -- "$1" "$2" "$HOME/Documents" --show split,select ;;
    *) own=sec-pers; set -- "$1" "$2" --page home ;;
  esac
  tag=$1; t=$2; shift 2
  [ -x "$FI" ] && run "themes-04-$t-files$tag" hearth-files 0 "$FI" "$@"
  run "themes-05-$t-settings$tag" hearth-settings 0 "$S" --page "$own"
}
for t in windows11:dark macos:light gnome:dark plasma:light rise:dark android:dark; do
  theme_on "${t%%:*}" "${t#*:}"; theme_shots "" "${t%%:*}"
  run "themes-06-${t%%:*}-store" hearth-store 0 "$BIN/hearth-store-app"
  run "themes-07-${t%%:*}-notes" hearth-notes 0 "$BIN/hearth-notes-app"
done
run themes-08-routines hearth-settings 0 "$S" --page routines
theme_on rise light; theme_shots -light rise; theme_on macos dark; theme_shots -dark macos
swaymsg output HEADLESS-1 resolution 1920x1080 scale 1.5 >/dev/null 2>&1; sleep 0.6
for t in windows11:dark macos:light gnome:dark plasma:light rise:dark android:dark; do theme_on "${t%%:*}" "${t#*:}"; theme_shots "-150" "${t%%:*}"; done
swaymsg output HEADLESS-1 resolution 1280x800 scale 1 >/dev/null 2>&1; sleep 0.5
rm -f "$HOME/.config/nimbus/bar.json" "$HOME/.local/share/nimbus/routines.json"
cp /tmp/themes-desktop-before.json "$HOME/.local/share/nimbus/desktop.json"

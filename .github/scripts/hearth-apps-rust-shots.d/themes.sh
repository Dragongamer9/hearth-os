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
# the same window as each desktop draws it: Files and Settings (hearth_ui theme::os, frame_buttons)
FI="$BIN/hearth-files-app"
mkdir -p "$HOME/Documents/Games" "$HOME/Documents/Iron Horizon/Models" "$HOME/Documents/Notes"; : >"$HOME/Documents/Fix list.md"; : >"$HOME/Documents/lantern.glb"
for t in windows11:dark macos:light gnome:dark plasma:light; do
  python3 - "$HOME" "${t%%:*}" "${t#*:}" "$ROOT" <<'PY'
import json, os, sys
home, t, mode, root = sys.argv[1:]
p = os.path.join(home, ".local/share/nimbus/desktop.json"); d = json.load(open(p))
th = json.load(open(os.path.join(root, "hosts/hearth-layout/themes", t + ".json")))
d.update(th["look"]); d["theme"] = t
b = th["layout"].get("windowButtons") or {}
side, l = b.get("side", "right"), ",".join(b.get("buttons", ["iconify", "max", "close"]))
d["windowButtons"] = l + ":" if side == "left" else ":" + l
n = p + ".new"; json.dump(d, open(n, "w")); os.replace(n, p)
PY
  [ -x "$FI" ] && run "themes-04-${t%%:*}-files" hearth-files 0 "$FI" "$HOME/Documents"
  run "themes-05-${t%%:*}-settings" hearth-settings 0 "$S" --page appearance
done
cp /tmp/themes-desktop-before.json "$HOME/.local/share/nimbus/desktop.json"

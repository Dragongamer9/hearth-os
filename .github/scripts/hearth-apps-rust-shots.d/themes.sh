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
cp /tmp/themes-desktop-before.json "$HOME/.local/share/nimbus/desktop.json"

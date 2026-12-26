# Hearth Settings › Personalization › Themes (cats/pers/themes.rs; mockup docs/mockups/whole-themes/themes-1-pick.webp): the
# page as it opens, and with a theme being tried (its question, while it counts down). Sourced by hearth-apps-rust-test.sh.
S="$BIN/hearth-settings-app"
export NIMBUS_SHARE="$ROOT/hosts/linux"
mkdir -p "$HOME/.local/share/nimbus" "$HOME/.config/nimbus/themes"
rm -f "$HOME/.config/nimbus/themes/state.json"*
[ -f "$HOME/.local/share/nimbus/desktop.json" ] || printf '{"look":"hearth","mode":"dark"}\n' >"$HOME/.local/share/nimbus/desktop.json"
run themes-01-pick hearth-settings 0 "$S" --page themes
printf '{"trying":{"to":"windows11","from":"hearth","until":%s,"before":{"desktop":{},"bar":{},"look":{"look":"hearth","mode":"dark"}}}}\n' "$(( $(date +%s) + 9000 ))" >"$HOME/.config/nimbus/themes/state.json"
run themes-02-keep hearth-settings 0 "$S" --page themes
rm -f "$HOME/.config/nimbus/themes/state.json"*

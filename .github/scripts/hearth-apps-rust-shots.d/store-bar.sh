# The Store's top bar at every scale (bar.rs; red flag 16): at 150 % on 1280 x 800 its tabs were piled on each other. A
# 1280 x 800 and a 1280 x 720 screen at 100, 125, 150 and 200 %, the search box opened from its icon, and Text size Largest.
SF=/tmp/store-fixture
[ -f "$SF/catalog.json" ] || python3 "$ROOT/.github/scripts/hearth-store-fixture.py" "$SF" "$ROOT/os/system_files/usr/share/hearth/store/catalog.json" || echo "::error title=store fixture::it couldn't be made"
BE="HOME=$SF/home-a XDG_DATA_HOME=$SF/home-a/data XDG_CONFIG_HOME=$SF/home-a/config XDG_CACHE_HOME=$SF/home-a/cache HEARTH_DESKTOP_JSON=$HOME/.local/share/nimbus/desktop.json HEARTH_STORE_FIXTURE=$SF HEARTH_STORE_CATALOG=$SF/catalog.json"
bar_at() { swaymsg output HEADLESS-1 resolution "1280x$1" scale "$2" >/dev/null 2>&1; sleep 0.6; }
for h in 800 720; do
  for s in "1 100" "1.25 125" "1.5 150" "2 200"; do
    set -- $s; bar_at $h "$1"
    run "store-bar-$h-$2" hearth-store 0 env $BE "$BIN/hearth-store-app" --page updates
  done
done
bar_at 800 1.5
run store-bar-800-150-home hearth-store 0 env $BE "$BIN/hearth-store-app"
bar_at 800 2
run store-bar-800-200-home hearth-store 0 env $BE "$BIN/hearth-store-app"
run store-bar-800-200-search hearth-store 0 env $BE "$BIN/hearth-store-app" --page updates --show find
run store-bar-800-200-largest-text hearth-store 0 env $BE HEARTH_TEXT_SCALE=1.5 "$BIN/hearth-store-app" --page updates
bar_at 800 1

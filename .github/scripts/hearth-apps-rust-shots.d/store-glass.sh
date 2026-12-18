# The Hearth Store with Glass on and off (desktop.json glassMaterial), Home, an app's page and Updates, at 100 % and
# 150 %. A throwaway home: opening the Store must write nothing there. Sourced by hearth-apps-rust-test.sh inside its
# headless screen; run() pictures each one. Reuses store.sh's pretend world when that file has already made it.
SF=/tmp/store-fixture
[ -f "$SF/catalog.json" ] || python3 "$ROOT/.github/scripts/hearth-store-fixture.py" "$SF" "$ROOT/os/system_files/usr/share/hearth/store/catalog.json" || echo "::error title=store glass fixture::it couldn't be made"
[ -d "$SF/home-a" ] || python3 "$ROOT/.github/scripts/hearth-store-fixture.py" "$SF" "$ROOT/os/system_files/usr/share/hearth/store/catalog.json" || echo "::error title=store glass fixture::home-a missing"
SG=/tmp/store-glass-home
rm -rf "$SG"
cp -a "$SF/home-a" "$SG"
LOOK=/tmp/store-glass-desktop.json
STORE_GLASS_OLD_HOME=$HOME
STORE_GLASS_OLD_DATA=${XDG_DATA_HOME-}
STORE_GLASS_OLD_CONFIG=${XDG_CONFIG_HOME-}
STORE_GLASS_OLD_CACHE=${XDG_CACHE_HOME-}
STORE_GLASS_OLD_DESK=${HEARTH_DESKTOP_JSON-}
STORE_GLASS_OLD_FIX=${HEARTH_STORE_FIXTURE-}
STORE_GLASS_OLD_CAT=${HEARTH_STORE_CATALOG-}
STORE_GLASS_OLD_FB=${HEARTH_FIREBOX_RUNNING-}
export HOME="$SG" XDG_DATA_HOME="$SG/data" XDG_CONFIG_HOME="$SG/config" XDG_CACHE_HOME="$SG/cache"
export HEARTH_DESKTOP_JSON="$LOOK" HEARTH_STORE_FIXTURE="$SF" HEARTH_STORE_CATALOG="$SF/catalog.json"
# CI's screen is sway: theme.rs only see-throughs when Firebox is running (HEARTH_FIREBOX_RUNNING=1).
export HEARTH_FIREBOX_RUNNING=1
store_glass_pages() { # tag
  run "store-glass-$1-home" hearth-store 0 "$BIN/hearth-store-app"
  run "store-glass-$1-app" hearth-store 0 "$BIN/hearth-store-app" --page app:hearth-ai
  run "store-glass-$1-updates" hearth-store 0 "$BIN/hearth-store-app" --page updates
}
printf '{"look": "hearth", "mode": "dark", "glassMaterial": "on"}\n' > "$LOOK"
# Everything but XDG_CACHE_HOME (cache/: icons and lists the Store may keep for next time; not settings, not files),
# listed per file so a change names the file.
sg_sums() { (cd "$SG" && find . -path ./cache -prune -o -type f ! -name '*.lock' -exec md5sum {} + | sort -k2); }
sg_sums > /tmp/store-glass-before.txt
store_glass_pages on
swaymsg output HEADLESS-1 scale 1.5 >/dev/null 2>&1; sleep 0.5
store_glass_pages on-150
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; sleep 0.3
printf '{"look": "hearth", "mode": "dark", "glassMaterial": "off"}\n' > "$LOOK"
store_glass_pages off
swaymsg output HEADLESS-1 scale 1.5 >/dev/null 2>&1; sleep 0.5
store_glass_pages off-150
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; sleep 0.3
sg_sums > /tmp/store-glass-after.txt
sg_changed=$(diff /tmp/store-glass-before.txt /tmp/store-glass-after.txt | grep '^[<>]' | awk '{print $1 " " $3}' | sort -u -k2 | head -8 | tr '\n' ' ')
[ -z "$sg_changed" ] && echo "::notice title=store glass::opening it wrote nothing (cache/ aside: $(find "$SG/cache" -type f 2>/dev/null | wc -l) file(s))" || echo "::error title=store glass::opening it changed files in the home folder (< before, > after): $sg_changed"
export HOME="$STORE_GLASS_OLD_HOME"
if [ -n "$STORE_GLASS_OLD_DATA" ]; then export XDG_DATA_HOME="$STORE_GLASS_OLD_DATA"; else unset XDG_DATA_HOME; fi
if [ -n "$STORE_GLASS_OLD_CONFIG" ]; then export XDG_CONFIG_HOME="$STORE_GLASS_OLD_CONFIG"; else unset XDG_CONFIG_HOME; fi
if [ -n "$STORE_GLASS_OLD_CACHE" ]; then export XDG_CACHE_HOME="$STORE_GLASS_OLD_CACHE"; else unset XDG_CACHE_HOME; fi
if [ -n "$STORE_GLASS_OLD_DESK" ]; then export HEARTH_DESKTOP_JSON="$STORE_GLASS_OLD_DESK"; else unset HEARTH_DESKTOP_JSON; fi
if [ -n "$STORE_GLASS_OLD_FIX" ]; then export HEARTH_STORE_FIXTURE="$STORE_GLASS_OLD_FIX"; else unset HEARTH_STORE_FIXTURE; fi
if [ -n "$STORE_GLASS_OLD_CAT" ]; then export HEARTH_STORE_CATALOG="$STORE_GLASS_OLD_CAT"; else unset HEARTH_STORE_CATALOG; fi
if [ -n "$STORE_GLASS_OLD_FB" ]; then export HEARTH_FIREBOX_RUNNING="$STORE_GLASS_OLD_FB"; else unset HEARTH_FIREBOX_RUNNING; fi
unset STORE_GLASS_OLD_HOME STORE_GLASS_OLD_DATA STORE_GLASS_OLD_CONFIG STORE_GLASS_OLD_CACHE STORE_GLASS_OLD_DESK STORE_GLASS_OLD_FIX STORE_GLASS_OLD_CAT STORE_GLASS_OLD_FB

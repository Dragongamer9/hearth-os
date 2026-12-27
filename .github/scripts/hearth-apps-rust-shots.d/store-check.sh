# The Store while it's looking for an app's newest release, and when nobody answered (Dec 26, 2026): it said "Coming · Not out yet" about
# apps that are out. "Checking…", then "Couldn't check" with "Try again" on the app's page. At 100 and 150 %.
# Sourced by hearth-apps-rust-test.sh inside its headless screen.
SF=/tmp/store-fixture
[ -f "$SF/catalog.json" ] || python3 "$ROOT/.github/scripts/hearth-store-fixture.py" "$SF" "$ROOT/os/system_files/usr/share/hearth/store/catalog.json" || echo "::error title=store fixture::it couldn't be made"
for w in slow quiet; do
  rm -rf "$SF/$w-world"; mkdir -p "$SF/$w-world"
  for f in catalog.json this-pc.json releases.json fuse; do [ -e "$SF/$f" ] && cp -a "$SF/$f" "$SF/$w-world/"; done
done
: > "$SF/slow-world/slow"
python3 -c 'import json, sys; p = sys.argv[1]; d = json.load(open(p)); json.dump({k: "GitHub did not answer" for k in d}, open(p, "w"))' "$SF/quiet-world/releases.json"
ck() { # NAME WORLD ARGS...: a home of its own where nothing is got and nothing was seen
  local n=$1 w=$2; shift 2; rm -rf "$SF/home-d"; mkdir -p "$SF/home-d"/{data,config,cache}
  run "$n" hearth-store 0 env HOME="$SF/home-d" XDG_DATA_HOME="$SF/home-d/data" XDG_CONFIG_HOME="$SF/home-d/config" XDG_CACHE_HOME="$SF/home-d/cache" \
    HEARTH_DESKTOP_JSON="$HOME/.local/share/nimbus/desktop.json" HEARTH_STORE_FIXTURE="$SF/$w-world" HEARTH_STORE_CATALOG="$SF/catalog.json" "$BIN/hearth-store-app" "$@"
}
for s in "1 100" "1.5 150"; do
  set -- $s; swaymsg output HEADLESS-1 resolution 1280x800 scale "$1" >/dev/null 2>&1; sleep 0.6; z=$2
  ck "store-check-$z-1-checking" slow --page apps --app command-center
  ck "store-check-$z-2-couldnt" quiet --page apps --app command-center
  ck "store-check-$z-3-list" quiet --page apps
done
swaymsg output HEADLESS-1 resolution 1280x800 scale 1 >/dev/null 2>&1; sleep 0.6

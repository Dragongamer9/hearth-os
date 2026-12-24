# "Session isn't used yet" (Dec 24, 2026: an HP Chromebook had the Store's Session for a night, never used it, and nothing
# said why): the Store's home, updates and Hearth parts with Session on this PC and sign-in not set up, with the mouse and
# the controller, at 100 % and 150 %; its page with the question open; the same PC without Session (no card). The
# pretend Session says this Chromebook's speakers and touchscreen need setting up. Nothing here is released.
SF=/tmp/store-fixture
[ -f "$SF/catalog.json" ] || python3 "$ROOT/.github/scripts/hearth-store-fixture.py" "$SF" "$ROOT/os/system_files/usr/share/hearth/store/catalog.json" || echo "::error title=store fixture::it couldn't be made"
if ! type store_home >/dev/null 2>&1; then
  STORE_LOOK="$HOME/.local/share/nimbus/desktop.json"
  store_home() { # NAME [WORLD]
    export HOME_BEFORE_STORE="${HOME_BEFORE_STORE:-$HOME}"
    export HOME="$SF/$1" XDG_DATA_HOME="$SF/$1/data" XDG_CONFIG_HOME="$SF/$1/config" XDG_CACHE_HOME="$SF/$1/cache"
    export HEARTH_DESKTOP_JSON="$STORE_LOOK" HEARTH_STORE_FIXTURE="$SF/${2:-.}" HEARTH_STORE_CATALOG="$SF/catalog.json"
  }
  store_done() {
    export HOME="$HOME_BEFORE_STORE"
    unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_CACHE_HOME HEARTH_DESKTOP_JSON HEARTH_STORE_FIXTURE HEARTH_STORE_CATALOG HOME_BEFORE_STORE
  }
fi
SW="$SF/session-world"
rm -rf "$SW"; mkdir -p "$SW"
for f in releases.json fuse; do [ -e "$SF/$f" ] && cp -a "$SF/$f" "$SW/"; done
echo '{"hearth": "1.18", "edition": "Debian edition"}' > "$SW/this-pc.json"
python3 - "$ROOT/os/system_files/usr/share/hearth/store/catalog.json" "$SW" <<'PY'
import json, os, sys
d = json.load(open(sys.argv[1])); w = sys.argv[2]
d["apps"] = [a for a in d["apps"] if a["id"] != "part-hearth-session"]
d["apps"].append({"id": "part-hearth-session", "name": "Session (Game Mode and Desktop Mode)", "short": "Session", "kind": "builtin", "group": "gamemode",
                  "open": "hearth-session", "about": "Session (Game Mode and Desktop Mode).", "icon": "S",
                  "part": {"id": "hearth-session", "version": "1.18.14", "os": "1.18", "path": "nimbus-session", "sha256": "0" * 64, "size": 9000000,
                           "url": "https://github.com/Dragongamer9/hearth-os/releases/download/part-hearth-session-1.18.14/hearth-session-1.18.14.tar.gz",
                           "notes": ["Firebox, the compositor Mantel runs on"]}})
json.dump(d, open(os.path.join(w, "catalog.json"), "w"), indent=1)
v = os.path.join(w, "parts", "hearth-session", "1.18.14")
os.makedirs(v); os.makedirs(os.path.join(w, "state")); os.makedirs(os.path.join(w, "none"))
for n, t in (("nimbus-session", "#!/bin/sh\n"), ("hearth-signin-bootstrap.deb", "x"),
             ("hearth-machine-fit", 'print(\'{"sound": {"needed": true, "on": false, "now": false}, "touch": {"needed": true, "on": false}}\')\n')):
    open(os.path.join(v, n), "w").write(t); os.chmod(os.path.join(v, n), 0o755)
json.dump({"id": "hearth-session", "version": "1.18.14", "os": "1.18", "path": "nimbus-session", "installed": 1798109505},
          open(os.path.join(w, "parts", "hearth-session", "part.json"), "w"))
PY
store_home home-a session-world
export HEARTH_STORE_CATALOG="$SW/catalog.json" HEARTH_PARTS="$SW/parts" HEARTH_PARTS_STATE="$SW/state"
run store-session-1-home hearth-store 0 "$BIN/hearth-store-app"
run store-session-2-updates hearth-store 0 "$BIN/hearth-store-app" --page updates
run store-session-3-parts hearth-store 0 "$BIN/hearth-store-app" --page parts
run store-session-4-question hearth-store 0 "$BIN/hearth-store-app" --app part-hearth-session --show signin
run store-session-5-page hearth-store 0 "$BIN/hearth-store-app" --app part-hearth-session
run store-session-6-controller hearth-store 0 "$BIN/hearth-store-app" --controller
run store-session-7-controller-updates hearth-store 0 "$BIN/hearth-store-app" --controller --page updates
swaymsg output HEADLESS-1 scale 1.5 >/dev/null 2>&1; sleep 0.5
run store-session-8-updates-150 hearth-store 0 "$BIN/hearth-store-app" --page updates
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; sleep 0.3
export HEARTH_PARTS="$SW/none"
run store-session-9-not-got hearth-store 0 "$BIN/hearth-store-app" --page updates
unset HEARTH_PARTS HEARTH_PARTS_STATE
store_done

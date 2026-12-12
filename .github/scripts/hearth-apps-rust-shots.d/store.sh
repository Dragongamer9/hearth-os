# The Hearth Store (hosts/hearth-ui/apps/store; checklist docs/mockups/checklists/hearth-store.md): every page of the
# approved mockups (docs/mockups/hearth-store/store-1…9) on a pretend world (hearth-store-fixture.py: the image's list
# of apps, pretend releases, home folders with apps installed, changed, or none, and offline). Sourced by
# hearth-apps-rust-test.sh inside its headless screen; run() pictures each one.
SF=/tmp/store-fixture
rm -rf "$SF"
python3 "$ROOT/.github/scripts/hearth-store-fixture.py" "$SF" "$ROOT/os/system_files/usr/share/hearth/store/catalog.json" || echo "::error title=store fixture::it couldn't be made"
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

store_home home-a
run store-1-home hearth-store 20 "$BIN/hearth-store-app"
# store-2 as the mockup has it: Command Center opened from Your apps (the same step as pressing its row there), so
# its back says "‹ Your apps". store-6 the same way (its page dimmed behind the dialog says "‹ Your apps" too).
run store-2-app-page hearth-store 0 "$BIN/hearth-store-app" --page yours --app command-center --show menu
run store-3-updates hearth-store 0 "$BIN/hearth-store-app" --page updates
run store-4-installing hearth-store 0 "$BIN/hearth-store-app" --demo-progress-app hearth-ai --demo-progress 62
run store-6-uninstall hearth-store 0 "$BIN/hearth-store-app" --page yours --app hearth-ai --show uninstall:hearth-ai
run store-7-controller hearth-store 0 "$BIN/hearth-store-app" --controller
run store-9-settings hearth-store 0 "$BIN/hearth-store-app" --page settings --focus s-test
run store-10-app-hearth-ai hearth-store 0 "$BIN/hearth-store-app" --page app:hearth-ai
run store-11-your-apps hearth-store 0 "$BIN/hearth-store-app" --page yours
run store-12-built-in hearth-store 0 "$BIN/hearth-store-app" --page built-in
run store-13-controller-updates hearth-store 0 "$BIN/hearth-store-app" --controller --page updates
# Looking for updates (the bar sliding) and Update all's bars, on the page you're on (the owner, Dec 5).
run store-14-updating-home hearth-store 0 "$BIN/hearth-store-app" --demo-updating
run store-15-updating-library hearth-store 0 "$BIN/hearth-store-app" --demo-updating --page updates
# Rooms board 9 (docs/mockups/rooms/rooms-9-app.png): the Updates page with the room's colour for what's selected and
# the main buttons (Game's red, Away's green); the Store's own orange whenever the room gives none (store-3 above).
ROOM9=$(mktemp -d)
printf '%s' '{"current": "game", "act:default": {"name": "Desk", "icon": "display", "order": -1}, "act:game": {"name": "Game", "icon": "pad", "color": "#e8344e", "order": 1}, "act:away": {"name": "Away", "icon": "car", "color": "#16b97a", "order": 2}}' > "$ROOM9/game.json"
printf '%s' '{"current": "away", "act:default": {"name": "Desk", "icon": "display", "order": -1}, "act:away": {"name": "Away", "icon": "car", "color": "#16b97a", "order": 2}}' > "$ROOM9/away.json"
run store-rooms-9-game hearth-store 0 env HEARTH_ACTIVITIES_JSON="$ROOM9/game.json" "$BIN/hearth-store-app" --page updates
run store-rooms-9-away hearth-store 0 env HEARTH_ACTIVITIES_JSON="$ROOM9/away.json" "$BIN/hearth-store-app" --page apps
rm -rf "$ROOM9"
# Opening it wrote none of your settings (red flag 9), and the daily check runs without a window.
[ -e "$XDG_CONFIG_HOME/nimbus/hearth-store.json" ] && echo "::error title=store::opening the Store wrote hearth-store.json: $(cat "$XDG_CONFIG_HOME/nimbus/hearth-store.json")"
"$BIN/hearth-store-app" --check > /tmp/store-check.log 2>&1 || echo "::error title=store --check::$(tail -c 800 /tmp/store-check.log | tr '\n' '|')"
echo "::notice title=store --check::$(tail -c 300 /tmp/store-check.log | tr '\n' ' ')"
store_done

store_home home-b
run store-5-repair hearth-store 0 "$BIN/hearth-store-app" --page repair:command-center
store_done

# Command Center's record is here but its AppImage isn't (the owner, Dec 10: "IF AN APP ISNT INSTALLED ON THE PC IS
# SHOULD NOT SHOW ITS INSTALLED"): not Installed, never Open; it needs repair, and Repair gets it again.
rm -rf "$SF/home-lost"; cp -a "$SF/home-a" "$SF/home-lost"
rm -f "$SF/home-lost/data/hearth/store/apps/command-center/Hearth-AI-Command-Center.AppImage"
[ -e "$SF/home-lost/data/hearth/store/apps/command-center/store.json" ] || echo "::error title=store-16::the pretend record of Command Center isn't where it was expected"
store_home home-lost
run store-16-appimage-gone hearth-store 0 "$BIN/hearth-store-app" --page yours --app command-center
run store-16-appimage-gone-w11 hearth-store 0 "$BIN/hearth-store-app" --page apps --app command-center
store_done

store_home home-c offline-world
run store-8-offline-empty hearth-store 0 "$BIN/hearth-store-app"
store_done

# 1.17 quick updates (mockups docs/mockups/1.17-quick-updates, checklist quick-updates.md): this PC on Hearth OS 1.17,
# Mantel and Hearth Files with quick updates waiting, Logitech G15's update gone back to the built-in one (store-14);
# Hearth Files' own page once its quick update runs (store-15).
QW="$SF/quick-world"
mkdir -p "$QW"
for f in releases.json fuse; do [ -e "$SF/$f" ] && cp -a "$SF/$f" "$QW/"; done
echo '{"hearth": "1.17", "edition": "Fedora edition"}' > "$QW/this-pc.json"
python3 - "$SF/catalog.json" "$QW" <<'PY'
import json, os, sys
d = json.load(open(sys.argv[1])); w = sys.argv[2]
part = lambda pid, v, notes: {"id": pid, "version": v, "os": "1.17", "path": "shell" if pid == "mantel" else pid,
    "url": "https://github.com/Dragongamer9/hearth-os/releases/download/part-%s-%s/%s-%s.tar.gz" % (pid, v, pid, v),
    "sha256": "0" * 64, "size": 2 * 1024 * 1024 if pid == "mantel" else 9 * 1024 * 1024, "notes": notes}
for a in d["apps"]:
    if a["id"] == "mantel":
        a["part"] = part("mantel", "1.17.1", ["Searching the app menu: a result always opens on the first click.", "The taskbar's clock keeps your 12 or 24 hour pick after a restart."])
    if a["id"] == "files":
        a["part"] = part("hearth-files-app", "1.17.2", ["Sort my Downloads remembers where it put things."])
    if a["id"] == "g15":
        a["part"] = part("hearth-g15-app", "1.17.1", [])
# A test version (Mantel in Rust) for the Windows 11 look's Tests and its page (store-w11-5)
rust = part("mantel-rust", "1.17.1", ["Mantel drawn in Rust: the same bar, dock, wallpaper and app menu", "Lighter and quicker: one small program"])
rust["missing"] = ["Quick Access, notifications, tray icons", "Right-click menus · the Super key opens the usual menu"]
rust["size"] = 8810000
d["tests"] = [{"id": "part-mantel-rust", "name": "Mantel in Rust (test)", "short": "Mantel in Rust", "kind": "builtin", "icon": "Rs",
               "from": "#e8834a", "to": "#b5541f", "card": "Mantel drawn in Rust: lighter and quicker. A test.", "part": rust}]
json.dump(d, open(os.path.join(w, "catalog.json"), "w"), indent=1)
for name, have in (("parts-a", {"hearth-g15-app": ("1.17.1", 2)}), ("parts-b", {"hearth-files-app": ("1.17.2", 0)})):
    for pid, (v, fails) in have.items():
        os.makedirs(os.path.join(w, name, "parts", pid, v), exist_ok=True)
        # its program, as hearth-part leaves it (a part.json alone isn't an installed copy: parts.rs Have.missing)
        with open(os.path.join(w, name, "parts", pid, v, pid), "w") as f:
            f.write("#!/bin/sh\n")
        os.chmod(os.path.join(w, name, "parts", pid, v, pid), 0o755)
        json.dump({"id": pid, "version": v, "os": "1.17", "path": pid, "installed": 1795305600}, open(os.path.join(w, name, "parts", pid, "part.json"), "w"))
        os.makedirs(os.path.join(w, name, "state"), exist_ok=True)
        json.dump({"version": v, "fails": fails}, open(os.path.join(w, name, "state", pid + ".json"), "w"))
PY
store_home home-a quick-world
export HEARTH_STORE_CATALOG="$QW/catalog.json" HEARTH_PARTS="$QW/parts-a/parts" HEARTH_PARTS_STATE="$QW/parts-a/state"
run store-14-quick-updates hearth-store 0 "$BIN/hearth-store-app" --page updates
export HEARTH_PARTS="$QW/parts-b/parts" HEARTH_PARTS_STATE="$QW/parts-b/state"
run store-15-quick-app-page hearth-store 0 "$BIN/hearth-store-app" --page built-in --app files
unset HEARTH_PARTS HEARTH_PARTS_STATE
store_done

# The Windows 11 Store's look (approved Nov 22; mockups docs/mockups/store-win11, checklist store-win11.md): Home, Apps
# and Library in the new frame (the title bar's search, the rail, the page's rounded layer), on the quick-update world
# (Mantel and Hearth Files with updates waiting), with Get test versions on for the rail's Tests.
store_home home-a quick-world
mkdir -p "$XDG_CONFIG_HOME/nimbus"
cp "$XDG_CONFIG_HOME/nimbus/hearth-store.json" /tmp/store-prefs.bak 2>/dev/null || true
echo '{"testVersions": true}' > "$XDG_CONFIG_HOME/nimbus/hearth-store.json"
export HEARTH_STORE_CATALOG="$QW/catalog.json"
run store-w11-1-home hearth-store 15 "$BIN/hearth-store-app"
run store-w11-2-apps hearth-store 0 "$BIN/hearth-store-app" --page apps
run store-w11-4-library hearth-store 0 "$BIN/hearth-store-app" --page library
run store-w11-tests hearth-store 0 "$BIN/hearth-store-app" --page tests
run store-w11-3-app-page hearth-store 0 "$BIN/hearth-store-app" --page apps --app command-center
run store-w11-5-test-version hearth-store 0 "$BIN/hearth-store-app" --page tests --app part-mantel-rust
run store-w11-6-settings hearth-store 0 "$BIN/hearth-store-app" --page settings
rm -f "$XDG_CONFIG_HOME/nimbus/hearth-store.json"
store_done

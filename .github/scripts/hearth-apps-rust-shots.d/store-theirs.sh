# The Store in the style of Brackhorn Desktop's own apps (theirs.rs, theirs_ui.rs; boards 49 to 56, his yes Dec 30, 2026): every page beside its
# board, in store-one.sh's pretend world (Flathub, AppImageHub, what's installed, updates waiting), with what the new pages show besides.
[ -d "${SF:-/tmp/store-fixture}/one-world" ] || . "$ROOT/.github/scripts/hearth-apps-rust-shots.d/store-one.sh"
[ -n "${HOME_BEFORE_STORE:-}" ] && store_done
TW="$SF/their-world"
rm -rf "$TW"; cp -a "$SF/one-world" "$TW"
python3 - "$TW" "$SF/home-a" <<'PY'
import json, os, sys, time
w, home = sys.argv[1], sys.argv[2]
now = int(time.time())
put = lambda n, d: open(os.path.join(w, n), "w").write(d if isinstance(d, str) else json.dumps(d))
put("flatpak-shared.txt", "org.gnome.Platform\t912.4 MB\norg.freedesktop.Platform\t640.0 MB\norg.kde.Platform\t1.1 GB\n")
put("flatpak-unused.txt", " 1.  org.kde.Platform  6.7  r\n")
put("lately.json", [{"key": "f:net.lutris.Lutris", "name": "Lutris", "from": "0.5.17", "to": "0.5.18", "at": now - 7200, "commit": "a" * 64}, {"key": "i:ultimaker-cura", "name": "UltiMaker Cura", "from": "5.7.0", "to": "5.8.0", "at": now - 90000}])
put("before.json", {"f:net.lutris.Lutris": "0.5.17"})
put("opened.json", {"net.lutris.Lutris": now - 3600, "com.obsproject.Studio": now - 100000})
# a category with more in it than the first page brought
f = os.path.join(w, "flathub-collection-category-Game-page-1-per_page-48.json")
d = json.load(open(f)); d["totalHits"] = 4120; json.dump(d, open(f, "w"))
# an AppImage whose menu entry is gone
open(os.path.join(home, "Applications", "krita.AppImage"), "w").write("pretend Krita AppImage\n" * 400000)
PY
# one of ours to get and one with a test version, in this world's list only
python3 - "$SF/catalog.json" "$TW" <<'PY'
import json, os, sys
f, w = sys.argv[1], sys.argv[2]
d = json.load(open(f)); os_ = json.load(open(os.path.join(w, "this-pc.json"))).get("version", "1.17")
part = lambda i, v: {"id": i, "version": v, "os": os_, "path": i, "url": "https://github.invalid/%s.tar.gz" % i, "sha256": "ab" * 32, "size": 48000000, "notes": ["Characters with bones", "Colors straight from the picture"], "missing": ["Clothes that move"]}
for e in d["apps"]:
    if e["id"] in ("forge", "listen", "imagine", "cleanup"): e["part"] = part("hearth-%s-app" % e["id"], "1.18.3")
t = dict(next(e for e in d["apps"] if e["id"] == "forge"), id="test-forge", name="Hearth Forge (test)", short="Forge (test)", kind="builtin", test=True)
d["tests"] = [t] ; json.dump(d, open(f, "w"))
json.dump({"booted": {"version": os_, "timestamp": "2026-12-20T04:10:00Z"}, "available": {"version": os_, "timestamp": "2026-12-29T04:10:00Z"}}, open(os.path.join(w, "system-status.json"), "w"))
PY
export HEARTH_STORE_LOOK=brackhorn
store_home home-a their-world
mkdir -p "$XDG_CONFIG_HOME/nimbus"; [ -s "$XDG_CONFIG_HOME/nimbus/hearth-store.json" ] || echo '{"testVersions": true}' > "$XDG_CONFIG_HOME/nimbus/hearth-store.json"
S="$BIN/hearth-store-app"
run store-theirs-1-home hearth-store 20 "$S"
run store-theirs-2-games hearth-store 3 "$S" --page cat:Games
run store-theirs-3-app hearth-store 3 "$S" --page flatpak:com.heroicgameslauncher.hgl
run store-theirs-4-search hearth-store 3 "$S" --page find:heroic
run store-theirs-5-updates hearth-store 3 "$S" --page updates
run store-theirs-6-on-this-pc hearth-store 3 "$S" --page yours
run store-theirs-7-settings hearth-store 3 "$S" --page settings
run store-theirs-8-tests hearth-store 3 "$S" --page tests
run store-theirs-9-ours hearth-store 3 "$S" --page apps
run store-theirs-10-updating hearth-store 3 "$S" --page updates --demo-updating
run store-theirs-11-appimage hearth-store 3 "$S" --page appimage:kdenlive
run store-theirs-12-our-app hearth-store 3 "$S" --app forge
run store-theirs-13-repair hearth-store 3 "$S" --page repair:command-center
OUT=$(swaymsg -t get_outputs -r | python3 -c 'import json,sys; print(json.load(sys.stdin)[0]["name"])')
swaymsg output "$OUT" scale 2 >/dev/null; sleep 1
run store-theirs-14-home-200 hearth-store 3 "$S"
run store-theirs-15-updates-200 hearth-store 3 "$S" --page updates
run store-theirs-16-app-200 hearth-store 3 "$S" --page flatpak:com.heroicgameslauncher.hgl
swaymsg output "$OUT" scale 1 >/dev/null; sleep 1
unset HEARTH_STORE_LOOK
store_done

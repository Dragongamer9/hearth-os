# Hearth Cleanup (hosts/hearth-ui/apps/cleanup; boards docs/mockups/hearth-cleanup, checklist
# docs/mockups/checklists/hearth-cleanup.md): the boards' drives, blocks, lists, big files and copies as the app keeps a
# look (scan.json, made by cleanup-fixture.py), shown through HEARTH_CLEANUP_FIXTURE, with its settings in a made-up
# home. 1 Overview; 2 Clean up; 3 Big and old files; 4 Settings; 5 the controller view (the ROG Xbox Ally's look, its
# notice); 6 Edit layout; 7 at rest. Then: opening it wrote nothing; the real look (no fixture) over a made-up home
# finds a removed game's prefix with saves, the Trash and copies; --auto runs.
swaymsg output HEADLESS-1 resolution 1920x1080 >/dev/null 2>&1; sleep 0.5
CH=/tmp/cleanup-home; rm -rf "$CH"; mkdir -p "$CH"
python3 "$ROOT/.github/scripts/hearth-apps-rust-shots.d/cleanup-fixture.py" "$CH" /tmp/cleanup-pc.json /tmp/cleanup-ally.json || echo "::error title=cleanup fixture::it couldn't be made"
CA="$BIN/hearth-cleanup-app"
CENV="HOME=$CH XDG_CONFIG_HOME=$CH/.config XDG_DATA_HOME=$CH/.local/share XDG_CACHE_HOME=$CH/.cache HEARTH_CLEANUP_FIXTURE=/tmp/cleanup-pc.json"
SHOT_WAIT=3 run cleanup-1-overview hearth-cleanup 0 env $CENV "$CA" --mouse
run cleanup-2-clean-up hearth-cleanup 0 env $CENV "$CA" --mouse --page clean
run cleanup-3-big-and-old hearth-cleanup 0 env $CENV "$CA" --mouse --page big
run cleanup-4-settings hearth-cleanup 0 env $CENV "$CA" --mouse --page settings
SHOT_WAIT=3 run cleanup-5-controller hearth-cleanup 0 env HOME=$CH XDG_CONFIG_HOME=$CH/.config XDG_DATA_HOME=$CH/.local/share HEARTH_CLEANUP_FIXTURE=/tmp/cleanup-ally.json HEARTH_CLEANUP_TOAST=1 "$CA" --controller --page clean
SHOT_WAIT=3 run cleanup-6-edit-layout hearth-cleanup 0 env $CENV HEARTH_ARRANGE_OPEN=cleanup:overview HEARTH_ARRANGE_PICK=map "$CA" --mouse
python3 "$ROOT/.github/scripts/hearth-apps-rust-shots.d/cleanup-fixture.py" --check "$CH" && echo "::notice title=cleanup::opening it wrote nothing"
run cleanup-0-at-rest hearth-cleanup 20 env $CENV "$CA" --mouse
# The real look over a made-up home (no fixture): a removed Steam game's prefix with a save, the Trash, two copies
RH=/tmp/cleanup-real; rm -rf "$RH"
mkdir -p "$RH/.local/share/Steam/steamapps/compatdata/1245620/pfx/drive_c/users/steamuser/AppData/Roaming/EldenRing" "$RH/.local/share/Trash/files" "$RH/.local/share/Trash/info" "$RH/Downloads" "$RH/Pictures"
echo save > "$RH/.local/share/Steam/steamapps/compatdata/1245620/pfx/drive_c/users/steamuser/AppData/Roaming/EldenRing/ER0000.sl2"
head -c 60000000 /dev/urandom > "$RH/Pictures/clip.mov"; cp "$RH/Pictures/clip.mov" "$RH/Downloads/clip.mov"
echo x > "$RH/.local/share/Trash/files/old.txt"; printf '[Trash Info]\nPath=/x/old.txt\nDeletionDate=2026-11-02T10:00:00\n' > "$RH/.local/share/Trash/info/old.txt.trashinfo"
env HOME=$RH XDG_CONFIG_HOME=$RH/.config XDG_DATA_HOME=$RH/.local/share XDG_CACHE_HOME=$RH/.cache "$CA" --auto; echo "::notice title=cleanup --auto::exit $?"
if [ -s "$RH/.local/share/hearth/cleanup/scan.json" ]; then
  python3 - "$RH/.local/share/hearth/cleanup/scan.json" <<'PY'
import json, sys
s = json.load(open(sys.argv[1]))
ids = [i["id"] for i in s["items"]]
ok = "prefix-1245620" in ids and "trash" in ids and any(d["name"] == "clip.mov" for d in s["dups"])
saves = [i for i in s["items"] if i["id"] == "prefix-1245620"]
ok = ok and saves and saves[0]["saves"] and not saves[0]["ticked"]
print(("::notice title=cleanup real look::" if ok else "::error title=cleanup real look::") + "items %s · copies %s · drives %s" % (ids, [d["name"] for d in s["dups"]], [d["name"] for d in s["drives"]]))
PY
else
  echo "::error title=cleanup --auto::it kept no look (scan.json)"
fi
[ -e "$RH/.local/share/Steam/steamapps/compatdata/1245620" ] && echo "::notice title=cleanup --auto::the prefix with saves is still there (cleaning by itself is off)" || echo "::error title=cleanup --auto::the prefix with saves went"
swaymsg output HEADLESS-1 resolution 1280x800 >/dev/null 2>&1; sleep 0.3

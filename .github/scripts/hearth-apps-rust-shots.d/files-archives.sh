# Hearth Files' archives that open like folders (hosts/hearth-ui/apps/files/src/arc.rs; the approved board
# docs/mockups/files-rustyfiles/files-rustyfiles-1-archives.png, checklist docs/mockups/checklists/files-rustyfiles.md).
# A ZIP like the board's, opened like a folder, with the details pane; a locked one asking for its password when the
# runner has zip. Sourced by hearth-apps-rust-test.sh inside its headless screen: run NAME APP_ID REST BINARY ARGS…
H="$HOME"
mkdir -p "$H/Downloads"
python3 - "$H/Downloads" <<'PY' || echo "::warning title=files-archives::the sample archive wasn't made"
import sys, zipfile, os, time
d = sys.argv[1]
t = time.mktime((2026, 11, 15, 18, 20, 0, 0, 0, -1))
with zipfile.ZipFile(os.path.join(d, "Capture-Card-1.1.zip"), "w", zipfile.ZIP_DEFLATED) as z:
    def put(name, data):
        zi = zipfile.ZipInfo(name, time.localtime(t)[:6])
        zi.compress_type = zipfile.ZIP_DEFLATED if not name.endswith("/") else zipfile.ZIP_STORED
        z.writestr(zi, data)
    put("app/lib/", b"")
    put("app/lib/libcapture.so", os.urandom(300000))
    put("app/assets/", b"")
    put("app/assets/splash.png", os.urandom(90000))
    put("app/capture-card", os.urandom(180000) + b"\0" * 400000)
    put("app/capture-card.desktop", b"[Desktop Entry]\nName=Capture Card\nExec=capture-card\n")
    put("app/icon.png", os.urandom(84000))
    put("app/README.txt", b"Capture Card 1.1\n" * 380)
    put("app/LICENSE", b"GNU GENERAL PUBLIC LICENSE\n" * 1300)
PY
if command -v zip >/dev/null; then
  (cd "$H/Downloads" && printf 'secret photos\n' > notes.txt && zip -q -P secret Photos-2025.zip notes.txt && rm -f notes.txt)
fi
run files-archives-1-inside-a-zip hearth-files 0 "$BIN/hearth-files-app" "$H/Downloads/Capture-Card-1.1.zip/app" --view details --show pane
run files-archives-2-top-of-a-zip hearth-files 0 "$BIN/hearth-files-app" "$H/Downloads/Capture-Card-1.1.zip" --view details
if [ -f "$H/Downloads/Photos-2025.zip" ]; then
  run files-archives-3-locked hearth-files 0 "$BIN/hearth-files-app" "$H/Downloads/Photos-2025.zip"
fi

# Rename several at once (src/rename.rs; board 3): ten photos, the board's steps, one name already taken
mkdir -p "$H/Pictures/Trains"
for i in 0412 0413 0414 0415 0416 0417 0418 0419 0420; do
  [ -f "$H/Pictures/mountains.jpg" ] && cp "$H/Pictures/mountains.jpg" "$H/Pictures/Trains/IMG_$i.jpg" || head -c 2000 /dev/urandom > "$H/Pictures/Trains/IMG_$i.jpg"
done
cp "$H/Pictures/Trains/IMG_0412.jpg" "$H/Pictures/Trains/img_0421.JPG"
touch "$H/Pictures/Trains/2026-11-10 Night Express 0421 (10).JPG"
run files-archives-4-rename-several hearth-files 0 "$BIN/hearth-files-app" "$H/Pictures/Trains" --view details --show rename-several

# Search every drive (src/search_all.rs; board 4): the name index built first, then a search of every drive
HS="$HEARTH_SHELL_DIR/hearth-search"; [ -f "$HS" ] || HS=
if [ -n "$HS" ]; then
  mkdir -p "$H/Documents/Trains" && touch "$H/Documents/Night Express.png" "$H/Documents/Trains/night express route.txt" "$H/Downloads/night-express-trailer.mp4"
  timeout 120 python3 "$HS" index >/dev/null 2>&1 || echo "::warning title=files-archives::hearth-search index didn't finish"
  run files-archives-5-every-drive hearth-files 0 "$BIN/hearth-files-app" "$H" --view details --search-all "night express"
fi

# Folder sizes and disk usage (src/du.rs; board 6): a few folders of different sizes, the page with its treemap
mkdir -p "$H/Games/SteamLibrary" "$H/Games/Trainz" "$H/Games/Emulation" "$H/Games/Backups" "$H/Games/Videos" "$H/Games/Heroic"
for d in SteamLibrary:40 Trainz:14 Emulation:10 Backups:6 Videos:5 Heroic:3; do head -c "$(( ${d#*:} * 1000000 ))" /dev/urandom > "$H/Games/${d%%:*}/data.bin"; done
run files-archives-6-disk-usage hearth-files 0 "$BIN/hearth-files-app" "usage:$H/Games"

# Rules for a folder (src/rules.rs; board 7): a Downloads like the board's, its three rules (two on), what a run would do
RD="$H/Tidy/Downloads"; mkdir -p "$RD" "$H/.config/hearth/files"
for f in "Night Express.png" "screenshot-1121.png" "xbox-clip-1116.mp4" "notes.txt"; do head -c 3000 /dev/urandom > "$RD/$f"; done
for f in "Capture-Card-1.0.AppImage:52" "hearth-1.17.deb:40" "hearth-1.18.deb:2"; do
  n="${f%%:*}"; d="${f##*:}"; head -c 3000 /dev/urandom > "$RD/$n"; touch -d "$d days ago" "$RD/$n"
done
python3 - "$RD" "$H/.config/hearth/files/rules.json" <<'PY'
import json, sys
d, f = sys.argv[1], sys.argv[2]
json.dump({d: {"auto": False, "rules": [
  {"name": "Pictures into Pictures › From downloads", "on": True, "kind": "Picture", "then": 0, "to": "~/Pictures/From downloads"},
  {"name": "Old installers to the Trash", "on": True, "ends": ["deb", "AppImage", "exe"], "olderDays": 30, "then": 3},
  {"name": "Videos by month", "on": False, "kind": "Video", "then": 1, "to": "~/Videos/{year}-{month}"}]}}, open(f, "w"))
PY
run files-archives-7-rules hearth-files 0 "$BIN/hearth-files-app" "$RD" --view details --show rules

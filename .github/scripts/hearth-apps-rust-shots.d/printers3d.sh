# 3D printers (docs/PRINTERS.md): the printer helper's own tests (hosts/linux/test/test_hearth_printers.py, against a
# pretend Flashforge Adventurer 5M), then pictures, at 100 % and 150 %, against that pretend 5M (fake_flashforge_5m.py:
# printing, 62 %, with a camera) paired by the helper itself, a pretend password store (the check code goes there,
# never a file) and the Anycubic Chiron as it is today:
#   printers3d-1-settings        Settings › Hearth › 3D printers: both printers, the 5M live with its camera
#   printers3d-3-forge-send      Hearth Forge's Send it to: "Adventurer 5M · print it" next to the Chiron, live
#   printers3d-4-forge-summary   … the summary before Print (time, filament, size in inches, which printer)
#   printers3d-5-off             Settings with the printer turned off: says so, with Try again
# Then: opening Settings saved nothing.
PX=/tmp/printers-fx; rm -rf "$PX"; mkdir -p "$PX/bin" "$PX/secrets" "$PX/config/nimbus" "$PX/data" "$PX/cache"
if (cd "$ROOT" && python3 -W ignore -m unittest -v hosts/linux/test/test_hearth_printers.py) >/tmp/printers-tests.log 2>&1; then
  echo "::notice title=printers tests::$(grep -c ' ... ok$' /tmp/printers-tests.log) passed · $(tail -n 3 /tmp/printers-tests.log | tr '\n' ' ')"
else
  grep -E '^(FAIL|ERROR):' /tmp/printers-tests.log | head -20 | while read -r l; do echo "::error title=printers tests::$l"; done
  echo "::error title=printers tests::$(grep -E -B2 -A12 '^(FAIL|ERROR):' /tmp/printers-tests.log | tail -c 3500 | tr '\n' '|')"
fi
cat > "$PX/bin/secret-tool" <<'EOF2'
#!/usr/bin/env python3
import os, sys, hashlib
d = os.environ['FAKE_SECRETS']
args = [a for a in sys.argv[2:] if not a.startswith('--label')]
f = os.path.join(d, hashlib.sha1(' '.join(args).encode()).hexdigest())
if sys.argv[1] == 'store': open(f, 'w').write(sys.stdin.read())
elif sys.argv[1] == 'lookup':
    if not os.path.exists(f): sys.exit(1)
    sys.stdout.write(open(f).read())
elif sys.argv[1] == 'clear' and os.path.exists(f): os.remove(f)
EOF2
chmod +x "$PX/bin/secret-tool"
chmod -R a+rwX "$PX"
FFP="$ROOT/hosts/linux/test/fake_flashforge_5m.py"
python3 "$FFP" 18898 18899 18900 --printing --camera http://127.0.0.1:18898/camera >/tmp/printers-fake.log 2>&1 &
pf=$!
sleep 1
PENV="XDG_CONFIG_HOME=$PX/config XDG_DATA_HOME=$PX/data XDG_CACHE_HOME=$PX/cache FAKE_SECRETS=$PX/secrets HEARTH_PRINTERS_PORTS=18898:18899 HEARTH_PRINTERS_PROBE=127.0.0.1:18900 HEARTH_PRINTERS_SETTLE=0 PATH=$PX/bin:$PATH TZ=UTC"
PH="$ROOT/hosts/linux/desktop/shell/hearth_printers.py"
paired=$(printf '%s' 4f2a91c3 | env $PENV python3 "$PH" pair --ip 127.0.0.1 --serial SNMOMC9900123 --name "Adventurer 5M")
echo "$paired" | grep -q '"ok": true' && echo "::notice title=printers::paired the pretend 5M" || echo "::error title=printers::pairing failed: $paired"
cp "$PX/config/nimbus/printers.json" /tmp/printers-before.json
grep -q 4f2a91c3 "$PX/config/nimbus/printers.json" && echo "::error title=printers::the check code is in printers.json"
run printers3d-1-settings hearth-settings 0 env $PENV "$BIN/hearth-settings-app" --page printers3d
swaymsg output HEADLESS-1 scale 1.5 >/dev/null 2>&1; sleep 0.5
run printers3d-1-settings-150 hearth-settings 0 env $PENV "$BIN/hearth-settings-app" --page printers3d
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; sleep 0.3
cmp -s "$PX/config/nimbus/printers.json" /tmp/printers-before.json && echo "::notice title=printers settings::opening it saved nothing" || echo "::error title=printers settings::opening it changed printers.json"
# Hearth Forge: its made-up folder (forge-fixture.py), its service, and the same printers
FFX=/tmp/printers-forge-fx
FDIR="$ROOT/.github/scripts/hearth-apps-rust-shots.d"
python3 "$FDIR/forge-fixture.py" make "$FFX" >/dev/null 2>&1 || echo "::warning title=printers forge::its fixture couldn't be made"
env PATH="$FFX/bin:$PATH" HEARTH_FORGE_DIR="$FFX/Forge" XDG_STATE_HOME="$FFX/state" HEARTH_FORGE_DATA="$FFX/data/hearth/forge" python3 "$ROOT/hosts/hearth-ui/apps/forge/helper/hearth-forge.py" serve >/tmp/printers-forge-serve.log 2>&1 &
fsv=$!
sleep 2
cat > "$PX/summary.json" <<EOF2
{"ok": true, "job": "$PX/cache/hearth/printers/job-demo", "printer": "ff5m-snmomc9900123", "printerName": "Adventurer 5M", "model": "lantern.stl",
 "time": 4350, "grams": 13.62, "ounces": 0.48, "mm": 4572.0, "feet": 15.0, "layers": 150, "sizeMm": [50.8, 50.8, 101.6], "sizeIn": [2.0, 2.0, 4.0],
 "bedIn": [8.66, 8.66, 8.66], "fits": true, "filament": "Flashforge PLA Basic", "quality": "0.20mm Standard", "orca": "flatpak"}
EOF2
FENV="$PENV XDG_DATA_HOME=$FFX/data HEARTH_FORGE_DIR=$FFX/Forge PATH=$PX/bin:$FFX/bin:$PATH"
# the printer helper is written into Forge's data folder too: the same printers list (XDG_CONFIG_HOME) and password store
swaymsg output HEADLESS-1 mode 1920x1080 >/dev/null 2>&1 || true
SHOT_WAIT=6 run printers3d-3-forge-send hearth-forge 0 env $FENV "$BIN/hearth-forge-app"
SHOT_WAIT=6 run printers3d-4-forge-summary hearth-forge 0 env $FENV "$BIN/hearth-forge-app" --demo-print-summary "$PX/summary.json"
swaymsg output HEADLESS-1 scale 1.5 >/dev/null 2>&1; sleep 0.5
SHOT_WAIT=6 run printers3d-4-forge-summary-150 hearth-forge 0 env $FENV "$BIN/hearth-forge-app" --demo-print-summary "$PX/summary.json"
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; sleep 0.3
swaymsg output HEADLESS-1 resolution 1280x800 >/dev/null 2>&1 || true
kill $fsv 2>/dev/null
# the printer turned off: says so, with Try again
kill $pf 2>/dev/null; sleep 0.5
run printers3d-5-off hearth-settings 0 env $PENV "$BIN/hearth-settings-app" --page printers3d
true

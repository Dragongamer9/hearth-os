# Hearth Pilot (hosts/hearth-ui/apps/pilot; the approved boards docs/mockups/hearth-pilot, every part in
# docs/mockups/checklists/hearth-pilot.md). A made-up home: today's jobs in the history, three Steam games (one online
# only, so it won't play it), a saved move. The app's three pages (1 measured at rest), a damaged history (said, never
# shown as empty or written over), then the voice bar as each board shows it (bar --show: a sample, nothing heard,
# read or pressed), over the app as it would be over any window. Then: opening the app wrote nothing.
# Sourced by hearth-apps-rust-test.sh inside its headless screen; run() pictures each one.
PH=/tmp/pilot-home; rm -rf "$PH"; mkdir -p "$PH/.local/share/hearth/pilot" "$PH/.local/share/Steam/steamapps" "$PH/.config/nimbus"
PB="$BIN/hearth-pilot"
PENV="HEARTH_PILOT_SAMPLE_CARD=NVIDIA_GeForce_RTX_5070 HOME=$PH XDG_CONFIG_HOME=$PH/.config XDG_DATA_HOME=$PH/.local/share XDG_STATE_HOME=$PH/.local/state XDG_RUNTIME_DIR=$XDG_RUNTIME_DIR"
psay() { echo "::notice title=pilot::$1"; }
pbad() { echo "::error title=pilot::$1"; }
python3 - "$PH" <<'PY'
import json, sys, time
h = sys.argv[1]; now = int(time.time())
jobs = [
  {"at": now - 300, "asked": "clean up my downloads", "did": "Put 12 pictures in Pictures and deleted 4 installers", "actions": 9, "plans": 1, "pictures": 0, "secs": 3.8, "noAi": False, "cost": 0.004, "outcome": "finished", "saidYes": True, "game": ""},
  {"at": now - 1800, "asked": "turn the volume down", "did": "Turned the volume down to 30%", "actions": 1, "plans": 0, "pictures": 0, "secs": 0.2, "noAi": True, "cost": 0.0, "outcome": "finished", "saidYes": False, "game": ""},
  {"at": now - 2400, "asked": "open steam", "did": "Opened Steam", "actions": 1, "plans": 0, "pictures": 0, "secs": 0.3, "noAi": True, "cost": 0.0, "outcome": "finished", "saidYes": False, "game": ""},
  {"at": now - 3600, "asked": "play balatro and win the first blind", "did": "Played Balatro: won the first blind", "actions": 31, "plans": 0, "pictures": 9, "secs": 140, "noAi": False, "cost": 0.02, "outcome": "finished", "saidYes": False, "game": "Balatro"},
  {"at": now - 86400, "asked": "open steam", "did": "Opened Steam", "actions": 1, "plans": 0, "pictures": 0, "secs": 0.3, "noAi": True, "cost": 0.0, "outcome": "finished", "saidYes": False, "game": ""},
]
json.dump({"jobs": jobs}, open(h + "/.local/share/hearth/pilot/history.json", "w"))
for app, name in (("2379780", "Balatro"), ("1145360", "Hades"), ("730", "Counter-Strike 2")):
    open(h + "/.local/share/Steam/steamapps/appmanifest_%s.acf" % app, "w").write('"AppState"\n{\n\t"appid"\t\t"%s"\n\t"name"\t\t"%s"\n}\n' % (app, name))
json.dump({"moves": [{"name": "Move 1", "game": "2379780", "frames": [[120, {"held": ["A"], "l": [0, 0], "r": [0, 0], "t": [0, 0], "d": [0, 0]}], [16, {"held": [], "l": [0, 0], "r": [0, 0], "t": [0, 0], "d": [0, 0]}]]}]}, open(h + "/.local/share/hearth/pilot/moves.json", "w"))
# the game brain, downloaded (the files it checks for; the card is named for the picture, as the boards show it)
b = h + "/.local/share/hearth/pilot/brain"
import os
os.makedirs(b + "/env/bin", exist_ok=True)
for f in ("ng.pt", "env/bin/python"):
    open(b + "/" + f, "w").close()
json.dump({"at": now, "cpu": False, "parts": []}, open(b + "/ready.json", "w"))
PY
"$PB" --help >/tmp/pilot-help.txt 2>&1 && grep -q "play GAME" /tmp/pilot-help.txt && psay "--help lists its commands" || pbad "--help: $(head -c 400 /tmp/pilot-help.txt | tr '\n' '|')"
"$PB" frobnicate >/tmp/pilot-bad.txt 2>&1 && pbad "an unknown command didn't fail" || psay "an unknown command says so: $(head -c 160 /tmp/pilot-bad.txt)"
before=$(cd "$PH" && find . -type f ! -name '*.lock' -exec md5sum {} + | sort | md5sum)
run pilot-1-home hearth-pilot 20 env $PENV "$PB"
run pilot-2-games hearth-pilot 0 env $PENV "$PB" games
run pilot-3-settings hearth-pilot 0 env $PENV "$PB" settings
after=$(cd "$PH" && find . -type f ! -name '*.lock' -exec md5sum {} + | sort | md5sum)
[ "$before" = "$after" ] && psay "opening the app wrote nothing" || pbad "opening the app changed a file in the home folder"
# Settings › Hearth › Hearth Pilot in the Settings app (the settings board: two columns when the window is wide enough),
# with Hearth Pilot where the page looks for it (~/.local/bin) and the game brain downloaded
mkdir -p "$PH/.local/bin"; ln -sf "$PB" "$PH/.local/bin/hearth-pilot"
SHOT_WAIT=6 run pilot-5-settings-app hearth-settings 0 env $PENV "$BIN/hearth-settings-app" --page hearth-pilot
# a damaged history: said, left as it is
PD=/tmp/pilot-damaged; rm -rf "$PD"; mkdir -p "$PD/.local/share/hearth/pilot"; printf '{ not a list' > "$PD/.local/share/hearth/pilot/history.json"
run pilot-4-damaged-history hearth-pilot 0 env HOME=$PD XDG_CONFIG_HOME=$PD/.config XDG_DATA_HOME=$PD/.local/share "$PB"
[ "$(cat "$PD/.local/share/hearth/pilot/history.json")" = '{ not a list' ] && psay "the damaged history was left as it is" || pbad "the damaged history was written over"
# the voice bar, as the boards show it, over the app
env $PENV "$PB" >/tmp/pilot-backdrop.log 2>&1 &
pback=$!
for i in $(seq 1 300); do mapped hearth-pilot && break; sleep 0.02; done
for b in talk listen see ask game; do
  env $PENV "$PB" bar --show $b >"/tmp/pilot-bar-$b.log" 2>&1 &
  pid=$!
  sleep 2.5
  grim "$ROOT/shots/pilot-bar-$b.png" 2>/tmp/grim.log || echo "::warning title=pilot-bar-$b::grim: $(cat /tmp/grim.log)"
  kill -0 $pid 2>/dev/null || pbad "bar --show $b ended by itself: $(tail -c 1200 /tmp/pilot-bar-$b.log | tr '\n' '|')"
  echo "SHOT pilot-bar-$b firstframe=overlay" >> "$ROOT/results.txt"
  kill $pid 2>/dev/null; wait $pid 2>/dev/null
  sleep 0.3
done
# Speed (the owner, Dec 15: "Blazing fast"): quick commands through the real engine (no AI: they never reach Claude),
# timed by the engine itself into the history, and reading a Hearth app's window through its map. Measured here, on
# CI's slow headless screen. Clicks are timed in the pilot-clicks job (it needs /dev/uinput).
kill $pback 2>/dev/null; timeout 3 tail --pid=$pback -f /dev/null 2>/dev/null || kill -9 $pback 2>/dev/null
PS=/tmp/pilot-speed; rm -rf "$PS"; mkdir -p "$PS/.config/nimbus"
SENV="HOME=$PS XDG_CONFIG_HOME=$PS/.config XDG_DATA_HOME=$PS/.local/share XDG_STATE_HOME=$PS/.local/state XDG_RUNTIME_DIR=$XDG_RUNTIME_DIR"
env $SENV "$PB" bar >/tmp/pilot-engine.log 2>&1 &
peng=$!
for i in $(seq 1 100); do [ -S "$XDG_RUNTIME_DIR/hearth-pilot.sock" ] && break; sleep 0.05; done
[ -S "$XDG_RUNTIME_DIR/hearth-pilot.sock" ] || pbad "the engine's socket didn't appear: $(tail -c 600 /tmp/pilot-engine.log | tr '\n' '|')"
# a Hearth app opened while Hearth Pilot runs maps itself (hosts/hearth-ui/src/appmap.rs)
env $SENV "$PB" >/tmp/pilot-mapped.log 2>&1 &
pmap=$!
for i in $(seq 1 300); do mapped hearth-pilot && break; sleep 0.02; done
sleep 1
map=$(ls "$XDG_RUNTIME_DIR"/hearth-apps/$pmap.json 2>/dev/null)
if [ -n "$map" ]; then
  python3 - "$map" <<'PY'
import json, sys
m = json.load(open(sys.argv[1]))
els = m["elements"]
print("::notice title=pilot app map::%d things on Hearth Pilot's own window (%d buttons, %d text boxes): %s" % (len(els), sum(e["role"] == "button" for e in els), sum(e["role"] == "entry" for e in els), ", ".join(e["name"] for e in els if e["role"] == "button")[:600]))
PY
  # Firebox lists where each window is (hosts/firebox/src/hearth-windows.c); this CI screen is sway, so the same facts
  # come from sway's own list, in Firebox's file shape
  swaymsg -t get_tree 2>/dev/null | python3 -c '
import json, sys
t = json.load(sys.stdin); out = []
def walk(n):
    if n.get("pid") and n.get("type") in ("con", "floating_con"):
        r = n["rect"]; out.append({"app": n.get("app_id") or "", "title": n.get("name") or "", "front": bool(n.get("focused")), "x": r["x"], "y": r["y"], "width": r["width"], "height": r["height"], "fullscreen": False, "pid": n["pid"]})
    for c in n.get("nodes", []) + n.get("floating_nodes", []): walk(c)
walk(t)
r = t["rect"]
json.dump({"version": 1, "screen": {"x": r["x"], "y": r["y"], "width": r["width"], "height": r["height"]}, "windows": out}, open(sys.argv[1], "w"))
' "$XDG_RUNTIME_DIR/firebox-windows.json"
  best=999999
  for n in 1 2 3 4 5; do
    pa=$(date +%s%N); env $SENV "$PB" see >/tmp/pilot-see.txt 2>&1; ok=$?; pb=$(date +%s%N)
    ms=$(( (pb - pa) / 1000000 )); [ $ms -lt $best ] && best=$ms
  done
  [ $ok = 0 ] && echo "::notice title=pilot speed::reading a Hearth app's window (its map): best of 5, $best ms, $(wc -l </tmp/pilot-see.txt) lines: $(head -4 /tmp/pilot-see.txt | tr '\n' '|' | cut -c1-300)" \
    || pbad "reading the mapped window failed: $(head -c 300 /tmp/pilot-see.txt | tr '\n' ' ')"
  rm -f "$XDG_RUNTIME_DIR/firebox-windows.json"
else
  pbad "Hearth Pilot's own window wrote no map while Hearth Pilot ran: $(ls "$XDG_RUNTIME_DIR/hearth-apps" 2>&1 | tr '\n' ' ')"
fi
kill $pmap 2>/dev/null; timeout 3 tail --pid=$pmap -f /dev/null 2>/dev/null || kill -9 $pmap 2>/dev/null
taken=""
for words in "copy" "maximize this" "scroll down" "volume down"; do
  pa=$(date +%s%N); env $SENV "$PB" do "$words" >/tmp/pilot-do.txt 2>&1; pb=$(date +%s%N)
  for i in $(seq 1 60); do grep -q "\"asked\": *\"$words\"" "$PS/.local/share/hearth/pilot/history.json" 2>/dev/null && break; sleep 0.05; done
  taken="$taken “$words” $(( (pb - pa) / 1000000 )) ms;"
done
psay "quick commands taken:$taken"
# one notice for all of them: a step shows only 10
python3 - "$PS/.local/share/hearth/pilot/history.json" <<'PY' || pbad "no quick command reached the history"
import json, sys
jobs = json.load(open(sys.argv[1]))["jobs"]
print("::notice title=pilot speed::quick commands done: " + " | ".join("“%s” %s in %.0f ms, %s AI" % (j["asked"], j["outcome"], j["secs"] * 1000, "no" if j.get("noAi") else "with") for j in jobs)[:900])
assert jobs
PY
grep -iE "error|refus|busy|panick" /tmp/pilot-engine.log | head -5 | while read -r l; do psay "engine: $(echo "$l" | cut -c1-300)"; done
kill $peng 2>/dev/null; timeout 3 tail --pid=$peng -f /dev/null 2>/dev/null || kill -9 $peng 2>/dev/null

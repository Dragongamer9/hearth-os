#!/bin/bash
# trivet.yml's "run" job: Trivet on a headless Wayland screen (sway), as an ordinary user, against stand-ins for the
# three chats (hosts/hearth-trivet/tests/fixtures/sites, served on 127.0.0.1:8765; HEARTH_TRIVET_SITES points Trivet at them).
# HEARTH_TRIVET_SCRIPT drives the same calls Trivet's page makes, at the moments the boards show, and takes the pictures
# (grim) from inside, so each one is of the state it names. Three sizes: desk (1920 x 1080), desk150 (the same screen at
# 150 %) and hand (1280 x 800, as Game Mode opens it: --fullscreen, controller hints).
# Checked: a whole job goes from the owner's words to JOB DONE through all three, its code is committed to the job's
# own branch as the checkout's name (Dragongamer9) with no added lines and sent to the checkout's remote; opening
# Trivet writes no settings file.
set -u
ROOT="$PWD"
B="$ROOT/bin/hearth-trivet"
SITES="$ROOT/hosts/hearth-trivet/tests/fixtures/sites"
chmod +x "$B"
mkdir -p "$ROOT/shots" && chmod 777 "$ROOT/shots"
id ci >/dev/null 2>&1 || useradd -m ci
RUNDIR=/tmp/xdg-ci
mkdir -p "$RUNDIR" && chown ci "$RUNDIR" && chmod 700 "$RUNDIR"
chmod -R a+rX "$ROOT/bin" "$ROOT/hosts" "$ROOT/docs" 2>/dev/null
fail=0
( cd "$SITES" && exec python3 -m http.server 8765 --bind 127.0.0.1 ) >/tmp/http.log 2>&1 &
python3 "$ROOT/hosts/linux/desktop/theme/hearth-theme" --app-css hearth dark > /tmp/theme.css && chmod a+r /tmp/theme.css
# CI's picture of a branch (what the fake gh "downloads"): the card from the job board's mockup
convert "$ROOT/docs/mockups/trivet/desk-3-job.png" -crop 520x292+1008+439 +repage /tmp/ci-picture.png 2>/dev/null && chmod a+r /tmp/ci-picture.png

for size in 1920x1080 1280x800; do
  cat > "/tmp/sway-$size.conf" <<CONF
output HEADLESS-1 resolution $size position 0 0 bg #101010 solid_color
default_border none
for_window [title="^Trivet\$"] fullscreen enable
CONF
done

cat > /tmp/inner.sh <<'INNER'
#!/bin/bash
set -u
ROOT="$1"; SIZE="$2"; TAG="$3"; SCALE="$4"
B="$ROOT/bin/hearth-trivet"
SH="$ROOT/shots"
export XDG_RUNTIME_DIR=/tmp/xdg-ci WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1
export WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1 WEBKIT_DISABLE_COMPOSITING_MODE=1 LIBGL_ALWAYS_SOFTWARE=1 NO_AT_BRIDGE=1 HEARTH_REDUCE_MOTION=1
rm -f "$XDG_RUNTIME_DIR"/wayland-* "$XDG_RUNTIME_DIR/hearth/trivet.sock"
sway -c "/tmp/sway-$SIZE.conf" >/tmp/sway-$TAG.log 2>&1 &
for i in $(seq 1 100); do ls "$XDG_RUNTIME_DIR"/wayland-* >/dev/null 2>&1 && break; sleep 0.1; done
export WAYLAND_DISPLAY=$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-* | grep -v lock | head -1)")
[ -n "$WAYLAND_DISPLAY" ] || { echo "::error title=sway::no Wayland screen"; exit 1; }
export SWAYSOCK=$(ls "$XDG_RUNTIME_DIR"/sway-ipc.* 2>/dev/null | head -1)
[ "$SCALE" != 1 ] && swaymsg output HEADLESS-1 scale "$SCALE" >/dev/null
EXTRA=(); [ "$TAG" = hand ] && EXTRA=(--fullscreen)
S="http://127.0.0.1:8765"

# home NAME: a fresh home folder with Hearth's look, a git checkout for jobs' code (its pushes go to a local copy
# standing in for GitHub) and a stand-in gh that knows of one CI run with a picture
home() {
  H=/tmp/home-$TAG-$1; rm -rf "$H"; mkdir -p "$H/.config/hearth" "$H/.config/nimbus" "$H/bin"
  cp /tmp/theme.css "$H/.config/hearth/theme.css"
  git init -q --bare "$H/origin.git"
  git init -q -b feature/hearth-truck "$H/hearth-os"
  ( cd "$H/hearth-os" && git config user.name Dragongamer9 && git config user.email Dragongamer9@users.noreply.github.com &&
    git remote add origin https://github.com/Dragongamer9/hearth-os &&
    git config "url.$H/origin.git.pushInsteadOf" https://github.com/Dragongamer9/hearth-os &&
    printf '# hearth-os\n' > README.md && cp "$ROOT/hosts/hearth-trivet/tests/fixtures/CLAUDE.md" CLAUDE.md && git add -A && git commit -qm "Hearth Truck so far" )
  cat > "$H/bin/gh" <<'GH'
#!/bin/sh
case "$1 $2" in
  "run list") echo '[{"databaseId": 48815207, "status": "completed", "conclusion": "success", "name": "Hearth Truck", "workflowName": "hearth-truck.yml", "url": "https://github.com/Dragongamer9/hearth-os/actions/runs/48815207", "displayTitle": "Job 1"}]' ;;
  "run download") d=; while [ $# -gt 0 ]; do [ "$1" = -D ] && d=$2; shift; done; mkdir -p "$d/truck-shots"; cp /tmp/ci-picture.png "$d/truck-shots/home-1280x720.png" ;;
  *) exit 1 ;;
esac
GH
  chmod +x "$H/bin/gh"
  export HOME="$H" XDG_CONFIG_HOME="$H/.config" XDG_DATA_HOME="$H/.local/share" XDG_STATE_HOME="$H/.local/state" PATH="$H/bin:$PATH"
}
# go NAME SECONDS: runs Trivet with the steps in /tmp/steps-NAME.json until it closes itself (or SECONDS pass)
go() {
  name=$1; secs=$2; shift 2
  HEARTH_TRIVET_SCRIPT=/tmp/steps-$TAG-$name.json timeout "$secs" dbus-run-session -- "$B" "${EXTRA[@]}" "$@" >"/tmp/$TAG-$name.log" 2>&1
  code=$?
  [ $code = 124 ] && echo "::warning title=$TAG $name::still open after ${secs}s: $(grep -E 'script|typing|answer|couldn' "$HOME/.local/share/hearth-trivet/trivet.log" 2>/dev/null | tail -8 | tr '\n' '|' | cut -c1-1500)"
  grep -iE "panicked|error" "/tmp/$TAG-$name.log" | grep -v -i "gst\|libEGL\|MESA\|dri\|atk" | head -4 | while read -r l; do echo "::warning title=$TAG $name log::$l"; done
  return 0
}
shot() { printf '{"wait": %s, "run": ["grim", "%s/%s-%s.png"]}' "$2" "$SH" "$TAG" "$1"; }

# Board 4: first run. Claude signed in, ChatGPT on its sign-in page, Grok not signed in.
home signin
export HEARTH_TRIVET_SITES="{\"claude\": \"$S/claude/\", \"chatgpt\": \"$S/chatgpt/login.html\", \"grok\": \"$S/grok/login.html\"}"
cat > "/tmp/steps-$TAG-signin.json" <<J
[{"at": 4000, "call": "spot", "args": {"id": "chatgpt", "op": "signin"}}, $(shot 4-signin 5000), {"wait": 300, "call": "win", "args": {"op": "close"}}]
J
go signin 60
[ -e "$HOME/.config/nimbus/trivet.json" ] && { echo "::error title=settings::opening Trivet wrote trivet.json"; echo FAIL > "$SH/FAILED"; }

# Boards 6, 1, 2, 7, 5: a job under way (Grok writing slowly), side by side, stacked, the team room with ChatGPT
# stepped into, side by side with the team room, and Settings.
home team
echo "{\"pause\": 3, \"setupDone\": true, \"repo\": \"$HOME/hearth-os\"}" > "$HOME/.config/nimbus/trivet.json"
export HEARTH_TRIVET_SITES="{\"claude\": \"$S/claude/\", \"chatgpt\": \"$S/chatgpt/\", \"grok\": \"$S/grok/?pace=slow\"}"
cat > "/tmp/steps-$TAG-team.json" <<J
[{"at": 2500, "call": "job.start", "args": {"text": "Hearth Truck: add a Stock stereo card. Band, station, volume, presets on Home.", "to": "claude"}},
 {"when": "typing to grok", "wait": 15000, "run": ["grim", "$SH/$TAG-6-side.png"]},
 {"call": "set", "args": {"changes": {"layout": "stacked"}}}, $(shot 1-main 2500),
 {"call": "spot", "args": {"id": "chatgpt", "op": "stepin"}}, {"call": "ui.open", "args": {"page": "team"}}, $(shot 2-team 2500),
 {"call": "set", "args": {"changes": {"layout": "side"}}}, $(shot 7-sideteam 2500),
 {"call": "ui.open", "args": {"page": "settings", "team": false}}, $(shot 5-settings 2500),
 {"wait": 300, "call": "win", "args": {"op": "close"}}]
J
go team 200

# Board 3: a whole job, start to JOB DONE, then its page.
home job
echo "{\"pause\": 3, \"setupDone\": true, \"repo\": \"$HOME/hearth-os\"}" > "$HOME/.config/nimbus/trivet.json"
export HEARTH_TRIVET_SITES="{\"claude\": \"$S/claude/\", \"chatgpt\": \"$S/chatgpt/\", \"grok\": \"$S/grok/\"}"
cat > "/tmp/steps-$TAG-job.json" <<J
[{"at": 2500, "call": "job.start", "args": {"text": "Hearth Truck: add a Stock stereo card. Band, station, volume, presets on Home.", "to": "claude"}},
 {"call": "rules.read", "args": {}},
 {"when": "job 1: done", "wait": 2000, "call": "ui.open", "args": {"page": "jobs", "job": 1}}, $(shot 3-job 5000),
 {"wait": 300, "call": "win", "args": {"op": "close"}}]
J
go job 240
J="$HOME/.local/share/hearth-trivet/jobs.json"
st=$(python3 -c "import json,sys; j=json.load(open(sys.argv[1]))['jobs'][0]; print(j['state'], j['hand_offs'], len((j.get('branch') or {}).get('commits', [])), (j.get('branch') or {}).get('pushed'), ' '.join(sorted(set(j['ais']))))" "$J" 2>/dev/null)
echo "::notice title=$TAG whole job::state hand-offs commits pushed ais: $st"
case "$st" in "done 3 "*" True chatgpt claude grok") ;; *) echo "::error title=$TAG whole job::didn't go round the team to JOB DONE with its code saved and sent: $st | $(tail -12 "$HOME/.local/share/hearth-trivet/trivet.log" | tr '\n' '|' | cut -c1-2500)"; echo FAIL > "$SH/FAILED" ;; esac
br=$(git -C "$HOME/origin.git" for-each-ref --format='%(refname:short)' refs/heads/trivet/ | head -1)
if [ -n "$br" ]; then
  git -C "$HOME/hearth-os" fetch -q "$HOME/origin.git" "$br:origin-copy"
  who=$(git -C "$HOME/hearth-os" log --format='%an|%cn' "feature/hearth-truck..origin-copy" 2>/dev/null | sort -u | tr '\n' ' ')
  msgs=$(git -C "$HOME/hearth-os" log --format='%B' "feature/hearth-truck..origin-copy" | grep -ciE 'co-authored-by|claude-session|generated with')
  files=$(git -C "$HOME/hearth-os" ls-tree -r --name-only origin-copy | grep -c 'hosts/android/truck')
  echo "::notice title=$TAG branch::$br by $who; $files truck files; attribution lines: $msgs"
  { [ "$who" = "Dragongamer9|Dragongamer9 " ] && [ "$msgs" = 0 ] && [ "$files" -ge 2 ]; } || { echo "::error title=$TAG branch::commits not as the checkout's name, or extra lines, or files missing"; echo FAIL > "$SH/FAILED"; }
else
  echo "::error title=$TAG branch::the job's branch never reached the remote"; echo FAIL > "$SH/FAILED"
fi
python3 -c "import json,sys; r=json.load(open(sys.argv[1]))['rules']; print(len(r)); assert len(r)>=3" "$HOME/.config/nimbus/trivet.json" >/dev/null || { echo "::error title=$TAG rules::Read CLAUDE.md again didn't read the rules"; echo FAIL > "$SH/FAILED"; }
pkill sway
INNER
chmod 755 /tmp/inner.sh

runuser -u ci -- /tmp/inner.sh "$ROOT" 1920x1080 desk 1 || fail=1
runuser -u ci -- /tmp/inner.sh "$ROOT" 1920x1080 desk150 1.5 || fail=1
runuser -u ci -- /tmp/inner.sh "$ROOT" 1280x800 hand 1 || fail=1
[ -e "$ROOT/shots/FAILED" ] && fail=1
n=$(ls "$ROOT"/shots/*.png 2>/dev/null | wc -l)
echo "::notice title=pictures::$n pictures: $(ls "$ROOT"/shots/*.png 2>/dev/null | xargs -n1 basename | tr '\n' ' ')"
[ "$n" -ge 18 ] || fail=1
exit $fail

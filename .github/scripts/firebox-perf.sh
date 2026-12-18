#!/bin/bash
# Firebox against stock labwc (red flag 19: Firebox must not be heavier than labwc at rest). Runs inside Hearth OS's
# own image (firebox.yml's pictures job), on the way firebox.yml found to give it a screen ($1: drm:/dev/dri/cardN,
# headless:/dev/dri/cardN or headless), with Mesa's software OpenGL: the drawing is done by the CPU, so the
# compositor's own CPU time is what each frame costs it (a real graphics card does the same work much faster; the
# numbers compare the cases with each other, they aren't a PC's).
#   at rest:  the blur demo standing still for 20 s (a window and a glass panel asking for the blur): CPU %, memory
#   moving:   a bar sweeping behind the glass for 20 s, so every frame is blurred again: CPU ms per frame, frames/s
# Cases: stock labwc; Firebox with blur off; Firebox full blur (70); Firebox light blur (70, the laptops' and
# handhelds' default). Writes /shots/perf.txt (one line each) and /shots/perf.json.
#   firebox-perf.sh <how> → exit 1 when Firebox at rest uses more CPU than labwc (beyond 0.5 points) or than labwc's
#   memory by more than 64 MB
set -u
how="$1"
out=/shots/perf.txt; : > "$out"
tck=$(getconf CLK_TCK)
cpu_ticks() { awk '{print $14 + $15}' "/proc/$1/stat" 2>/dev/null || echo 0; }
rss_kb() { awk '/^VmRSS:/ {print $2}' "/proc/$1/status" 2>/dev/null || echo 0; }

start() {   # $1 = program (firebox|labwc), rest: environment; sets CPID
  pkill -x quickshell; pkill -x firebox; pkill -x labwc; sleep 1; rm -f "$XDG_RUNTIME_DIR"/wayland-*
  unset WLR_DRM_DEVICES WLR_RENDER_DRM_DEVICE WLR_BACKENDS WLR_HEADLESS_OUTPUTS
  case "$how" in
    drm:*) export WLR_BACKENDS=drm WLR_DRM_DEVICES="${how#drm:}" ;;
    headless:*) export WLR_BACKENDS=headless WLR_HEADLESS_OUTPUTS=1 WLR_RENDER_DRM_DEVICE="${how#headless:}" ;;
    *) export WLR_BACKENDS=headless WLR_HEADLESS_OUTPUTS=1 ;;
  esac
  prog="$1"; shift
  if [ "$prog" = firebox ]; then bin=/fb/firebox; else bin=labwc; fi
  env "$@" "$bin" -C /tmp/fbconf >> "/shots/perf-$prog.log" 2>&1 &
  CPID=$!
  for i in $(seq 1 20); do ls "$XDG_RUNTIME_DIR"/wayland-? >/dev/null 2>&1 && break; sleep 1; done
  export WAYLAND_DISPLAY=$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-? 2>/dev/null | head -1)")
  sleep 2
  case "$how" in headless*) wlr-randr --output HEADLESS-1 --custom-mode 1920x1080 >/dev/null 2>&1 ;; esac
  kill -0 "$CPID" 2>/dev/null
}

one() {   # $1 = name, $2 = program, rest: its environment
  name="$1"; prog="$2"; shift 2
  if ! start "$prog" "$@"; then echo "$name: didn't start" >> "$out"; return; fi
  # at rest
  PERF_STILL=1 quickshell -p /perf > "/shots/perf-$name-still.log" 2>&1 &
  sleep 8
  a=$(cpu_ticks "$CPID"); sleep 20; b=$(cpu_ticks "$CPID")
  rest=$(awk -v d=$((b - a)) -v t="$tck" 'BEGIN { printf "%.2f", d / t / 20 * 100 }')
  mem=$(( $(rss_kb "$CPID") / 1024 ))
  pkill -f 'quickshell -p /perf'; sleep 2
  # moving
  quickshell -p /perf > "/shots/perf-$name-moving.log" 2>&1 &
  sleep 6
  f0=$(grep -o 'perf-frames [0-9]*' "/shots/perf-$name-moving.log" | tail -1 | awk '{print $2}')
  a=$(cpu_ticks "$CPID"); sleep 20; b=$(cpu_ticks "$CPID")
  sleep 5   # the next "perf-frames" line
  f1=$(grep -o 'perf-frames [0-9]*' "/shots/perf-$name-moving.log" | tail -1 | awk '{print $2}')
  frames=$(( ${f1:-0} - ${f0:-0} ))
  # frames counted over 25 s (the line comes every 5 s), CPU over 20 s: per second for both
  ms=$(awk -v d=$((b - a)) -v t="$tck" -v f="$frames" 'BEGIN { fps = f / 25; if (fps < 0.1) { print "-"; exit } printf "%.2f", d / t / 20 * 1000 / fps }')
  fps=$(awk -v f="$frames" 'BEGIN { printf "%.1f", f / 25 }')
  pkill -f 'quickshell -p /perf'
  echo "$name: at rest ${rest}% CPU, ${mem} MB; moving ${ms} ms of CPU per frame at ${fps} frames/s" >> "$out"
  echo "{\"name\": \"$name\", \"rest_cpu\": $rest, \"mem_mb\": $mem, \"ms_per_frame\": \"$ms\", \"fps\": $fps}" >> /shots/perf.jsonl
}

: > /shots/perf.jsonl
# Each twice, in an order that gives none of them the runner's quieter or busier minutes (a shared runner's speed
# drifts); each case's better run counts.
one labwc labwc
one firebox-blur-off firebox FIREBOX_BLUR=0
one firebox-full firebox FIREBOX_BLUR=70 FIREBOX_QUALITY=full
one firebox-light firebox FIREBOX_BLUR=70 FIREBOX_QUALITY=light
one firebox-light firebox FIREBOX_BLUR=70 FIREBOX_QUALITY=light
one firebox-full firebox FIREBOX_BLUR=70 FIREBOX_QUALITY=full
one firebox-blur-off firebox FIREBOX_BLUR=0
one labwc labwc
grep -h 'firebox: blur' /shots/perf-firebox.log >> "$out" 2>/dev/null
pkill -x quickshell; pkill -x firebox; pkill -x labwc
python3 - <<'PY' > /shots/perf.json
import json
best = {}
for l in open('/shots/perf.jsonl'):
    if not l.strip():
        continue
    x = json.loads(l)
    b = best.setdefault(x['name'], dict(x))
    b['rest_cpu'] = min(b['rest_cpu'], x['rest_cpu'])
    b['mem_mb'] = min(b['mem_mb'], x['mem_mb'])
    try:
        if float(x['ms_per_frame']) < float(b['ms_per_frame']):
            b['ms_per_frame'], b['fps'] = x['ms_per_frame'], x['fps']
    except ValueError:
        pass
print(json.dumps(list(best.values()), indent=1))
PY
python3 -c "import json; [print('best of two: %(name)s: at rest %(rest_cpu).2f%% CPU, %(mem_mb)d MB; moving %(ms_per_frame)s ms of CPU per frame at %(fps)s frames/s' % x) for x in json.load(open('/shots/perf.json'))]" >> "$out"
cat "$out"
python3 - <<'PY'
import json, sys
d = {x['name']: x for x in json.load(open('/shots/perf.json'))}
bad = []
lab = d.get('labwc')
for n in ('firebox-full', 'firebox-light', 'firebox-blur-off'):
    f = d.get(n)
    if not (lab and f):
        bad.append('%s or labwc did not run' % n)
        continue
    if f['rest_cpu'] > lab['rest_cpu'] + 0.5:
        bad.append('%s at rest: %.2f%% CPU, labwc %.2f%%' % (n, f['rest_cpu'], lab['rest_cpu']))
    if f['mem_mb'] > lab['mem_mb'] + 64:
        bad.append('%s memory: %d MB, labwc %d MB' % (n, f['mem_mb'], lab['mem_mb']))
try:
    if float(d['firebox-light']['ms_per_frame']) > float(d['firebox-full']['ms_per_frame']) * 1.15:
        bad.append('the light blur costs more than the full one')
except (KeyError, ValueError):
    pass
for b in bad:
    print('::error title=Firebox is heavier than labwc::' + b)
sys.exit(1 if bad else 0)
PY

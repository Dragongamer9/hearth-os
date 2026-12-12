#!/bin/bash
# hearth-stream.yml's e2e job, after the end-to-end check: the latency benchmark (hearth-stream-bench; the owner, Dec
# 12, 2026: PC Remote Play "needs to be on par or be better than" Moonlight and Sunshine). The real host on a headless
# desktop (sway) showing a picture that moves every frame (GStreamer's bouncing ball at 60 fps, full screen), and a
# player that times every stage of every frame. Each run twice: with the settings from before (HEARTH_STREAM_TUNING=
# before) and now, without loss and with 2 % of datagrams dropped on purpose. Before/after numbers as annotations.
# CI has no graphics card: the CPU encoder (x264) and decoder (FFmpeg) stand in for NVENC and VA-API, and the network
# is this machine's own loopback, so the numbers are for comparing settings; the device's own Stats show real ones.
set -u
ROOT="$PWD"
chmod +x "$ROOT/bin/hearth-stream-host" "$ROOT/bin/hearth-stream-bench"
cat > /tmp/sway-bench.conf <<CONF
output HEADLESS-1 resolution 1920x1080@60Hz position 0 0 bg #1a4f8b solid_color
default_border none
for_window [app_id="foot"] fullscreen enable
CONF
cat > /tmp/bench-inner.sh <<'INNER'
#!/bin/bash
set -u
ROOT="$1"
export XDG_RUNTIME_DIR=/tmp/xdg-ci HOME=/home/ci WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1
pkill -u ci sway 2>/dev/null; sleep 0.5
rm -f "$XDG_RUNTIME_DIR"/wayland-*
sway -c /tmp/sway-bench.conf >/tmp/sway-bench.log 2>&1 &
for i in $(seq 1 100); do ls "$XDG_RUNTIME_DIR"/wayland-* >/dev/null 2>&1 && break; sleep 0.1; done
export WAYLAND_DISPLAY=$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-* | grep -v lock | head -1)")
# A picture that changes every frame.
gst-launch-1.0 -q videotestsrc is-live=true pattern=ball motion=sweep background-color=0xff1a4f8b ! \
  video/x-raw,width=1920,height=1080,framerate=60/1 ! videoconvert ! waylandsink fullscreen=true sync=false >/tmp/ball.log 2>&1 &
BALL=$!
sleep 2
if ! kill -0 $BALL 2>/dev/null; then
  # No GStreamer window on this headless screen: a terminal full of new text every frame instead.
  foot -e sh -c 'while :; do head -c 9000 /dev/urandom | base64 -w 230; done' >/tmp/foot.log 2>&1 &
  BALL=$!
  sleep 2
  echo "::notice title=bench screen::GStreamer's moving picture didn't start ($(tail -1 /tmp/ball.log | cut -c1-160)); a terminal scrolling new text every frame is streamed instead"
fi
port=47900
for run in "before 0" "now 0" "before 2" "now 2"; do
  set -- $run
  t=$1 loss=$2
  port=$((port + 20))
  HEARTH_STREAM_TUNING=$t "$ROOT/bin/hearth-stream-host" serve --port $port --for ci-bench >/tmp/host-$t-$loss.log 2>&1 &
  HOST=$!
  "$ROOT/bin/hearth-stream-bench" $port 12 --loss "$loss" --label "$t$([ "$loss" = 0 ] || echo " with $loss% loss")" --json "/tmp/bench-$t-$loss.json"
  for i in $(seq 1 50); do kill -0 $HOST 2>/dev/null || break; sleep 0.1; done
  kill $HOST 2>/dev/null
done
# The hosts' own words in one notice (a step keeps only 10 notices: the numbers come first).
echo "::notice title=bench hosts::$(grep -hE "picture:" /tmp/host-*.log | sort -u | tr '\n' '|' | cut -c1-600)"
kill $BALL 2>/dev/null
exit 0
INNER
chmod 755 /tmp/bench-inner.sh
runuser -u ci -- /tmp/bench-inner.sh "$ROOT"
# Before → now, side by side (a warning if now is slower end to end than before by more than 2 ms on the clean run;
# a run that gave no numbers fails).
python3 - <<'PY'
import json, os, sys
def load(t, l):
    p = '/tmp/bench-%s-%s.json' % (t, l)
    return json.load(open(p)) if os.path.exists(p) else None
rc = 0
for l in ('0', '2'):
    b, n = load('before', l), load('now', l)
    if not (b and n):
        print('::error title=bench %s%% loss::a run gave no numbers (before: %s, now: %s)' % (l, bool(b), bool(n))); rc = 1; continue
    keys = [('totalMs', 'end to end'), ('totalP95Ms', 'end to end, p95'), ('captureMs', 'reading the screen'), ('encodeMs', 'encoding'),
            ('sendMs', 'sending'), ('networkMs', 'network'), ('decodeMs', 'decoding'), ('frameGapSpreadMs', 'pacing spread'), ('lostFrames', 'frames lost')]
    parts = ['%s %s → %s' % (w, b[k], n[k]) for k, w in keys]
    print('::notice title=bench before → now (%s%% of datagrams dropped)::%s · decoded %d/%d → %d/%d' % (l, ' · '.join(parts), b['decoded'], b['expected'], n['decoded'], n['expected']))
    if l == "0" and n["totalMs"] > b["totalMs"] + 2:
        print('::warning title=bench::end to end got slower: %s ms before, %s ms now' % (b['totalMs'], n['totalMs']))
sys.exit(rc)
PY

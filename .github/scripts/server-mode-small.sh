#!/usr/bin/env bash
# Server mode's dashboard on small screens and on a TV: pictures, and every word looked at (ServerDash misfits(): past the edge of its card,
# or shortened). With Claude's screen there, whose button stood on the clock (Dec 26, 2026). For desktop-test.yml's Server mode step and on
# its own (server-mode-small.yml); the caller has labwc, quickshell, grim, wlr-randr and wtype.   server-mode-small.sh OUTDIR
set -uo pipefail
out="$1"; mkdir -p "$out"; root="$(cd "$(dirname "$0")/../.." && pwd)"
export XDG_RUNTIME_DIR="$(mktemp -d)" HOME="$(mktemp -d)" QT_QUICK_BACKEND=software NIMBUS_SHARE="$root/hosts/linux" WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 WLR_HEADLESS_OUTPUTS=1
chmod 700 "$XDG_RUNTIME_DIR"; unset WAYLAND_DISPLAY DISPLAY
export HEARTH_SERVER_DASH_FIXTURE="$HOME/dash.json" HEARTH_SERVER_NO_PAD=1 HEARTH_NIMBUS_MODE=/bin/true
QML="$root/hosts/linux/desktop/shell/server-mode.qml"; bad=0
# the fixture, and tiles with the longest words they have on a PC where little is set up (dns_tiles, rules_tile)
python3 - "$root/hosts/linux/test/fixtures/server-dash.json" "$HOME/dash.json" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
off = {'state': 'off', 'chip': 'Off', 'actions': []}
d['tiles'] += [
    {'id': 'cache', 'title': 'Game download cache', 'engine': 'LANCache', 'icon': 'download', 'big': '—', 'unit': 'off until you turn it on', 'sub': 'Steam, Epic, Battle.net and Xbox downloads come from the internet once', **off},
    {'id': 'ads', 'title': 'Ad blocker', 'engine': 'AdGuard Home', 'icon': 'shield', 'state': 'running', 'chip': 'On', 'big': '50 %', 'unit': 'of lookups blocked today', 'sub': '1 ads and trackers stopped', 'rows': [['doubleclick.net', '']], 'actions': []},
    {'id': 'rules', 'title': 'Quiet hours & rules', 'engine': 'Your times and your rules', 'icon': 'moon', 'big': '0', 'unit': 'nothing here is on until you make it', 'sub': '', **off}]
json.dump(d, open(sys.argv[2], 'w'))
PY
HEARTH_SERVER_MODE=1 HEARTH_SERVER_QML="$QML" labwc -C "$root/hosts/linux/desktop/server/labwc" > "$out/labwc.log" 2>&1 &
labwc=$!
for _ in $(seq 30); do ls "$XDG_RUNTIME_DIR"/wayland-? >/dev/null 2>&1 && break; sleep 1; done
export WAYLAND_DISPLAY="$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-? | head -1)")"
for _ in $(seq 40); do [ -e "$XDG_RUNTIME_DIR/hearth-server-dash-up" ] && break; sleep 1; done
sleep 6
[ -e "$XDG_RUNTIME_DIR/hearth-server-dash-up" ] || { echo "::error title=Server mode::the dashboard never said it's up. $(ls "$XDG_RUNTIME_DIR" | tr '\n' ' ') | labwc: $(tail -c 1200 "$out/labwc.log" | tr '\n' '|') | $(cat "$XDG_RUNTIME_DIR/hearth-server-dash-failed" 2>/dev/null | tr '\n' '|') | $(ps -eo args | grep -E 'labwc|quickshell' | grep -v grep | tr '\n' '|')"; }
for s in 1280x800 1280x720 1920x1080; do
  wlr-randr --output HEADLESS-1 --custom-mode $s --pos 0,0; sleep 5
  timeout 15 grim -o HEADLESS-1 "$out/$s.png" || bad=1
  said="$(timeout 20 quickshell ipc -p "$QML" call server misfits 2>&1)"; echo "$s: $said"
  case "$said" in '['*) ;; *) echo "::error title=Server mode at $s::the dashboard doesn't answer: $said · state: $(timeout 20 quickshell ipc -p "$QML" call server state 2>&1 | tail -c 300) · $(grep -a 'ServerDash\|server-mode.qml' "$HOME/.local/share/nimbus/server-dash.log" | tail -c 500 | tr '\n' '|') · $(tail -c 500 "$HOME/.local/share/nimbus/server-dash.log" | tr '\n' '|')"; bad=1; continue ;; esac
  case "$said" in *"past the edge"*) echo "::error title=Server mode at $s::words are cut off: $said"; bad=1 ;; *) echo "::notice title=Server mode at $s::nothing is cut off; shortened with an ellipsis: $said" ;; esac
  # nothing over the clock: the button ends before the line's right side begins
  python3 - "$out/$s.png" "$s" <<'PY' || bad=1
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert('RGB'); w, h = im.size
k = max(0.55, min(w / 1920, h / 1080)); top = int(78 * k)
# the clock's own colour (#fff4df) at the line's right end, where the button used to be
right = im.crop((w - int(36 * k) - int(120 * k), 4, w - int(36 * k), top - 4))
bright = sum(1 for p in right.getdata() if p[0] > 230 and p[1] > 215 and p[2] > 190)
print('the clock: %d bright dots' % bright)
if bright < 40:
    print('::error title=Server mode at %s::the clock can\'t be seen (%d bright dots)' % (sys.argv[2], bright)); sys.exit(1)
PY
done
wlr-randr | grep -q HEARTH-CLAUDE || { echo "::warning title=Server mode, small screens::Claude's screen wasn't there, so its button isn't in the pictures"; }
kill $labwc 2>/dev/null; wait $labwc 2>/dev/null
exit $bad

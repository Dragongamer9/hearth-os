#!/usr/bin/env bash
# Hearth Recovery's screen for Hearth OS from scratch (os/recovery/src/ui/Board.qml) for real on virtual screens, beside its board
# (docs/mockups/move-from-debian/5-recovery.png), and used with keys.   board.sh OUT_DIR     (labwc, Quickshell, grim; scratch-pages.yml)
set -uo pipefail
root="$(cd "$(dirname "$0")/../../../.." && pwd)"; o="$(realpath -m "$1")"; mkdir -p "$o"; bad=0
no() { echo "::error title=Recovery's board::$*"; bad=1; }
export WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 WLR_HEADLESS_OUTPUTS=1 LANG=C.UTF-8 XDG_RUNTIME_DIR=/tmp/xdg HOME=/tmp/home
export HEARTH_RECOVERY_NO_PAD=1 HEARTH_RECOVERY_BIN="$root/hosts/linux/test/recovery-ui/fake-recovery"
mkdir -p "$XDG_RUNTIME_DIR" "$HOME"; chmod 700 "$XDG_RUNTIME_DIR"
pgrep -x labwc >/dev/null || { labwc > "$o/labwc.log" 2>&1 & }
for _ in $(seq 30); do ls "$XDG_RUNTIME_DIR"/wayland-? >/dev/null 2>&1 && break; sleep 1; done
WAYLAND_DISPLAY="$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-? | head -1)")"; export WAYLAND_DISPLAY
ui="$root/os/recovery/src/ui"
ipc() { quickshell ipc -p "$ui" call recovery "$@" 2>/dev/null | tail -1; }
state() { ipc state; }
want() { # WHAT PYTHON (s: the screen's state)
  state | python3 -c "import json,sys; s=json.loads(sys.stdin.read()); sys.exit(0 if ($2) else 1)" || no "$1: $(state | cut -c1-500)"; }
start() { HEARTH_FAKE_CASE="$1" quickshell -p "$ui" > "$o/recovery-$2.log" 2>&1 & qs=$!; for _ in $(seq 40); do state | grep -q '"checks"' && break; sleep 0.5; done; sleep 1.5; }
# something bright (words, icons) where the checks and the tools are, not only the background
seen() { python3 - "$1" <<'PY' || no "$1: a part of the page is empty"
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert('L').resize((1920, 1080)); bad = 0
for what, box in (('what was found', (140, 250, 870, 560)), ('the tools, left', (980, 560, 1390, 900)), ('the tools, right', (1420, 560, 1830, 900))):
    n = sum(1 for p in im.crop(box).getdata() if p > 150)
    print(what, n); bad |= n < 1200
sys.exit(bad)
PY
}
stop() { kill $qs; wait $qs 2>/dev/null; grep -E 'ReferenceError|TypeError|Unable to assign|is not defined|Cannot read|failed to load|is not a type|unavailable|Cannot open' "$o/recovery-$1.log" | sort -u | head -5 | while read -r l; do no "$1: $l"; done; grep -qE 'ReferenceError|TypeError|Unable to assign|is not defined|is not a type|unavailable' "$o/recovery-$1.log" && bad=1; }
for s in "1080 1920x1080 1" "150 1920x1080 1.5" "200 3840x2160 2" "hand 1280x800 1"; do
  read -r n size scale <<<"$s"; wlr-randr --output HEADLESS-1 --custom-mode "$size" --scale "$scale" || no "no screen of $size"; sleep 1
  start scratch "$n"; grim "$o/recovery-$n.png"; [ "$n" = hand ] || seen "$o/recovery-$n.png"
  want "$n: the board is shown, with the fix first" "s['board'] and s['screen'] == 'home' and s['items'][0] == 'Reinstall, keeping my files'"
  if [ "$n" = 1080 ]; then
    want "every tool, in the board's order" "s['items'][1:9] == ['Start the previous version', 'Start in Desktop Mode', \"Reset Game Mode's display settings\", 'Put the system settings back', 'Copy my files off this device', 'Send logs to the developer', 'Wi-Fi', 'Factory reset'] and s['items'][-2:] == ['Restart', 'Power off']"
    ipc key down >/dev/null; ipc key down >/dev/null; ipc key right >/dev/null; sleep 0.6; grim "$o/recovery-tool.png"
    want "the arrows go to the new tool" "s['items'][s['sel']] == 'Put the system settings back'"
    ipc key a >/dev/null; sleep 0.6; grim "$o/recovery-ask.png"; want "it asks first" "s['screen'] == 'confirm' and 'Put the system settings back' in s['title'] and 'A copy is kept' in s['body']"
    ipc key a >/dev/null; for _ in $(seq 20); do state | grep -q '"screen":"done"' && break; sleep 0.5; done; sleep 0.5; grim "$o/recovery-done.png"
    want "then does it and says so" "s['screen'] == 'done' and 'back' in s['title'] and 'stayed' in s['body'] and s['items'][0] == 'Restart now'"
  fi
  stop "$n"
done
wlr-randr --output HEADLESS-1 --custom-mode 1920x1080 --scale 1; sleep 1
start scratch-fine fine; grim "$o/recovery-fine.png"; want "nothing to fix" "s['board'] and s['health']['fix'] is None and s['items'][0] == 'Start the previous version'"; stop fine
start broken debian; grim "$o/recovery-debian.png"; want "Hearth OS on Debian keeps its own screen and words" "not s['board'] and s['healthView'] and 'Put the system settings back' not in s['items']"; stop debian
python3 - "$root/docs/mockups/move-from-debian/5-recovery.png" "$o/recovery-1080.png" "$o/recovery-150.png" "$o/beside-5-recovery.png" <<'P'
import sys
from PIL import Image
a = [Image.open(f).convert('RGB') for f in sys.argv[1:4]]
b = Image.new('RGB', (1920 * 3 + 80, 1080), 'white')
for i, p in enumerate(a):
    b.paste(p.resize((1920, 1080)) if p.size != (1920, 1080) else p, (i * 1960, 0))
b.save(sys.argv[4])
P
exit $bad

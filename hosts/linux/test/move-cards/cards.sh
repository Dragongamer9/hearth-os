#!/usr/bin/env bash
# The move's cards for real on virtual screens, each beside its board (docs/mockups/move-from-debian: 3, 4 and 6), and used with real keys:
# keep it or go back, how far the home server is, and the page for files that can't be opened.   cards.sh OUT_DIR
# (labwc, Quickshell, grim, wtype; scratch-pages.yml)
set -uo pipefail
root="$(cd "$(dirname "$0")/../../../.." && pwd)"; here="$root/hosts/linux/test/move-cards"; o="$(realpath -m "$1")"; mkdir -p "$o"; bad=0
no() { echo "::error title=The move's cards::$*"; bad=1; }
export WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 WLR_HEADLESS_OUTPUTS=1 LANG=C.UTF-8 XDG_RUNTIME_DIR=/tmp/xdg HOME=/tmp/home TZ=America/Chicago
mkdir -p "$XDG_RUNTIME_DIR" "$HOME/.local/share/nimbus" "$HOME/.config/labwc"; chmod 700 "$XDG_RUNTIME_DIR"
echo '{"look": "hearth", "mode": "dark", "defaults": 2}' > "$HOME/.local/share/nimbus/desktop.json"
# (the login screen's own window manager shows its one window over the whole screen)
echo '<labwc_config><windowRules><windowRule title="Hearth: your files*" serverDecoration="no"><action name="ToggleFullscreen"/></windowRule></windowRules></labwc_config>' > "$HOME/.config/labwc/rc.xml"
# (Inter is Hearth's own plain font, as in the system)
mkdir -p "$HOME/.config/fontconfig"; echo '<?xml version="1.0"?><!DOCTYPE fontconfig SYSTEM "fonts.dtd"><fontconfig><match target="pattern"><test name="family"><string>sans-serif</string></test><edit name="family" mode="prepend" binding="strong"><string>Inter</string></edit></match></fontconfig>' > "$HOME/.config/fontconfig/fonts.conf"
pgrep -x labwc >/dev/null || { labwc > "$o/labwc.log" 2>&1 & }
for _ in $(seq 30); do ls "$XDG_RUNTIME_DIR"/wayland-? >/dev/null 2>&1 && break; sleep 1; done
WAYLAND_DISPLAY="$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-? | head -1)")"; export WAYLAND_DISPLAY
s=/tmp/desktop/shell; rm -rf /tmp/desktop; cp -a "$root/hosts/linux/desktop" /tmp/desktop; cp "$here/shell.qml" "$s/shell.qml"
g=/tmp/greet; rm -rf $g; cp -a "$root/os-bases/scratch/session/files-missing" $g; cp "$root/os/system_files/usr/share/hearth/greeter/Theme.qml" $g/
export MOVE_WALL="$root/ui/wallpapers/hearth-peaks.jpg" HEARTH_MISSING_WALL="$root/ui/wallpapers/hearth-peaks.jpg" HEARTH_MOVE_ROOT=/tmp/pc HEARTH_MOVE="$here/fake-move" HEARTH_MOVE_TS="$here/fake-move" FAKE_QR=/tmp/qr.png
python3 -c "from PIL import Image; Image.new('RGB', (200, 200), 'black').save('/tmp/qr.png')"
what=move ui=$s
state() { quickshell ipc -p "$ui" call "$what" state 2>/dev/null | tail -1; }
want() { # WHAT PYTHON (s: the page's own state): waits up to 8 s for it
  for _ in $(seq 16); do state | python3 -c "import json,sys; s=json.loads(sys.stdin.read()); sys.exit(0 if ($2) else 1)" 2>/dev/null && return; sleep 0.5; done; no "$1: $(state | cut -c1-600)"; }
start() { quickshell -p "$ui" > "$o/$1.log" 2>&1 & qs=$!; for _ in $(seq 40); do state | grep -q '{' && break; sleep 0.5; done; sleep 1.5; }
stop() { kill $qs; wait $qs 2>/dev/null; grep -E 'ReferenceError|TypeError|Unable to assign|is not defined|Cannot read|failed to load|is not a type|unavailable|Cannot open|Binding loop|Cannot assign' "$o/$1.log" | sort -u | head -6 | while read -r l; do echo "::error title=$1::$l"; done; ! grep -qE 'ReferenceError|TypeError|Unable to assign|is not defined|failed to load|is not a type|unavailable|Binding loop|Cannot assign' "$o/$1.log" || bad=1; }
screen() { wlr-randr --output HEADLESS-1 --custom-mode "$1" --scale "$2" || no "no screen of $1"; sleep 1; }
pc() { rm -rf /tmp/pc "$XDG_RUNTIME_DIR/hearth-move-asked"; mkdir -p /tmp/pc/data/system; for f in "$@"; do echo '{}' > "/tmp/pc/$f"; done; }
# (one keyboard for all of them, there a moment before the first and after the last: a key pressed just as it comes or goes is lost)
key() { local a=(-s 250); for k in "$@"; do a+=(-k "$k" -s 350); done; wtype "${a[@]}"; sleep 0.3; }
SIZES=("100 1920x1080 1" "150 1920x1080 1.5" "200 3840x2160 2" "1280x800 1280x800 1")

for z in "${SIZES[@]}"; do
  read -r n size scale <<<"$z"; screen "$size" "$scale"
  pc data/system/home.json; start "keep-$n"; want "$n: keep it or go back, with Look around first marked" "s['page'] == 'keep' and s['focus'] == 'Look around first' and s['buttons'] == ['Keep using this one', 'Go back', 'Look around first']"
  want "$n: it fits" "s['ch'] * s['fit'] <= s['h'] and s['fit'] > 0.6"; grim "$o/3-keep-or-go-back-$n.png"; stop "keep-$n"
  pc data/system/server-finish.json; start "finish-$n"; want "$n: the home server's lines, with Sign in marked" "s['page'] == 'finish' and s['focus'] == 'Sign in' and len(s['lines']) == 5 and s['buttons'] == ['Sign in', 'Close']"
  want "$n: they fit" "s['ch'] * s['fit'] <= s['h'] and s['fit'] > 0.6"; grim "$o/6-finish-home-server-$n.png"; stop "finish-$n"
  MOVE_ROWS=1; export MOVE_ROWS; pc data/system/home.json data/system/server-finish.json; quickshell -p "$s" > "$o/rows-$n.log" 2>&1 & qs=$!; sleep 6; grim "$o/settings-rows-$n.png"; stop "rows-$n"; export MOVE_ROWS=0
done

# ---- used with keys
screen 1920x1080 1
pc; start other; sleep 1; want "another PC: nothing comes up" "s['page'] == '' and not s['there']"; [ ! -s /tmp/pc/calls ] || no "another PC: hearth-move was asked ($(head -2 /tmp/pc/calls))"; stop other
pc data/system/home.json data/system/server-finish.json; start used
want "keep or go back comes first" "s['page'] == 'keep'"
key Left Left; want "the arrows go to Keep" "s['focus'] == 'Keep using this one'"; grim "$o/3-focus-keep.png"
key Return; want "kept, and said" "s['page'] == 'kept' and s['focus'] == 'Done' and s['kept']"; grim "$o/3-kept.png"; grep -qx keep /tmp/pc/calls || no "keep wasn't asked for"
key Return; want "then the home server's" "s['page'] == 'finish' and s['focus'] == 'Sign in'"
key Return; want "Sign in shows Tailscale's link and code" "s['link'] and 'Open it here' in s['buttons']"; sleep 1; grim "$o/6-sign-in.png"
touch /tmp/pc/signed-in; want "signed in: the button goes by itself, and Close has the ring" "'Sign in' not in s['buttons'] and not s['link'] and s['focus'] == 'Close'"
touch /tmp/pc/no-internet; want "without internet it says so" "'Podman' in s['lines']"; grim "$o/6-no-internet.png"
rm /tmp/pc/no-internet; touch /tmp/pc/all-here; want "all of it here" "len(s['lines']) == 5 and 'Vaultwarden' in s['lines']"; sleep 1; grim "$o/6-all-here.png"
sleep 4; n=$(wc -l < /tmp/pc/calls); sleep 7; [ "$n" = "$(wc -l < /tmp/pc/calls)" ] || no "it goes on asking when everything is done"
key Escape; want "Esc closes it" "s['page'] == ''"; stop used
start again; sleep 2; want "Mantel starts again: not asked twice" "s['page'] == ''"; stop again
pc data/system/home.json; start later; want "asked" "s['page'] == 'keep'"; key Escape; want "Esc is Look around first" "s['page'] == ''"; quickshell ipc -p "$s" call move show keep; want "asked for again: there again" "s['page'] == 'keep' and s['focus'] == 'Look around first'"; key Escape; want "and away" "s['page'] == ''"; ! grep -qE 'keep|back' /tmp/pc/calls || no "looking around chose something"; stop later
pc data/system/home.json refuse; start refused; want "asked" "s['page'] == 'keep'"; key Left Return; want "going back didn't work: said, and nothing restarts" "\"isn't in the PC's own start-up list\" in s['error'] and len(s['buttons']) == 3"; grim "$o/3-refused.png"; [ ! -e /tmp/pc/restarted ] || no "it restarted anyway"
rm /tmp/pc/refuse; key Return; for _ in $(seq 20); do [ -e /tmp/pc/restarted ] && break; sleep 0.3; done; [ -e /tmp/pc/restarted ] || no "Go back doesn't restart"; grep -qx back /tmp/pc/calls || no "back wasn't asked for"; stop refused

# ---- the page instead of the sign-in
what=missing ui=$g; export HEARTH_MISSING_TEST=/tmp/miss
miss() { rm -rf /tmp/miss; mkdir -p /tmp/miss; echo "Your files can't be opened: $1. Hearth hasn't changed them. Restart this PC to try again, or pick the Hearth from before in its start menu." > /tmp/miss/home-missing; printf '#!/bin/sh\necho "$*" >> /tmp/miss/calls\n%s\n' "${2:-echo result:}" > /tmp/miss/hearth-move; chmod +x /tmp/miss/hearth-move; }
for z in "${SIZES[@]}"; do
  read -r n size scale <<<"$z"; screen "$size" "$scale"
  miss "the part of the drive they're on isn't there"; rm -f "$XDG_RUNTIME_DIR/hearth-greeter-ready"; start "missing-$n"
  want "$n: why, with Restart and try again marked, and it fits" "s['at'] == 0 and s['why'] == \"The part of the drive they're on isn't there\" and s['fits']"
  [ -e "$XDG_RUNTIME_DIR/hearth-greeter-ready" ] || no "$n: it doesn't say that it's on the screen"; grim "$o/4-files-cant-be-opened-$n.png"; stop "missing-$n"
done
screen 1920x1080 1
miss "that part of the drive can only be read, not written"; start m1; key Return; for _ in $(seq 10); do grep -qx reboot /tmp/miss/did 2>/dev/null && break; sleep 0.3; done; grep -qx reboot /tmp/miss/did || no "it doesn't restart"; [ ! -e /tmp/miss/calls ] || no "trying again picked the other Hearth"; stop m1
miss "that part of the drive doesn't open (Input/output error (os error 5))"; start m2; want "in plain words" "s['why'] == \"That part of the drive doesn't open\""; key Right; want "the arrow goes on" "s['at'] == 1"; key Return; for _ in $(seq 10); do grep -qx reboot /tmp/miss/did 2>/dev/null && break; sleep 0.3; done; grep -qx back /tmp/miss/calls && grep -qx reboot /tmp/miss/did || no "the Hearth from before isn't started"; stop m2
miss "that part of the drive doesn't open (5)" "echo \"error: the Hearth from before isn't in the PC's own start-up list\"; exit 1"; start m3; key Right Return; want "it says so when that can't be" "'start-up list' in s['error'] and not s['busy']"; grim "$o/4-refused.png"; [ ! -e /tmp/miss/did ] || no "it restarted anyway"
key Right Return; for _ in $(seq 10); do grep -qx poweroff /tmp/miss/did 2>/dev/null && break; sleep 0.3; done; grep -qx poweroff /tmp/miss/did || no "Turn off doesn't"; stop m3

python3 - "$root/docs/mockups/move-from-debian" "$o" <<'P'
import sys
from PIL import Image
for n in ('3-keep-or-go-back', '4-files-cant-be-opened', '6-finish-home-server'):
    a = [Image.open(f).convert('RGB').resize((1920, 1080)) for f in (f'{sys.argv[1]}/{n}.png', f'{sys.argv[2]}/{n}-100.png', f'{sys.argv[2]}/{n}-150.png')]
    b = Image.new('RGB', (1920 * 3 + 80, 1080), 'white')
    for i, p in enumerate(a):
        b.paste(p, (i * 1960, 0))
    b.save(f'{sys.argv[2]}/beside-{n}.png')
P
exit $bad

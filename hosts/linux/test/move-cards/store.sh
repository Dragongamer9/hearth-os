#!/usr/bin/env bash
# The Hearth Store on a pretend PC with two Hearths: Library says which updates wait until one is chosen, Choose opens the page where that's
# done, and once it's done the line goes by itself. The pretend world is the Store's own (.github/scripts/hearth-apps-rust-shots.d/store-one.sh).
# On a build machine only.   store.sh PROGRAM OUT_DIR
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"; app="$(realpath "$1")"; o="$(realpath -m "$2")"; mkdir -p "$o"; BIN="$(dirname "$app")"
[ -n "${GITHUB_ACTIONS:-}" ] || { echo "only on a build machine"; exit 1; }
export HOME=/tmp/h XDG_RUNTIME_DIR=/tmp/h/run ICED_BACKEND=tiny-skia DISPLAY=:79; unset WAYLAND_DISPLAY; mkdir -p "$XDG_RUNTIME_DIR" "$HOME/.local/share/nimbus" /tmp/bin; chmod 700 "$XDG_RUNTIME_DIR"
echo '{"look": "hearth", "mode": "dark", "defaults": 2}' > "$HOME/.local/share/nimbus/desktop.json"
printf '#!/bin/sh\necho "$*" >> /tmp/settings-calls\n' > /tmp/bin/hearth-settings-app; chmod 755 /tmp/bin/hearth-settings-app; export PATH="/tmp/bin:$PATH"
bad=0 s=1 n=100; no() { echo "::error title=Store::$*"; bad=1; }
reads() { convert "$o/$1.png" -colorspace Gray -resize 200% /tmp/r.png; tesseract /tmp/r.png - 2>/dev/null | tr '\n' ' '; }
says() { local t; t="$(reads "$1")"; grep -qiF -- "$2" <<<"$t" || no "$1 doesn't say \"$2\": $(cut -c1-600 <<<"$t")"; }
hasnt() { local t; t="$(reads "$1")"; ! grep -qiF -- "$2" <<<"$t" || no "$1 says \"$2\""; }
run() { # NAME _ _ COMMAND...: only the pictures this is about
  local name="$1"; case "$name" in *-7-library|*-14-*|*-15-*|*-16-*) ;; *) return 0 ;; esac
  shift 3; WINIT_X11_SCALE_FACTOR=$s "$@" > "$o/$name-$n.log" 2>&1 & local p=$!; sleep 9
  kill -0 $p 2>/dev/null || no "$name at $n % ended: $(tail -3 "$o/$name-$n.log" | tr '\n' ' ')"
  import -window root "$o/$name-$n.png"
  if [ $n = 100 ]; then case "$name" in
    *-7-library) hasnt "$name-$n" "wait with their updates"; hasnt "$name-$n" "may be waiting" ;;
    *-14-*) says "$name-$n" "3 Flatpak apps wait with their updates"; says "$name-$n" "chosen which Hearth to keep"
      # with a controller: two down, one up again, and A is on Choose (every press used to start at the top, so it never came further than the second)
      rm -f /tmp/settings-calls; sudo modprobe uinput; sudo python3 "$ROOT/hosts/linux/test/move-cards/pad.py" 3 down down up a || no "no pretend controller"; sleep 2
      import -window root "$o/$name-pad-$n.png"; grep -qx -- '--page updates' /tmp/settings-calls 2>/dev/null || no "a controller doesn't get to Choose: $(cat /tmp/settings-calls 2>&1)" ;;
    *-16-*) says "$name-$n" "chosen which Hearth to keep" ;;
    *-15-*) # a key is used: a ring around what it's on, the second thing on the page (Up, then Down again)
      xdotool key Up; sleep 1; xdotool key Down; sleep 2; import -window root "$o/$name-ring-$n.png"
      # Enter on it, then the choice is made and the window is in front again
      rm -f /tmp/settings-calls; xdotool key Return; sleep 3; grep -qx -- '--page updates' /tmp/settings-calls 2>/dev/null || no "Choose didn't open Settings' Updates: $(cat /tmp/settings-calls 2>&1)"
      echo '{"beside": true, "first": true, "homes": true, "heldApps": []}' > "$HEARTH_STORE_FIXTURE/hearth-move-status.json"
      xmessage -timeout 3 "another window" & sleep 6; w="$(xdotool search --pid $p 2>/dev/null | tail -1)"; [ -z "$w" ] || xdotool windowactivate "$w" 2>/dev/null; sleep 4
      import -window root "$o/$name-chosen-$n.png"; hasnt "$name-chosen-$n" "wait with their updates"; says "$name-chosen-$n" "Library"
      echo '{"beside": true, "first": false, "homes": true, "heldApps": ["net.lutris.Lutris", "com.usebottles.bottles", "com.obsproject.Studio"]}' > "$HEARTH_STORE_FIXTURE/hearth-move-status.json" ;;
  esac; fi
  kill $p 2>/dev/null; wait $p 2>/dev/null
}
for z in "100 1" "150 1.5"; do read -r n s <<<"$z"
  Xvfb :79 -screen 0 1920x1080x24 -nolisten tcp 2>/dev/null & x=$!; sleep 1; openbox --sm-disable >/dev/null 2>&1 & m=$!; sleep 2
  . "$ROOT/.github/scripts/hearth-apps-rust-shots.d/store-one.sh"
  kill $m $x; wait $m $x 2>/dev/null
done
exit $bad

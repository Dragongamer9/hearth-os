#!/usr/bin/env bash
# Hearth Settings (Rust) on a pretend PC with two Hearths and a home server that moved: its Updates and Home server pages, at 100 % and 150 %.
# On a build machine only (it puts a pretend hearth-move and pkexec in place).   settings.sh PROGRAM OUT_DIR
set -uo pipefail
root="$(cd "$(dirname "$0")/../../../.." && pwd)"; app="$(realpath "$1")"; o="$(realpath -m "$2")"; mkdir -p "$o"
[ -n "${GITHUB_ACTIONS:-}" ] || { echo "only on a build machine"; exit 1; }
sudo mkdir -p /data/system /usr/local/share/nimbus; echo '{}' | sudo tee /data/system/home.json /data/system/server-finish.json >/dev/null; sudo cp -a "$root/hosts/linux/desktop" /usr/local/share/nimbus/
sudo install -m755 "$root/hosts/linux/test/move-cards/fake-move" /bin/hearth-move; printf '#!/bin/sh\nexec "$@"\n' | sudo tee /usr/local/bin/pkexec >/dev/null; sudo chmod 755 /usr/local/bin/pkexec
export HEARTH_MOVE_ROOT=/tmp/pc HOME=/tmp/h XDG_RUNTIME_DIR=/tmp/h/run ICED_BACKEND=tiny-skia DISPLAY=:78 PATH="/usr/local/bin:$PATH"; unset WAYLAND_DISPLAY; mkdir -p /tmp/pc "$XDG_RUNTIME_DIR" "$HOME/.local/share/nimbus"; chmod 700 "$XDG_RUNTIME_DIR"
echo '{"look": "hearth", "mode": "dark", "defaults": 2}' > "$HOME/.local/share/nimbus/desktop.json"; bad=0
for z in "100 1" "150 1.5"; do read -r n s <<<"$z"
  Xvfb :78 -screen 0 1920x1080x24 -nolisten tcp 2>/dev/null & x=$!; sleep 1; openbox --sm-disable >/dev/null 2>&1 & m=$!; sleep 2     # (a window that comes while the window manager does is never shown)
  for page in updates hs-overview; do
    WINIT_X11_SCALE_FACTOR=$s "$app" --page $page --layout a > "$o/settings-$page-$n.log" 2>&1 & p=$!; sleep 9
    kill -0 $p || { echo "::error title=Settings::$page at $n ended: $(tail -3 "$o/settings-$page-$n.log" | tr '\n' ' ')"; bad=1; }; import -window root "$o/settings-rust-$page-$n.png"
    [ "$(convert "$o/settings-rust-$page-$n.png" -format %k info:)" -gt 50 ] || { echo "::error title=Settings::$page at $n: nothing is drawn: $(ps -eo pid,etimes,args --forest | grep -A6 "[h]earth-settings-app" | cut -c1-200 | tr "\n" "|") $(tail -5 "$o/settings-$page-$n.log" | tr "\n" "|")"; bad=1; }
    kill $p; wait $p 2>/dev/null
  done; kill $m $x; wait $m $x 2>/dev/null
done
grep -qx status /tmp/pc/calls && grep -qx 'finish --state' /tmp/pc/calls || { echo "::error title=Settings::hearth-move wasn't asked: $(cat /tmp/pc/calls 2>&1 | head -5)"; bad=1; }
exit $bad

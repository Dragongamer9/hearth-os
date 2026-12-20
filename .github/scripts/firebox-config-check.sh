#!/bin/bash
# Firebox's config check (firebox.yml › config-check), run inside Hearth OS's image with this branch's files at /mantel
# and the Firebox just built at /fb/firebox. The owner's NVIDIA PC (Dec 12, 2026): "firebox ended right after starting
# (code 0)", the last line of its log a deprecation error for <windowSwitcher allWorkspaces=""/> in rc.xml. So:
#   1. Desktop Mode's rc.xml is made the way the session makes it (hearth-system labwc-config), with Hearth's defaults
#      and again with the Windows & desktops settings changed (windows.json), so every writer's output is checked;
#   2. Firebox starts with that exact folder (its autostart left out: only the compositor), is told to read its settings
#      again (SIGHUP, what Mantel's FireboxLink does three seconds after it's up) and must still be running; then it's
#      asked to stop and must say why ("firebox: stopping: ...", red flag 18);
#   3. the same in Firebox's safe mode (FIREBOX_SAFE=1: SceneFX's effects off), which must say so;
#   4. the image's stock labwc (the last resort) reads the same rc.xml.
# Any config error or deprecation in any of them fails the check, with the lines as ::error annotations.
set -u
export XDG_RUNTIME_DIR=/tmp/xdg HOME=/tmp/home LIBGL_ALWAYS_SOFTWARE=1 GBM_ALWAYS_SOFTWARE=1 \
  WLR_RENDERER_ALLOW_SOFTWARE=1 WLR_LIBINPUT_NO_DEVICES=1 LIBSEAT_BACKEND=noop NIMBUS_SHARE=/mantel
mkdir -p "$XDG_RUNTIME_DIR" "$HOME/.config/nimbus" /out && chmod 700 "$XDG_RUNTIME_DIR"
fail=0
bad() { fail=1; echo "::error title=Firebox config check::$*"; }

# Lines about the config: an error from labwc's config or window-switcher code, or any deprecation (Firebox logs those
# as "warning, still read" since this fix; stock labwc as errors).
config_problems() {
  grep -aE '\[ERROR\] \[[^]]*(config|cycle|osd)[^]]*\]|deprecated|warning, still read|[Ii]nvalid (value|OSD|windowSwitcher)|bad windowSwitcher|[Uu]nknown (action|config)' "$1" \
    | grep -v 'LABWC_DEBUG' | head -12
}

make_conf() {   # $1 = name; windows.json (or none) already in place
  rm -rf "$XDG_RUNTIME_DIR/hearth-labwc"
  dir=$(python3 /mantel/desktop/shell/hearth-system labwc-config) || { bad "$1: hearth-system labwc-config failed"; return 1; }
  rm -rf "/tmp/conf-$1" && mkdir -p "/tmp/conf-$1"
  cp -L "$dir"/* "/tmp/conf-$1/" 2>/dev/null
  rm -f "/tmp/conf-$1/autostart"                 # only the compositor: no Mantel, no apps
  : > "/tmp/conf-$1/autostart"
  cp "/tmp/conf-$1/rc.xml" "/out/rc-$1.xml"
  python3 -c 'import sys, xml.etree.ElementTree as E; E.parse(sys.argv[1])' "/tmp/conf-$1/rc.xml" || bad "$1: the generated rc.xml isn't valid XML"
}

ways=""
for c in /dev/dri/card[0-9]; do [ -e "$c" ] && ways="$ways headless:$c drm:$c"; done
ways="$ways headless"
use_way() {
  unset WLR_DRM_DEVICES WLR_RENDER_DRM_DEVICE
  case "$1" in
    drm:*) export WLR_BACKENDS=drm WLR_DRM_DEVICES="${1#drm:}" ;;
    headless:*) export WLR_BACKENDS=headless WLR_HEADLESS_OUTPUTS=1 WLR_RENDER_DRM_DEVICE="${1#headless:}" ;;
    *) export WLR_BACKENDS=headless WLR_HEADLESS_OUTPUTS=1 ;;
  esac
}

# $1 = program, $2 = config folder, $3 = log name, $4 = extra env (FIREBOX_SAFE=1 or empty). 0 when it came up.
start() {
  pkill -x firebox; pkill -x labwc; sleep 1; rm -f "$XDG_RUNTIME_DIR"/wayland-*
  env $4 "$1" -V -C "$2" > "/out/$3.log" 2>&1 &
  pid=$!
  for i in $(seq 1 15); do ls "$XDG_RUNTIME_DIR"/wayland-? >/dev/null 2>&1 && break; kill -0 "$pid" 2>/dev/null || break; sleep 1; done
  sleep 2
  kill -0 "$pid" 2>/dev/null
}

way=""
make_conf defaults || exit 1
for w in $ways; do
  use_way "$w"
  if start /fb/firebox /tmp/conf-defaults probe ""; then way=$w; break; fi
done
pkill -x firebox; sleep 1
[ -n "$way" ] || { bad "Firebox didn't come up on any way this runner has ($ways): $(grep -aE 'ERROR|firebox' /out/probe.log | tail -4 | tr '\n' ' ' | cut -c1-600)"; exit 1; }
echo "::notice title=Firebox config check::runs with $way"
use_way "$way"

check_firebox() {   # $1 = conf name, $2 = log name, $3 = env
  if ! start /fb/firebox "/tmp/conf-$1" "$2" "$3"; then
    bad "$2: Firebox ended right after starting: $(grep -aE 'ERROR' "/out/$2.log" | tail -3 | tr '\n' ' ' | cut -c1-600)"; return
  fi
  kill -HUP "$pid"; sleep 3                              # Mantel's FireboxLink: read your settings again
  kill -0 "$pid" 2>/dev/null || { bad "$2: Firebox stopped when told to read its settings again (SIGHUP): $(tail -3 "/out/$2.log" | tr '\n' ' ' | cut -c1-600)"; return; }
  kill -TERM "$pid"; wait "$pid"; rc=$?
  grep -aq 'firebox: stopping: it was asked to stop (SIGTERM' "/out/$2.log" || bad "$2: Firebox didn't say why it stopped (code $rc)"
  p=$(config_problems "/out/$2.log")
  [ -z "$p" ] || bad "$2: config problems: $(printf '%s' "$p" | tr '\n' '|' | cut -c1-1500)"
}

check_firebox defaults firebox-defaults ""
check_firebox defaults firebox-safe "FIREBOX_SAFE=1"
grep -aq 'firebox: safe mode: effects off' /out/firebox-safe.log || bad "safe mode: Firebox didn't say its effects are off"
# Windows & desktops changed (every writer of rc.xml the session uses)
printf '{"desktops": 2, "followMouse": true, "raiseOnFocus": true, "snapEdges": false, "topMaximize": false, "adaptiveSync": "yes", "allowTearing": true}\n' > "$HOME/.config/nimbus/windows.json"
make_conf changed && check_firebox changed firebox-changed ""

# The last resort: the image's stock labwc reads the same rc.xml without config errors
if command -v labwc >/dev/null 2>&1; then
  if start labwc /tmp/conf-defaults labwc-defaults ""; then kill -TERM "$pid"; wait "$pid"; fi
  p=$(config_problems /out/labwc-defaults.log)
  [ -z "$p" ] || bad "stock labwc ($(labwc --version 2>&1 | head -1)): config problems: $(printf '%s' "$p" | tr '\n' '|' | cut -c1-1500)"
else
  bad "the image has no stock labwc (the last resort)"
fi
[ "$fail" = 0 ] && echo "::notice title=Firebox config check::Firebox (full and safe mode) and stock labwc read Desktop Mode's rc.xml with no config errors or deprecations"
exit "$fail"

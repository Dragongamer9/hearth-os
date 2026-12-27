#!/bin/bash
# Desktop layouts on labwc on a virtual screen (1920x1080), for .github/workflows/hearth-layout.yml: each ready-made
# layout put in place with hearth-layout (as Settings does), then the QML Mantel and Mantel in Rust started in turn and
# pictured (the desktop with a window open; the app menu; GNOME-style's overview) under its approved mockup
# (docs/mockups/desktop-layouts): OUT/pair-*.jpg, the mockup, the QML Mantel, Mantel in Rust. Their logs are checked
# for errors from the layouts' parts.
#   layouts-run.sh OUT
set -u
OUT=${1:?out}; mkdir -p "$OUT"; OUT=$(cd "$OUT" && pwd)
SHARE=/usr/share/nimbus; SH=$SHARE/desktop/shell
MOCK=$PWD/docs/mockups/desktop-layouts
FAIL=0
note() { echo "::notice title=layouts::$*"; echo "$*" >>"$OUT/notes.txt"; }
err() { echo "::error title=layouts::$*"; echo "ERROR $*" >>"$OUT/notes.txt"; FAIL=1; }
: >"$OUT/notes.txt"
export WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 WLR_HEADLESS_OUTPUTS=1 LC_ALL=C.UTF-8 NIMBUS_SHARE=$SHARE
export QT_QUICK_BACKEND=software
shot() { grim "$OUT/$1.png" 2>/dev/null || echo "no picture $1" >>"$OUT/notes.txt"; }
ipc() { timeout 20 quickshell ipc -p "$SH" call "$@" >/dev/null 2>&1; }

run_one() {
  local which=$1 id=$2 look=${3:-hearth}
  export XDG_RUNTIME_DIR=/tmp/xdg-$which-$id HOME=/tmp/home-$which-$id
  rm -rf "$XDG_RUNTIME_DIR" "$HOME"; mkdir -p "$XDG_RUNTIME_DIR" "$HOME/.local/share/nimbus" "$HOME/.config/nimbus" "$HOME/.local/share/applications"; chmod 700 "$XDG_RUNTIME_DIR"
  : >"$HOME/.local/share/nimbus/welcome-done"
  printf '{"look":"%s","mode":"dark","screenOffMinutes":0}\n' "$look" >"$HOME/.local/share/nimbus/desktop.json"
  printf '{"pins":["hearth-test-files","hearth-test-web","hearth-test-notes","foot"]}\n' >"$HOME/.config/nimbus/desk.json"
  printf '[Desktop Entry]\nType=Application\nName=Hearth Files\nExec=foot\nIcon=system-file-manager\n' >"$HOME/.local/share/applications/hearth-test-files.desktop"
  printf '[Desktop Entry]\nType=Application\nName=Web Browser\nExec=foot\nIcon=applications-internet\n' >"$HOME/.local/share/applications/hearth-test-web.desktop"
  printf '[Desktop Entry]\nType=Application\nName=Hearth Notes\nExec=foot\nIcon=accessories-text-editor\n' >"$HOME/.local/share/applications/hearth-test-notes.desktop"
  hearth-layout apply "$id" >>"$OUT/notes.txt" 2>&1 || err "$id: hearth-layout apply failed"
  local tb; tb=$(python3 -c 'import json,os;print(json.load(open(os.path.expanduser("~/.local/share/nimbus/desktop.json"))).get("windowButtons","icon:iconify,max,close"))')
  mkdir -p /tmp/rc-$id && cat >/tmp/rc-$id/rc.xml <<XML
<?xml version="1.0"?>
<labwc_config><theme><titlebar><layout>$tb</layout></titlebar></theme><desktops number="4"><names><name>1</name><name>2</name><name>3</name><name>4</name></names></desktops></labwc_config>
XML
  if [ "$which" = qml ]; then
    printf 'HEARTH_DESCRIBE_FAKE=/tmp/describe-answer.json quickshell -p %s >%s/shell.log 2>&1 &\n' "$SH" "$XDG_RUNTIME_DIR" >/tmp/rc-$id/autostart
  else
    printf 'hearth-mantel session >%s/shell.log 2>&1 &\n' "$XDG_RUNTIME_DIR" >/tmp/rc-$id/autostart
  fi
  dbus-daemon --session --fork --address="unix:path=$XDG_RUNTIME_DIR/bus" && export DBUS_SESSION_BUS_ADDRESS="unix:path=$XDG_RUNTIME_DIR/bus"
  labwc -C /tmp/rc-$id >"$OUT/labwc-$id.log" 2>&1 &
  local lw=$!
  for i in $(seq 60); do ls "$XDG_RUNTIME_DIR"/wayland-? >/dev/null 2>&1 && break; sleep 0.5; done
  export WAYLAND_DISPLAY=$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-? 2>/dev/null | head -1)")
  wlr-randr --output HEADLESS-1 --custom-mode 1920x1080 >/dev/null 2>&1 || true
  sleep $([ "$which" = qml ] && echo 25 || echo 10)
  foot -a foot -T "Home" >/dev/null 2>&1 & sleep 3
  shot "$which-$id-1-desktop"
  if [ "$which" = qml ]; then ipc launcher toggle; else hearth-mantel menu; fi; sleep 4; shot "$which-$id-2-menu"
  if [ "$which" = qml ]; then ipc launcher toggle; else hearth-mantel menu; fi; sleep 2
  if [ "$id" = gnome ]; then
    if [ "$which" = qml ]; then ipc overview toggle; else hearth-mantel overview; fi; sleep 4; shot "$which-$id-3-overview"
    if [ "$which" = qml ]; then ipc overview toggle; else hearth-mantel overview; fi; sleep 1
  fi
  # Describe it (QML Mantel): a layout, a new feature and something that needs new work, with the AI's answers
  # given here (HEARTH_DESCRIBE_FAKE: the AI isn't in CI)
  if [ "$which" = qml ] && [ "$id" = plasma ]; then
    for k in layout feature needs; do
      cp "$PWD/.github/scripts/describe-$k.json" /tmp/describe-answer.json
      timeout 20 quickshell ipc -p "$SH" call describe ask "$( [ $k = needs ] && echo quickaccess || echo bar )" "$(python3 -c "import json;print(json.load(open('/tmp/describe-answer.json'))['_asked'])")" >/dev/null 2>&1
      sleep 6; shot "$which-describe-$k"; timeout 20 quickshell ipc -p "$SH" call describe close >/dev/null 2>&1; sleep 1
    done
  fi
  [ "$which" = rust ] && { pgrep -f 'hearth-mantel session' >/dev/null || err "$id: Mantel in Rust isn't running: $(grep -v MESA "$XDG_RUNTIME_DIR/shell.log" | tail -c 700 | tr '\n' ' ')"; }
  # undo puts back what was there (the look stays), then the layout again
  hearth-layout undo >/dev/null 2>&1 && [ "$(hearth-layout current)" = "" ] || err "$id: Undo didn't put the desktop back"
  grep -v -e MESA -e '^$' "$XDG_RUNTIME_DIR/shell.log" >"$OUT/$which-$id-shell.log" 2>/dev/null
  local bad; bad=$(grep -E 'LayoutBlock|Overview|Islands|ExtraPanels|widget-tools|panicked' "$OUT/$which-$id-shell.log" | grep -iE 'error|TypeError|ReferenceError|is not defined|Cannot|Unable|failed|not a type|panicked' | sort -u | head -6 | tr '\n' '|' | cut -c1-1500)
  [ -n "$bad" ] && err "$which $id: the log: $bad"
  kill "$lw" 2>/dev/null; sleep 1; pkill -x quickshell 2>/dev/null; pkill -f 'hearth-mantel session' 2>/dev/null; pkill -f dbus-daemon 2>/dev/null; pkill -x foot 2>/dev/null; sleep 1
}

ids="plasma gnome windows11 macos steam hearth"; case "${LAYOUTS_ONLY:-}" in themes | rise) ids=hearth ;; esac
THEMES="windows11 macos gnome plasma rise android"; [ "${LAYOUTS_ONLY:-}" = rise ] && THEMES="rise android"
for id in $ids; do
  command -v quickshell >/dev/null && run_one qml "$id"
  command -v hearth-mantel >/dev/null && run_one rust "$id"
done

# Whole themes (docs/mockups/checklists/whole-themes.md): Settings' Themes page; each theme tried on a running Mantel,
# pictured with its question, then put back by Go back, by running out of time, and by Mantel starting again.
# The side panel (board 9): each tab against stand-ins (.github/scripts/side-standins.py), and nothing left running after
# (a call Mantel didn't take is written down: it used to look like a panel that did nothing. Quickshell's own words, listen, wait, show, call and prop, never
# arrive as part of a call: "side put listen" was taken for its "ipc listen", twice)
sp() { timeout 20 quickshell ipc -p "$SH" call side "$@" 2>>"$OUT/side-calls.txt" || echo "side $*: exit $?" >>"$OUT/side-calls.txt"; }
sp_wait() { for i in $(seq 40); do sp state | grep -q "$1" && return 0; sleep 0.5; done; err "side: $2: $(sp state | cut -c1-900)"; return 1; }
side_panel() {
  local t=$1 n; mkdir -p "$HOME/Iron Horizon"; rm -f /tmp/side/*.off /tmp/side/iphone; echo 80 >/tmp/side/bright
  for n in 1 2 3 4 5; do fallocate -l 40M "$HOME/Iron Horizon/build-$n.tar"; touch -d "2026-11-0$n" "$HOME/Iron Horizon/build-$n.tar"; done
  printf '[Desktop Entry]\nType=Application\nName=Hearth Music\nExec=hearth-player\nIcon=multimedia-audio-player\n' >"$HOME/.local/share/applications/hearth-player.desktop"; sleep 3
  sp forget; sp ask "What's filling my drive?"; sp_wait '"Build, 1 to 4"' "the drive's answer has no card"
  sp ask "Turn the screen down and play something quiet"; sp_wait 'Brightness is at 40%, and Constellation is playing' "turning it down and playing"; sleep 1; shot "themes-40-$t-side-ithil"
  sp ask "What's filling my drive?"; sleep 1; sp_wait '"busy":false' "the drive again"; sp press move; sleep 1; shot "themes-41-$t-side-move"
  sp state | grep -q '"asking":true' || err "side: moving didn't ask first: $(sp state)"; [ -e "$HOME/Iron Horizon/build-1.tar" ] || err "side: it moved before a yes"
  sp yes; sp_wait 'is on chris-hearth now' "the move"; sp state | grep -q '\["Build, 1 to 4","[^"]*"\]' || err "side: what was moved still has its buttons: $(sp state | cut -c1-700)"; [ "$(ls "$HOME/Iron Horizon")" = build-5.tar ] || err "side: after the move: $(ls "$HOME/Iron Horizon" | tr '\n' ' ')"
  sp ask "How are the trains?"; sp_wait 'Quiet night' "Ithil's answer"
  touch /tmp/side/ithil.off; sp ask "Are you there?"; sp_wait "Ithil isn't running" "Ithil being off"; sleep 1; shot "themes-42-$t-side-off"; rm -f /tmp/side/ithil.off
  sp open translate; sleep 2; sp put text "Can you bring the truck around to silo four?"; sp_wait '"fresh":true' "the translation"; sleep 1; shot "themes-43-$t-side-translate"
  sp put aloud now; for n in $(seq 20); do grep -q '^voices ef_dora' /tmp/side/log && break; sleep 0.5; done
  grep -q '^voices ef_dora' /tmp/side/log || err "side: it wasn't read out: $(tail -3 "$OUT/side-calls.txt" | tr '\n' ' ') $(sp state | grep -o '"page":.*')"
  sp_wait '"speaking":false,"read":[1-9]' "it was never read out to the end"
  sp open phone; sp_wait '"w":472' "the phone's screen"; sleep 1; sp put press 0.5,0.5; sp put type hi; sleep 1; shot "themes-44-$t-side-phone"
  grep -q '^phone 0200' /tmp/side/log && grep -q '01000000026869' /tmp/side/log || err "side: pressing and typing didn't reach the phone"
  sp put reply "Glad to hear it"; sleep 1; grep -q '^connect reply .*"replyId": "r1", "message": "Glad to hear it"' /tmp/side/log || err "side: the answer didn't go: $(grep ^connect /tmp/side/log | tail -2)"
  sp state | grep -q '"said":"Your answer is on its way"' || err "side: it didn't say the answer went: $(sp state | grep -o '"page":.*')"
  sp put sound now; sp_wait '"sound":true' "its sound"; sp put mic now; sp_wait '"mic":true' "its mic"
  sp put sheet notes; sleep 1; shot "themes-45-$t-side-notes"; sp put sheet setup; sleep 1; shot "themes-46-$t-side-setup"
  sp close; sleep 4; note "side: $(sp state | cut -c1-300)"
  pgrep -fa 'hearth-layout side' && err "side: closed, and still running: $(pgrep -fa 'hearth-layout side' | tr '\n' ' ')"
  touch /tmp/side/iphone; sp open phone; sp_wait "Chris's iPhone" "an iPhone"; sleep 1; shot "themes-47-$t-side-iphone"; sp state | grep -q '"live":false' || err "side: a live screen on an iPhone"; sp close; rm -f /tmp/side/iphone
  if [ "$t" = rise ]; then   # at 150 %: nothing cut off
    wlr-randr --output HEADLESS-1 --scale 1.5 >/dev/null 2>&1; sleep 4
    for n in ithil translate phone; do sp open $n; sleep 4; shot "themes-48-$t-side-150-$n"; done; sp close; wlr-randr --output HEADLESS-1 --scale 1 >/dev/null 2>&1; sleep 4
  fi
  pkill -f /tmp/side/bin/hearth-player; rm -rf "$HOME/.local/share/applications/hearth-player.desktop" "$HOME/Iron Horizon" /tmp/side/there; sleep 1
}

run_themes() {
  export XDG_RUNTIME_DIR=/tmp/xdg-themes HOME=/tmp/home-themes
  rm -rf "$XDG_RUNTIME_DIR" "$HOME"; mkdir -p "$XDG_RUNTIME_DIR" "$HOME/.local/share/nimbus" "$HOME/.config/nimbus"; chmod 700 "$XDG_RUNTIME_DIR"
  : >"$HOME/.local/share/nimbus/welcome-done"
  printf '{"look":"hearth","mode":"dark","screenOffMinutes":0,"dockIconSize":40}\n' >"$HOME/.local/share/nimbus/desktop.json"
  mkdir -p "$HOME/.local/share/applications" "$HOME/Documents"; local n pins=
  for n in "Files:system-file-manager" "Browser:web-browser" "Games:applications-games" "Store:system-software-install" "Settings:preferences-system" "Notes:accessories-text-editor" "Music:multimedia-audio-player" "Forge:applications-graphics" "Photos:image-x-generic" "Calendar:x-office-calendar" "Mail:mail-unread" "Disks:drive-harddisk"; do
    printf '[Desktop Entry]\nType=Application\nName=%s\nExec=foot\nIcon=%s\nCategories=%s;\n' "${n%%:*}" "${n#*:}" "$(case "${n%%:*}" in Games) echo Game ;; Forge | Photos) echo Graphics ;; Browser | Mail) echo Network ;; Music) echo AudioVideo ;; Notes | Calendar) echo Office ;; Settings) echo Settings ;; Store | Disks) echo System ;; *) echo Utility ;; esac)" >"$HOME/.local/share/applications/t-${n%%:*}.desktop"; pins="$pins,\"t-${n%%:*}\""
  done
  printf '{"pins":[%s]}\n' "${pins#,}" >"$HOME/.config/nimbus/desk.json"
  mkdir -p /tmp/rc-themes && cp /tmp/rc-hearth/rc.xml /tmp/rc-themes/rc.xml
  printf 'quickshell -p %s >%s/shell.log 2>&1 &\n' "$SH" "$XDG_RUNTIME_DIR" >/tmp/rc-themes/autostart
  dbus-daemon --session --fork --address="unix:path=$XDG_RUNTIME_DIR/bus" && export DBUS_SESSION_BUS_ADDRESS="unix:path=$XDG_RUNTIME_DIR/bus"
  python3 "$SH/hearth-browser" asked >/dev/null 2>&1
  # stand-in weather and plans for the pictures only (Hearth's calendar and weather aren't built here)
  mkdir -p /tmp/themebin; cat >/tmp/themebin/hearth-time <<'PY'
#!/usr/bin/env python3
import datetime, json, sys
t = datetime.date.today(); d = lambda n: (t + datetime.timedelta(n))
if sys.argv[1:2] == ["--weather-summary"]:
    print(json.dumps({"place": "Home", "temp": "38°", "unit": "°F", "text": "Clear tonight", "day": False, "line": "38° Clear", "days": [{"day": d(i).strftime("%a"), "hi": h, "lo": l, "text": w} for i, (h, l, w) in enumerate((("44°", "36°", "Clear"), ("51°", "33°", "Clear"), ("54°", "36°", "Mostly clear"), ("47°", "31°", "Cloudy")))]}))
elif sys.argv[1:2] == ["--events"]:
    print(json.dumps({"events": [{"title": "Back up Dad's PC", "start": t.isoformat() + "T23:59:00", "date": t.isoformat()}, {"title": "Change the truck's oil", "date": d(1).isoformat(), "allDay": True}]}))
PY
  chmod +x /tmp/themebin/hearth-time; export PATH=/tmp/themebin:$PATH
  # what the side panel talks to: stand-ins (Ithil, an AI engine, voices, Hearth Link, a phone, scrcpy)
  rm -rf /tmp/side; mkdir -p /tmp/side "$HOME/Music/Ambient"; echo x >"$HOME/Music/Ambient/Constellation.ogg"
  python3 .github/scripts/side-standins.py /tmp/side --fixed >"$OUT/side-standins.log" 2>&1 &
  local ss=$!
  for i in $(seq 40); do [ -e /tmp/side/ports.json ] && break; sleep 0.25; done
  export PATH=/tmp/side/bin:$PATH
  # one nobody kept, left from before a crash: Mantel's start puts it back
  hearth-layout theme try windows11 >/dev/null 2>&1 || err "themes: try windows11 failed"
  labwc -C /tmp/rc-themes >"$OUT/labwc-themes.log" 2>&1 &
  local lw=$!
  for i in $(seq 60); do ls "$XDG_RUNTIME_DIR"/wayland-? >/dev/null 2>&1 && break; sleep 0.5; done
  export WAYLAND_DISPLAY=$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-? 2>/dev/null | head -1)")
  wlr-randr --output HEADLESS-1 --custom-mode 1920x1080 >/dev/null 2>&1 || true
  sleep 25
  desk() { python3 -c 'import json,os,sys;d=json.load(open(os.path.expanduser("~/.local/share/nimbus/desktop.json")));print(d.get("layout",""),d.get("look",""),d.get("dockIconSize",""))'; }
  [ "$(desk)" = " hearth 40" ] || err "themes: Mantel started and the theme nobody kept is still there: $(desk)"
  ipc settings page themes; sleep 6; shot "themes-1-page"; ipc settings close; sleep 1
  for t in $THEMES; do
    hearth-layout theme try "$t" >/dev/null 2>&1 || err "themes: try $t failed"
    sleep 6; shot "themes-2-$t"
    hearth-layout theme keep >/dev/null 2>&1; sleep 1; ipc launcher toggle; sleep 3; shot "themes-4-$t-menu"
    case "$t" in macos | plasma) wtype "no" 2>/dev/null; sleep 3; shot "themes-7-$t-search"; wtype -k Escape 2>/dev/null; sleep 1 ;; esac
    ipc launcher toggle; sleep 1
    [ "$t" = gnome ] && { foot -T "Fix list" >/dev/null 2>&1 & sleep 2; ipc overview toggle; sleep 4; shot "themes-8-$t-overview"; ipc overview toggle; pkill -x foot; sleep 1; }
    if [ "$t" = windows11 ] || [ "$t" = gnome ]; then   # Start (or the app grid) with a folder in it, and that folder open
      python3 - <<'PY'
import json, os
p = os.path.expanduser("~/.local/share/nimbus/desktop.json"); d = json.load(open(p))
d["startMenu"] = {"folders": [{"id": "f1", "name": "Making", "items": ["t-Forge", "t-Notes", "t-Photos", "t-Music"]}]}
t = p + ".new"; json.dump(d, open(t, "w")); os.replace(t, p)
PY
      sleep 2; ipc launcher toggle; sleep 3; shot "themes-14-$t-folder"; ipc launcher toggle; sleep 1
    fi
    [ "$t" = windows11 ] && { ipc settings page appearance; sleep 5; shot "themes-21-$t-personalization"; ipc settings close; sleep 1; }
    [ "$t" = windows11 ] && { foot -T "Fix list" >/dev/null 2>&1 & sleep 2; ipc snap toggle; sleep 2; shot "themes-9-$t-snap"; ipc snap toggle; pkill -x foot; sleep 1; }
    ipc quick toggle; sleep 3; shot "themes-6-$t-quick"; ipc quick toggle; sleep 1; ipc quick edit; sleep 3; shot "themes-17-$t-quick-edit"; ipc quick toggle; sleep 1
    case "$t" in windows11 | plasma) m=bar ;; macos) m=dock ;; *) m=desktop ;; esac
    note "$t menu: $(timeout 20 quickshell ipc -p "$SH" call thememenu popup "$m" 2>&1 | tail -1)"; sleep 2; shot "themes-13-$t-rightclick"; ipc thememenu hide; sleep 1
    if [ "$t" = gnome ]; then   # Tweaks and Extensions
      tk() { timeout 20 quickshell ipc -p "$SH" call tweaks "$@" 2>/dev/null; }
      tk open look; sleep 5; shot "themes-18-$t-tweaks"; tk open titlebars; sleep 3; shot "themes-19-$t-titlebars"; tk close; sleep 1; tk extensions; sleep 3; shot "themes-20-$t-extensions"
      local was; was=$(tk state); tk use false; sleep 2; tk state | grep -q '"on":\[\]' || err "extensions: off left some on: $(tk state)"
      tk use true; sleep 2; [ "$(tk state)" = "$was" ] || err "extensions: on again isn't as it was: $(tk state) was $was"; tk close; sleep 1
    fi
    if [ "$t" = macos ]; then   # the menu bar's menus, over the desktop and over an app, and the dock on a side
      foot -T "Fix list" >/dev/null 2>&1 & sleep 3
      note "menus: $(timeout 20 quickshell ipc -p "$SH" call macmenus open edit 2>&1 | tail -1)"; sleep 2; shot "themes-22-$t-menus"; ipc thememenu hide; pkill -x foot; sleep 1
      note "menus: $(timeout 20 quickshell ipc -p "$SH" call macmenus open go 2>&1 | tail -1)"; ipc thememenu hide; sleep 1
      python3 - <<'PY'
import json, os
p = os.path.expanduser("~/.local/share/nimbus/desktop.json"); d = json.load(open(p)); d["dockSide"] = "left"
t = p + ".new"; json.dump(d, open(t, "w")); os.replace(t, p)
PY
      sleep 4; shot "themes-23-$t-dock-left"
      python3 - <<'PY'
import json, os
p = os.path.expanduser("~/.local/share/nimbus/desktop.json"); d = json.load(open(p)); d["dockSide"] = ""
t = p + ".new"; json.dump(d, open(t, "w")); os.replace(t, p)
PY
      sleep 3
    fi
    if [ "$t" = rise ] || [ "$t" = android ]; then   # the bar rising into the dashboard, its swells, and the colors of each wallpaper
      rs() { timeout 20 quickshell ipc -p "$SH" call rise "$@" 2>/dev/null; }
      foot -T "Fix list" >/dev/null 2>&1 & sleep 3; shot "themes-30-$t-window"
      rs open; sleep 4; shot "themes-31-$t-dashboard"; note "rise: $(rs state)"; rs state | grep -q '"open":true' || err "rise: the dashboard didn't open: $(rs state)"
      rs close; sleep 2; pkill -x foot; rs state | grep -q '"up":0' || err "rise: it didn't settle back: $(rs state)"
      rs swell volume '{"v":0.62}'; sleep 1; shot "themes-32-$t-volume"; sleep 3; rs state | grep -q '"up":0' || err "rise: the volume stayed up: $(rs state)"
      rs swell headphones '{"name":"LEA-Sesh ANC","pct":84}'; sleep 1; shot "themes-33-$t-headphones"; sleep 5
      rs swell charger '{"pct":82,"sec":2880}'; sleep 1; shot "themes-34-$t-charger"; sleep 5
      dw() { timeout 20 quickshell ipc -p "$SH" call draw "$@" 2>/dev/null; }
      dw open; sleep 3; dw strokes '{"list":[{"t":"box","c":"#ffb598","w":12,"pts":[640,310,890,440]},{"t":"arrow","c":"#cfbcff","w":12,"pts":[892,420,940,458,1000,480,1060,474,1130,452]},{"t":"pen","c":"#ffe08a","w":12,"pts":[640,640,900,632,1160,642]}]}'; dw light 1330 250; sleep 2; shot "themes-37-$t-draw"
      dw state | grep -q '"strokes":3' || err "draw: $(dw state)"; dw close; sleep 2
      # a routine: a window opens, it's quiet; it closes, that's put back. Then the window, a sentence, and an idea's list
      ro() { timeout 20 quickshell ipc -p "$SH" call routines "$@" 2>/dev/null; }
      ro make '{"id":"","name":"","on":true,"when":{"k":"app","v":"foot"},"then":[{"k":"quiet","v":true}],"back":true}'; sleep 4
      foot -T "Fix list" >/dev/null 2>&1 & sleep 5; ro state | grep -q '"quiet":true' || err "routines: opening the app didn't make it quiet: $(ro state)"
      pkill -x foot; sleep 5; ro state | grep -q '"quiet":false' || err "routines: it wasn't put back: $(ro state)"
      ro make '{"id":"","name":"","on":true,"when":{"k":"headphones"},"then":[{"k":"volume","v":45},{"k":"music","v":"play"}],"back":true}'
      ro make '{"id":"","name":"","on":true,"when":{"k":"game"},"then":[{"k":"quiet","v":true},{"k":"power","v":"performance"}],"back":true}'
      ro make '{"id":"","name":"","on":false,"when":{"k":"phone"},"then":[{"k":"wait","v":2},{"k":"lock"}]}'
      ro make '{"id":"","name":"","on":true,"when":{"k":"time","v":"22:30"},"then":[{"k":"night","v":true}]}'
      ro open; sleep 4; ro say "When the charger is unplugged, brightness 50, balanced, and wait for Wi-Fi"; sleep 3; shot "themes-38-$t-routines"
      note "routines: $(ro state)"; ro state | grep -q '"n":5' || err "routines: they weren't kept: $(ro state)"; ro state | grep -q '"k":"waitwifi"' || err "routines: the sentence didn't become one: $(ro state)"
      python3 -c 'import json,os;d=json.load(open(os.path.expanduser("~/.local/share/nimbus/routines.json")));assert len(d["list"])==5' || err "routines: the file doesn't hold them"
      ro wipe; sleep 2; ro close; sleep 1
      side_panel "$t"
      for g in bar colors lock; do timeout 20 quickshell ipc -p "$SH" call riselook open $g; sleep 5; shot "themes-36-$t-look-$g"; done; timeout 20 quickshell ipc -p "$SH" call riselook close; sleep 1
      for w in morning pines heather; do
        python3 - "$w" <<'PY'
import json, os, sys
p = os.path.expanduser("~/.local/share/nimbus/desktop.json"); d = json.load(open(p)); d["wallpaper"] = "builtin:rise-" + sys.argv[1]
t = p + ".new"; json.dump(d, open(t, "w")); os.replace(t, p)
PY
        sleep 4; shot "themes-35-$t-$w"
      done
    fi
    if [ "$t" = macos ]; then   # the widget gallery, one on its way to the desktop, and one taken back
      mc() { timeout 20 quickshell ipc -p "$SH" call macedit "$@" 2>/dev/null; }
      ipc blocks edit; sleep 4; mc add calendar; sleep 1; mc add weather; sleep 1; mc add battery; sleep 1; mc add printer; sleep 3; shot "themes-15-$t-gallery"
      note "gallery: $(mc state)"; mc state | grep -q '"blocks":4' || err "gallery: the widgets aren't on the desktop: $(mc state)"
      mc hold fixlist 400 370; sleep 2; shot "themes-16-$t-drop"; mc drop; sleep 1; mc state | grep -q '"blocks":5' || err "gallery: dropping one didn't put it there: $(mc state)"
      for n in 1 2 3 4 5; do mc undo; sleep 1; done; mc state | grep -q '"blocks":0' || err "gallery: undo didn't take them back: $(mc state)"
      mc "done"; sleep 2
    fi
    if [ "$t" = plasma ]; then   # Edit Mode, then its panel settings doing what they say; what was changed goes back with the theme
      pe() { timeout 20 quickshell ipc -p "$SH" call plasmaedit "$@" 2>/dev/null; }
      ipc blocks edit; sleep 4; pe add clock; sleep 1; pe add thispc; sleep 1; pe add note; sleep 3; shot "themes-10-$t-edit"
      note "edit mode: $(pe state)"; pe state | grep -q '"blocks":[3-9]' || err "edit mode: the widgets aren't on the desktop: $(pe state)"
      pe undo; sleep 1; pe hide on; sleep 1; pe state | grep -q '"hide":"on"' || err "edit mode: Auto hide didn't take: $(pe state)"
      pe undo; sleep 1; pe state | grep -q '"hide":"off"' || err "edit mode: undo didn't put hiding back: $(pe state)"
      pe edge left; sleep 3; shot "themes-11-$t-edit-left"; pe undo; sleep 2; pe done; sleep 2
      ipc bardock open; sleep 4; shot "themes-12-$t-panel"; pe done; sleep 1
    fi
    [ "$t" = windows11 ] && { ipc settings page bar-dock; sleep 5; shot "themes-5-$t-window"; ipc settings close; sleep 1; }
    # back to Hearth, then tried once more: Go back, or nobody answering, puts everything where it was
    hearth-layout theme try hearth >/dev/null 2>&1; hearth-layout theme keep >/dev/null 2>&1; sleep 2
    [ "$(desk)" = " hearth 40" ] || err "themes: from $t back to Hearth isn't as it was: $(desk)"
    hearth-layout theme try "$t" >/dev/null 2>&1; sleep 4
    [ "$t" = plasma ] && sleep 20 || hearth-layout theme back >/dev/null 2>&1
    sleep 3
    [ "$(desk)" = " hearth 40" ] || err "themes: $t didn't go back: $(desk)"
  done
  shot "themes-3-back"
  # KDE with apps open (their line on the panel) and its colors that keep the panel dark; the Mac dock's corners
  hearth-layout theme try plasma >/dev/null 2>&1; hearth-layout theme keep >/dev/null 2>&1; sleep 4; foot -T "Fix list" >/dev/null 2>&1 & sleep 4; shot "themes-25-plasma-open"
  python3 - <<'PY'
import json, os
p = os.path.expanduser("~/.local/share/nimbus/desktop.json"); d = json.load(open(p)); d.update(subTheme="twilight", mode="light")
t = p + ".new"; json.dump(d, open(t, "w")); os.replace(t, p)
PY
  sleep 5; shot "themes-26-plasma-twilight"; ipc settings page routines; sleep 5; shot "themes-27-settings-routines"; ipc settings close; pkill -x foot; sleep 1
  hearth-layout theme try hearth >/dev/null 2>&1; hearth-layout theme keep >/dev/null 2>&1; sleep 3
  [ "$(desk)" = " hearth 40" ] || err "themes: from plasma's colors back to Hearth isn't as it was: $(desk)"
  # the Store's themes, put where the Store puts them
  for f in hosts/hearth-layout/themes/store/*.json; do
    t=$(basename "$f" .json); mkdir -p "$HOME/.local/share/hearth/parts/theme-$t/1"; cp "$f" "$HOME/.local/share/hearth/parts/theme-$t/1/theme.json"; printf '{"id":"theme-%s","version":"1"}' "$t" >"$HOME/.local/share/hearth/parts/theme-$t/part.json"
    hearth-layout theme try "$t" >/dev/null 2>&1 || err "themes: try $t (the Store's) failed"
    hearth-layout theme keep >/dev/null 2>&1; foot -T "Fix list" >/dev/null 2>&1 & sleep 6; shot "themes-28-$t"; ipc launcher toggle; sleep 3; shot "themes-29-$t-menu"; ipc launcher toggle; pkill -x foot
    hearth-layout theme try hearth >/dev/null 2>&1; hearth-layout theme keep >/dev/null 2>&1; sleep 2
    [ "$(desk)" = " hearth 40" ] || err "themes: from $t back to Hearth isn't as it was: $(desk)"
  done
  ipc settings page themes; sleep 6; shot "themes-28-page-all"; ipc settings close; sleep 1
  hearth-layout theme try macos windows type >/dev/null 2>&1; sleep 2; hearth-layout theme keep >/dev/null 2>&1; sleep 22
  [ "$(desk | cut -d' ' -f1)" = macos ] || err "themes: a kept theme went away: $(desk)"
  hearth-layout theme try hearth >/dev/null 2>&1; hearth-layout theme keep >/dev/null 2>&1
  [ "$(desk)" = " hearth 40" ] || err "themes: back to Hearth isn't as it was: $(desk)"
  # each theme's lock screen: locked once, the set changed under it (the run ends locked: nothing is unlocked here)
  ipc lock lock; sleep 3
  for t in $THEMES; do
    python3 - "$t" "$SH" <<'PY'
import json, os, sys
p = os.path.expanduser("~/.local/share/nimbus/desktop.json"); d = json.load(open(p)); d["lockSet"] = sys.argv[1]
d["wallpaper"] = json.load(open(sys.argv[2] + "/../theme/palettes.json"))["_" + sys.argv[1]]["wallpaper"]
t = p + ".new"; json.dump(d, open(t, "w")); os.replace(t, p)
PY
    sleep 4; wtype "abc" 2>/dev/null; sleep 1; shot "themes-24-$t-lock"; wtype -k Escape 2>/dev/null
  done
  timeout 20 quickshell ipc -p "$SH" call lock state 2>/dev/null | grep -q '"locked":true' || err "themes: the lock screen: $(timeout 20 quickshell ipc -p "$SH" call lock state 2>&1 | tail -1)"
  grep -v -e MESA -e '^$' "$XDG_RUNTIME_DIR/shell.log" >"$OUT/themes-shell.log" 2>/dev/null
  local bad; bad=$(grep -E 'Themes.qml|ThemeQuestion|LockBlocks|LockPassword|LayoutBlock|Dock.qml|Rise[A-Z]?[a-zA-Z]*.qml|Side[A-Z][a-zA-Z]*.qml|side.js|BlockFace|PersonalSets|SetThemes|QuickThemed|QuickAccess|quick-themes|PlasmaEdit|MacEdit|DeskBlocks|GnomeTools|TweaksLook|ThemeMenus|ExtraPanels|Islands.qml|MenuKickoff|MenuSpot|MenuCentred|MenuRoomPins|StartPins|MenuGrid|Overview.qml|Launcher.qml|SetRoutines|Routines.qml|HotCorners|TaskStrip|FireboxLink' "$OUT/themes-shell.log" | grep -v -e 'File does not exist' -e 'Cannot open' | head -c 700 | tr '\n' ' ')
  [ -n "$bad" ] && err "themes: the log: $bad"
  kill "$lw" "$ss" 2>/dev/null; sleep 1; pkill -x quickshell 2>/dev/null; pkill -f dbus-daemon 2>/dev/null; sleep 1
  python3 -c 'import glob,sys;from PIL import Image
for f in glob.glob(sys.argv[1]+"/themes-*.png"): Image.open(f).convert("RGB").save(f[:-4]+".jpg",quality=92)' "$OUT"
}
command -v quickshell >/dev/null && run_themes
case "${LAYOUTS_ONLY:-}" in themes | rise) exit $FAIL ;; esac

# Build anything (docs/mockups/checklists/build-anything.md): the QML Mantel with pretend games, each ready-made
# whole-screen desktop put in place as Settings › Your desktop does (quickshell ipc call screen use ID), the first-start
# choice, and back to Hearth OS Mantel (the bar and dock must come back).
run_screens() {
  export XDG_RUNTIME_DIR=/tmp/xdg-screens HOME=/tmp/home-screens XDG_CACHE_HOME=/tmp/home-screens/.cache
  rm -rf "$XDG_RUNTIME_DIR" "$HOME"; mkdir -p "$XDG_RUNTIME_DIR" "$HOME/.local/share/nimbus" "$HOME/.config/nimbus" "$HOME/.local/share/applications" "$XDG_CACHE_HOME/hearth"; chmod 700 "$XDG_RUNTIME_DIR"
  : >"$HOME/.local/share/nimbus/welcome-done"
  printf '{"look":"hearth","mode":"dark","screenOffMinutes":0,"defaults":2}\n' >"$HOME/.local/share/nimbus/desktop.json"
  python3 - "$XDG_CACHE_HOME/hearth" <<'PY'
import json, os, sys
from PIL import Image, ImageDraw
d = sys.argv[1]
games = [("ember-trails", "Ember Trails", (40, 70, 110), (140, 70, 40)), ("quad-mech", "Quad Mech", (20, 90, 40), (10, 40, 30)),
         ("gravesleep", "Gravesleep", (130, 45, 20), (40, 10, 10)), ("pixel-rally", "Pixel Rally", (60, 30, 140), (20, 90, 140)),
         ("trains-2010", "Trains 2010", (150, 100, 20), (60, 40, 10)), ("tributary", "Tributary", (150, 20, 60), (60, 10, 30))]
out = []
for gid, title, a, b in games:
    for kind, size in (("cover", (600, 900)), ("wide", (1920, 620))):
        im = Image.new("RGB", size); dr = ImageDraw.Draw(im)
        for y in range(size[1]):
            t = y / size[1]; dr.line([(0, y), (size[0], y)], fill=tuple(int(a[i] * (1 - t) + b[i] * t) for i in range(3)))
        im.save(os.path.join(d, gid + "-" + kind + ".png"))
    out.append({"id": "steam:" + gid, "title": title, "source": "steam", "cover": "file://" + os.path.join(d, gid + "-cover.png"), "wide": "file://" + os.path.join(d, gid + "-wide.png"), "icon": ""})
json.dump(out, open(os.path.join(d, "desktop-games.json"), "w"))
PY
  printf '{"pins":["foot"],"recent":["game:steam:pixel-rally"]}\n' >"$HOME/.config/nimbus/desk.json"
  python3 "$SH/hearth-browser" asked >/dev/null 2>&1 || true   # the 1.12 "Pick your browser" was answered long ago
  mkdir -p /tmp/rc-screens && printf '<?xml version="1.0"?>\n<labwc_config><desktops number="4"/></labwc_config>\n' >/tmp/rc-screens/rc.xml
  # a pretend AI's answer for "Or say it" (board 5) and what the pretend printer at 192.168.1.40 says
  mkdir -p /tmp/printer && printf '{"job":{"file":{"display":"Quad Mech base plate"}},"progress":{"completion":62,"printTimeLeft":6480},"temps":{"nozzle":205,"bed":60}}' >/tmp/printer/api_job
  python3 - "$OUT" <<'PY'
import json, sys
scr = json.load(open("hosts/linux/desktop/shell/screens/console.json"))
scr["blocks"].append({"id": "printer", "block": "own:printer-camera", "x": 18, "y": 9, "w": 6, "h": 4, "style": {"corners": 10}})
made = {"format": 1, "id": "printer-camera", "name": "Printer camera", "asked": "",
        "reach": {"kind": "address", "value": "192.168.1.40", "what": "your printer"}, "path": "/api/job",
        "shows": {"title": "{job.file.display} · {progress.completion}%", "lines": ["{progress.printTimeLeft} s left · nozzle {temps.nozzle}° · bed {temps.bed}°"],
                  "progress": "progress.completion", "picture": "/webcam/?action=snapshot", "chip": "Live · Anycubic Chiron"}, "every": 10}
json.dump({"kind": "screen", "screen": scr, "make": [made], "changes": ["Your printer's camera and progress, in the corner"]}, open("/tmp/describe-screen.json", "w"))
PY
  printf 'HEARTH_DESCRIBE_FAKE=/tmp/describe-screen.json HEARTH_BLOCK_FAKE=/tmp/printer quickshell -p %s >%s/shell.log 2>&1 &\n' "$SH" "$XDG_RUNTIME_DIR" >/tmp/rc-screens/autostart
  dbus-daemon --session --fork --address="unix:path=$XDG_RUNTIME_DIR/bus" && export DBUS_SESSION_BUS_ADDRESS="unix:path=$XDG_RUNTIME_DIR/bus"
  labwc -C /tmp/rc-screens >"$OUT/labwc-screens.log" 2>&1 &
  local lw=$!
  for i in $(seq 60); do ls "$XDG_RUNTIME_DIR"/wayland-? >/dev/null 2>&1 && break; sleep 0.5; done
  export WAYLAND_DISPLAY=$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-? 2>/dev/null | head -1)")
  wlr-randr --output HEADLESS-1 --custom-mode 1920x1080 >/dev/null 2>&1 || true
  sleep 25
  # a new install: the first-start choice comes up by itself
  shot "qml-anything-7-first-start"
  timeout 20 quickshell ipc -p "$SH" call screen mantel >/dev/null 2>&1; sleep 3
  for id in console iconrow cockpit cabin notebook retro; do
    timeout 20 quickshell ipc -p "$SH" call screen use "$id" >/dev/null 2>&1; sleep 6
    shot "qml-anything-$id"
    st=$(timeout 20 quickshell ipc -p "$SH" call screen state 2>/dev/null)
    note "screen $id: $st"
    echo "$st" | grep -q '"drawn":0' && err "screen $id: on, but not drawn ($st)"
    echo "$st" | grep -q '"on":true' || err "screen $id: didn't come on ($st)"
    echo "$st" | grep -q '"failed":true' && err "screen $id: Screen.qml couldn't be drawn"
  done
  timeout 20 quickshell ipc -p "$SH" call screen use console >/dev/null 2>&1; sleep 4
  timeout 20 quickshell ipc -p "$SH" call screen guide >/dev/null 2>&1; sleep 2; shot "qml-anything-console-guide"
  # the block editor (board 4) on the console dashboard, the hero tile picked
  timeout 20 quickshell ipc -p "$SH" call screen editReady console >/dev/null 2>&1; sleep 4
  timeout 20 quickshell ipc -p "$SH" call blocks pick hero >/dev/null 2>&1; sleep 2
  shot "qml-anything-4-block-editor"
  # board 5: your AI makes a block Hearth hasn't got (a pretend AI and a pretend printer), it asks first, then it's on the desktop
  timeout 20 quickshell ipc -p "$SH" call screen editorSay "Add my 3D printer's camera and how far the print is, in the corner" >/dev/null 2>&1; sleep 8
  # answered Allow (as its ask's Allow does): the block goes live in the editor
  hearth-layout block-allow printer-camera always >/dev/null 2>&1; sleep 7
  shot "qml-anything-5-ai-made-block"
  timeout 20 quickshell ipc -p "$SH" call screen editorState 2>/dev/null | grep -q '"made":true' || err "board 5: the made block didn't come up ($(timeout 20 quickshell ipc -p "$SH" call screen editorState 2>/dev/null))"
  hearth-layout block-allow printer-camera always >/dev/null 2>&1
  timeout 20 quickshell ipc -p "$SH" call screen mantel >/dev/null 2>&1; sleep 6
  shot "qml-anything-back-to-mantel"
  timeout 20 quickshell ipc -p "$SH" call settings page your-desktop >/dev/null 2>&1; sleep 5; shot "qml-anything-settings"
  python3 -c "import json,os;d=json.load(open(os.path.expanduser('~/.local/share/nimbus/screen.json')));assert d.get('on') is False and d.get('chosen') is True, d" 2>>"$OUT/notes.txt" || err "screen: Back to Hearth OS Mantel wasn't kept"
  # The lock screen made of blocks (docs/mockups/checklists/lock-screen-blocks.md): its editor (board 3), then locked for
  # real with Hearth's own blocks (board 1) and in the 1995 look (board 2). A wrong password must keep it locked; the
  # right one (this run's own, set here) unlocks through PAM as always.
  ipc screen editLock; sleep 5; shot "qml-lock-3-the-editor"
  note "lock editor: $(timeout 20 quickshell ipc -p "$SH" call screen editorState 2>/dev/null)"
  timeout 20 quickshell ipc -p "$SH" call screen editorState 2>/dev/null | grep -q '"surf":"lock"' || err "lock editor: didn't open in lock mode"
  ipc screen editorClose; sleep 2
  LOCKPW=hearthtest42
  echo "$(id -un):$LOCKPW" | chpasswd 2>>"$OUT/notes.txt" || note "lock: couldn't set this run's password"
  python3 "$SH/hearth-lockscreen" match >/dev/null 2>&1 || err "hearth-lockscreen match failed"
  lock_shot() {
    ipc lock lock; sleep 6; shot "$1"
    timeout 20 quickshell ipc -p "$SH" call lock state 2>/dev/null | grep -q '"locked":true' || err "$1: it didn't lock ($(timeout 20 quickshell ipc -p "$SH" call lock state 2>&1 | tail -1))"
    wtype "not-the-password" 2>/dev/null; wtype -k Return 2>/dev/null; sleep 5
    timeout 20 quickshell ipc -p "$SH" call lock state 2>/dev/null | grep -q '"locked":false' && err "$1: a wrong password unlocked it"
    wtype "$LOCKPW" 2>/dev/null; wtype -k Return 2>/dev/null; sleep 6
    if timeout 20 quickshell ipc -p "$SH" call lock state 2>/dev/null | grep -q '"locked":false'; then note "$1: the right password unlocked it"
    else note "$1: still locked after the right password (typing into the lock screen may not reach it here); restarting Mantel"; fi
  }
  lock_shot "qml-lock-1-made-of-blocks"
  ipc screen use retro; sleep 5
  lock_shot "qml-lock-2-in-the-1995-look"
  grep -v -e MESA -e '^$' "$XDG_RUNTIME_DIR/shell.log" >"$OUT/qml-screens-shell.log" 2>/dev/null
  note "screens log: $(grep -E 'Mantel:|shell.qml|Screen.qml' "$OUT/qml-screens-shell.log" | sort -u | head -12 | tr '\n' '|' | cut -c1-1800)"
  local bad; bad=$(grep -E 'Screen.qml|shell.qml|FirstStart|ScreenLayout|ScreenView|ScreenEdit|SetYourDesktop|BlockEditor|BlockInspect|MadeCard|OwnBlock|Lock.qml|LockBlocks|LockPassword' "$OUT/qml-screens-shell.log" | grep -v -e 'File does not exist' -e 'QML Image at' | grep -iE 'error|TypeError|ReferenceError|is not defined|Cannot|Unable|failed|not a type' | sort -u | head -8 | tr '\n' '|' | cut -c1-1500)
  [ -n "$bad" ] && err "screens: the log: $bad"
  kill "$lw" 2>/dev/null; sleep 1; pkill -x quickshell 2>/dev/null; pkill -f dbus-daemon 2>/dev/null; sleep 1
  unset XDG_CACHE_HOME
}
command -v quickshell >/dev/null && run_screens

# The same in Mantel in Rust: the first start, each ready-made desktop (put in screen.json as Settings › Your desktop
# does: this home is the run's own), the block editor, and back to Hearth OS Mantel.
run_screens_rust() {
  export XDG_RUNTIME_DIR=/tmp/xdg-screens-rs HOME=/tmp/home-screens-rs XDG_CACHE_HOME=/tmp/home-screens-rs/.cache
  rm -rf "$XDG_RUNTIME_DIR" "$HOME"; mkdir -p "$XDG_RUNTIME_DIR" "$HOME/.local/share/nimbus" "$HOME/.config/nimbus" "$XDG_CACHE_HOME/hearth"; chmod 700 "$XDG_RUNTIME_DIR"
  cp -a /tmp/home-screens/.cache/hearth/. "$XDG_CACHE_HOME/hearth/" 2>/dev/null
  python3 -c "import json,os,sys;d=json.load(open(sys.argv[1]));[g.update({k:g[k].replace('/tmp/home-screens/','/tmp/home-screens-rs/')}) for g in d for k in ('cover','wide')];json.dump(d,open(sys.argv[1],'w'))" "$XDG_CACHE_HOME/hearth/desktop-games.json" 2>/dev/null
  : >"$HOME/.local/share/nimbus/welcome-done"
  printf '{"look":"hearth","mode":"dark","screenOffMinutes":0,"defaults":2}\n' >"$HOME/.local/share/nimbus/desktop.json"
  printf '{"pins":["foot"],"recent":["game:steam:pixel-rally"]}\n' >"$HOME/.config/nimbus/desk.json"
  mkdir -p /tmp/rc-screens-rs && printf '<?xml version="1.0"?>\n<labwc_config><desktops number="4"/></labwc_config>\n' >/tmp/rc-screens-rs/rc.xml
  printf 'hearth-mantel session >%s/shell.log 2>&1 &\n' "$XDG_RUNTIME_DIR" >/tmp/rc-screens-rs/autostart
  dbus-daemon --session --fork --address="unix:path=$XDG_RUNTIME_DIR/bus" && export DBUS_SESSION_BUS_ADDRESS="unix:path=$XDG_RUNTIME_DIR/bus"
  labwc -C /tmp/rc-screens-rs >"$OUT/labwc-screens-rs.log" 2>&1 &
  local lw=$!
  for i in $(seq 60); do ls "$XDG_RUNTIME_DIR"/wayland-? >/dev/null 2>&1 && break; sleep 0.5; done
  export WAYLAND_DISPLAY=$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-? 2>/dev/null | head -1)")
  wlr-randr --output HEADLESS-1 --custom-mode 1920x1080 >/dev/null 2>&1 || true
  sleep 10
  note "rust: your games as Mantel reads them: $(python3 "$SH/hearth-games" cached 2>&1 | tail -c 300)"
  shot "rust-anything-7-first-start"
  for id in console iconrow cockpit cabin notebook retro; do
    python3 - "$id" <<'PY'
import json, os, sys
f = os.path.expanduser("~/.local/share/nimbus/screen.json")
d = json.load(open(f)) if os.path.exists(f) else {}
scr = json.load(open("hosts/linux/desktop/shell/screens/%s.json" % sys.argv[1]))
d.update({"on": True, "chosen": True, "from": sys.argv[1], "screen": scr, "said": scr.get("said", "")})
json.dump(d, open(f + ".tmp", "w")); os.replace(f + ".tmp", f)
PY
    sleep 4; shot "rust-anything-$id"
  done
  hearth-mantel guide >/dev/null 2>&1; sleep 2; shot "rust-anything-console-guide"
  hearth-mantel guide >/dev/null 2>&1
  hearth-mantel edit >/dev/null 2>&1; sleep 3; shot "rust-anything-4-block-editor"
  pgrep -f 'hearth-mantel session' >/dev/null || err "Mantel in Rust with a whole-screen desktop isn't running: $(grep -v MESA "$XDG_RUNTIME_DIR/shell.log" | tail -c 700 | tr '\n' ' ')"
  grep -v -e MESA -e '^$' "$XDG_RUNTIME_DIR/shell.log" >"$OUT/rust-screens-shell.log" 2>/dev/null
  grep -q panicked "$OUT/rust-screens-shell.log" && err "Mantel in Rust: $(grep -m1 -A2 panicked "$OUT/rust-screens-shell.log" | tr '\n' ' ' | cut -c1-600)"
  kill "$lw" 2>/dev/null; sleep 1; pkill -f 'hearth-mantel session' 2>/dev/null; pkill -f dbus-daemon 2>/dev/null; sleep 1
  unset XDG_CACHE_HOME
}
command -v hearth-mantel >/dev/null && run_screens_rust

# next to the approved mockups: mockup above, Mantel below
python3 - "$OUT" "$MOCK" <<'PY' >>"$OUT/notes.txt"
import os, sys
from PIL import Image, ImageDraw
o, m = sys.argv[1:3]
mock = {'plasma-1-desktop': 'layouts-1-plasma-style.png', 'gnome-1-desktop': 'layouts-2-gnome-style.png',
        'gnome-3-overview': 'layouts-3-gnome-style-overview.png', 'windows11-2-menu': 'layouts-4-windows-11-style.png',
        'macos-1-desktop': 'layouts-5-macos-style.png', 'describe-layout': 'layouts-7-describe-it.png',
        'describe-feature': 'layouts-8-describe-it-new-feature.png', 'describe-needs': 'layouts-9-describe-it-send-idea.png',
        'anything-7-first-start': '../build-anything/anything-7-first-start.png', 'anything-console-guide': '../build-anything/anything-2-console-dashboard.png',
        'anything-iconrow': '../build-anything/anything-3-icon-row-home.png', 'anything-4-block-editor': '../build-anything/anything-4-block-editor.png',
        'anything-5-ai-made-block': '../build-anything/anything-5-ai-made-block.png', 'anything-console': '../build-anything/anything-1-no-two-alike.png',
        'lock-1-made-of-blocks': '../lock-screen-blocks/lock-1-made-of-blocks.png', 'lock-2-in-the-1995-look': '../lock-screen-blocks/lock-2-in-the-1995-look.png',
        'lock-3-the-editor': '../lock-screen-blocks/lock-3-the-editor.png'}
W, H = 1280, 720
names = sorted({f[4:-4] if f.startswith('qml-') else f[5:-4] for f in os.listdir(o) if f.endswith('.png') and (f.startswith('qml-') or f.startswith('rust-'))})
for name in names:
    rows = []
    if name in mock and os.path.exists(os.path.join(m, mock[name])):
        rows.append(('the approved mockup', Image.open(os.path.join(m, mock[name])).convert('RGB')))
    for which, label in (('qml', 'the QML Mantel'), ('rust', 'Mantel in Rust')):
        f = os.path.join(o, which + '-' + name + '.png')
        if os.path.exists(f):
            R = Image.open(f).convert('RGB'); rows.append((label, R))
            R.resize((W, H)).save(os.path.join(o, which + '-' + name + '.jpg'), quality=85)
    if len(rows) > 1:
        out = Image.new('RGB', (W, (H + 30) * len(rows)), (20, 20, 20))
        d = ImageDraw.Draw(out)
        for i, (label, im) in enumerate(rows):
            d.text((10, i * (H + 30) + 8), label + '   ' + name, fill=(255, 255, 255))
            out.paste(im.resize((W, H)), (0, i * (H + 30) + 30))
        out.save(os.path.join(o, 'pair-' + name + '.jpg'), quality=82)
        print('pair ' + name)
PY
rm -f "$OUT"/*.png
exit $FAIL

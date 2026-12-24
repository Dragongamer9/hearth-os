#!/usr/bin/env bash
# A picture of every page, in a few looks, for checking against the mockups. Usage: pictures.sh app.apk outdir
set -uo pipefail
apk="$1"; out="$2"; mkdir -p "$out"
pkg=dev.hearthos.truck.debug
# the emulator's own launcher sometimes stops answering and its "isn't responding" box covers the page
adb shell settings put global hide_error_dialogs 1 || true
adb install -r "$apk"
adb shell pm grant $pkg android.permission.ACCESS_FINE_LOCATION || true
shot() { # page look [wait] [name]
  adb shell am force-stop $pkg
  adb shell am start -W -n $pkg/dev.hearthos.truck.MainActivity --es screen "$1" --es look "$2" >/dev/null
  sleep "${3:-4}"
  adb shell am broadcast -a android.intent.action.CLOSE_SYSTEM_DIALOGS >/dev/null 2>&1 || true
  sleep 1
  local name="${4:-$1-$2}"
  adb exec-out screencap -p > "$out/$name.png"
  echo "$name: $(stat -c %s "$out/$name.png") bytes"
}
if [ "${SHOTS:-all}" = all ]; then
for p in Gauges Truck Codes Trip Settings FindData FirstStart Towing Upkeep Map Recordings Laptop Xbox Home RemoteStart; do
  wait=4; [ "$p" = Truck ] && wait=10
  shot "$p" hearth "$wait"
done
for look in cabin steam gaming glass synthwave zen black-red; do shot Gauges "$look"; done
# the futuristic looks' own pages (the truck outline, Trip's top row, Maps) beside their mockups
for p in Gauges Truck Codes Trip Maps; do shot "$p" aurora; done
shot Maps hearth
# and sideways, the way the stereo's screen is
adb shell wm size 1920x1080
for p in Gauges Truck Codes Trip Maps; do wait=4; [ "$p" = Truck ] && wait=10; shot "$p" aurora "$wait" "$p-aurora-wide"; done
adb shell wm size reset
fi
# The new look (docs/mockups/hearth-truck-new-look), at the head unit's own size (1200 × 1920) so each picture lies
# beside its mockup; example readings (debug build only) so the numbers match the mockups' too.
adb shell wm size 1200x1920
# Android shows "Viewing full screen" once when an app first hides the bars; it isn't the app's page, so CI says it's seen
adb shell settings put secure immersive_mode_confirmations confirmed || true
# the app must still be running when its picture is taken: a crash is reported with its own words, and the run fails at
# the end (Dec 24: Glass's home came out as a picture of the emulator's launcher, and nothing said so)
gone=0
running() { # name
  adb shell pidof $pkg >/dev/null 2>&1 && return 0
  # Android's own reason (too slow, out of memory, a crash) and, when it was stuck, where the app's main thread was
  local why; why=$( { adb shell dumpsys activity exit-info $pkg 2>/dev/null | grep -E "reason=|description=|pss=" | grep -v "FORCE STOP\|USER REQUESTED" | head -4
      adb logcat -b crash -d 2>/dev/null | grep -v "^-----" | tail -25
      adb logcat -b events -d 2>/dev/null | grep -E "am_anr|am_kill|am_crash|am_proc_died" | grep "$pkg" | tail -4
      adb root >/dev/null 2>&1; adb wait-for-device; adb shell 'f=$(ls -t /data/anr/* 2>/dev/null | head -1); [ -n "$f" ] && grep -A45 "\"main\" prio" "$f" | grep -E "main|  at "' 2>/dev/null | head -45
    } | tr -d '\r' | cut -c1-190 | head -90 | tr '\n' '|' | sed 's/%/%25/g; s/|/%0A/g')
  echo "::error title=Hearth Truck wasn't running ($1)::${why:-no reason written}"
  adb logcat -b crash -c 2>/dev/null || true
  gone=$((gone + 1)); return 1
}
nl() { # name page [extra am args...]
  local name="$1" page="$2"; shift 2
  adb shell am force-stop $pkg
  adb shell am start -W -n $pkg/dev.hearthos.truck.MainActivity --es screen "$page" --ez nodim true "$@" >/dev/null
  sleep "${WAIT:-5}"
  adb shell am broadcast -a android.intent.action.CLOSE_SYSTEM_DIALOGS >/dev/null 2>&1 || true
  sleep 1
  adb exec-out screencap -p > "$out/new-$name.png"
  running "$name" || true
  echo "new-$name: $(stat -c %s "$out/new-$name.png") bytes"
}
# "[picker pictures]" in the commit's words: only the look and layout picker (every layout and bar as a small picture), the
# heaviest page there is, in the looks it's opened from
if [ "${SHOTS:-all}" = picker ]; then
  WAIT=16 nl match-picker-arcade Style --ez demo true --es layout hearth --es hearth arcade
  WAIT=16 nl match-picker-glass Style --ez demo true --es layout hearth --es hearth glass
  WAIT=16 nl match-picker-own Style --ez demo true --es layout drive --es hearth own
  WAIT=14 nl match-home-glass Main --ez demo true --es layout hearth --es hearth glass
  [ "$gone" = 0 ]; exit
fi
# Hearth's own look (docs/mockups/hearth-truck-match-hearth): the home, search and quick settings, and Settings in each
# look, then every older layout in Arcade and Glass, and Hearth's bar over an older layout
for k in arcade glass solid; do
  WAIT=14 nl match-home-$k Main --ez demo true --es layout hearth --es hearth $k
  WAIT=8 nl match-quick-$k Quick --ez demo true --es layout hearth --es hearth $k
  WAIT=8 nl match-settings-$k Settings --ez demo true --es layout hearth --es hearth $k --es settings look
done
WAIT=8 nl match-home-music Main --ez demo true --es layout hearth --es hearth arcade --es card music
WAIT=8 nl match-home-waiting Main --es layout hearth --es hearth arcade
for p in Climate Apps Trip Codes Laptop Recordings Towing Theater Claude; do WAIT=6 nl match-page-$p "$p" --ez demo true --es layout hearth --es hearth arcade; done
WAIT=10 nl match-page-Truck Truck --ez demo true --es layout hearth --es hearth arcade
for lay in drive map cockpit night cards orbit rail lanes outrun rugged towhaul calm copilot tiles glass trail; do WAIT=8 nl match-$lay-arcade Main --ez demo true --es layout $lay --es hearth arcade; done
for lay in drive cockpit cards rugged tiles; do WAIT=8 nl match-$lay-glass Main --ez demo true --es layout $lay --es hearth glass; done
WAIT=8 nl match-drive-hearth-bar Main --ez demo true --es layout drive --es bar hearth --es hearth arcade
[ "${SHOTS:-all}" = match ] && { [ "$gone" = 0 ]; exit; }
WAIT=14 nl main-drive Main --ez demo true --es layout drive
nl main-drive-music Main --ez demo true --es layout drive --es card music
nl main-drive-stock Main --ez demo true --es layout drive --es card stock
nl main-map-first Main --ez demo true --es layout map
WAIT=14 nl main-cockpit Main --ez demo true --es layout cockpit
nl main-night Main --ez demo true --es layout night
nl main-drive-waiting Main --es layout drive
for lay in cards orbit rail lanes outrun rugged; do nl main-$lay Main --ez demo true --es layout $lay; done
# the Fueling up button while fueling, in every layout (the pictures above show it before), and the sheet after
for lay in drive map cockpit night cards orbit rail lanes outrun rugged; do WAIT=8 nl main-$lay-fueling Main --ez demo true --es layout $lay --es fueling active; done
WAIT=8 nl fueling-price-sheet Main --ez demo true --es layout drive --es fueling sheet
WAIT=8 nl fueling-gallons-sheet Main --ez demo true --es layout drive --es fueling ask
# Settings opened at a row from a link (the Fueling sheet's Set the tank size; the owner, Dec 12)
WAIT=8 nl settings-at-tank Settings --ez demo true --es settings tank
WAIT=8 nl settings-at-shizuku-boot Settings --ez demo true --es settings shizuku-boot
# Dec 19: the stereo's bars off for good (the choice, Bring them back, the help line) and Shizuku starting with no Wi-Fi
WAIT=8 nl settings-at-stock-bars Settings --ez demo true --es settings stock-bars-restart
WAIT=8 nl settings-at-shizuku-no-wifi Settings --ez demo true --es settings shizuku-no-wifi
# Dec 24: Shizuku by itself and the bars off for good, offered in one tap
WAIT=10 nl quick-fix-offer Main --ez demo true --ez fixoffer true
WAIT=14 nl your-truck Truck --ez demo true
WAIT=14 nl truck-3d Truck3D --ez demo true
nl trip-fuel Trip --ez demo true
# each bar on the Drive screen (and the Orbit layout with Drive's one bar: any layout takes any bar)
for bar in curved side knobs pill slim; do nl bar-$bar Main --ez demo true --es layout drive --es bar $bar; done
nl orbit-with-one-bar Main --ez demo true --es layout orbit --es bar one
nl drive-in-rail-colors Main --ez demo true --es layout drive --es colors preset:rail
# the six more layouts, each with its own bar, and the six more bars on their own (Drive) and in use (their panels),
# and Settings › Look (docs/mockups/hearth-truck-more-layouts)
for lay in towhaul calm copilot tiles trail; do WAIT=8 nl more-$lay Main --ez demo true --es layout $lay; done
WAIT=14 nl more-glass Main --ez demo true --es layout glass
for bar in keys tabs corners dock glass hvac; do nl more-bar-$bar Main --ez demo true --es layout drive --es bar $bar; done
nl more-bar-keys-vol Main --ez demo true --es layout towhaul --es panel vol
nl more-bar-tabs-climate Main --ez demo true --es layout calm --es panel climate
nl more-bar-corners-apps Main --ez demo true --es layout copilot --es panel apps
nl more-bar-dock-player Main --ez demo true --es layout tiles --es panel player
WAIT=8 nl more-bar-glass-player Main --ez demo true --es layout glass --es panel player
nl more-bar-hvac-mode Main --ez demo true --es layout trail --es panel mode
nl more-calm-dark Main --ez demo true --es layout calm --es background dark
nl more-towhaul-light Main --ez demo true --es layout towhaul --es background light
nl more-towhaul-red Main --ez demo true --es layout towhaul --es colors accent:#E0322B
WAIT=16 nl more-look-picker Style --ez demo true --es layout towhaul --es bar keys
nl climate Climate --ez demo true
nl climate-waiting Climate
nl quick Quick --ez demo true
WAIT=16 nl style Style --ez demo true
nl apps Apps
nl open-apps OpenApps
for p in carbon hud daylight hearth; do nl one-bar-$p Climate --ez demo true --es colors preset:$p; done
# Theater (docs/mockups/hearth-truck-theater): example sites in memory only; the truck parked, moving or with no speed
WAIT=8 nl theater-home Theater --ez demo true --ez theaterdemo true --es drive parked
WAIT=8 nl theater-title TheaterTitle --ez demo true --ez theaterdemo true --es drive parked
WAIT=8 nl theater-driving TheaterViewer --ez demo true --ez theaterdemo true --es drive moving
# no speed at all: the GPS off too (the emulator's GPS says it's standing still)
adb shell pm revoke $pkg android.permission.ACCESS_FINE_LOCATION || true
WAIT=9 nl theater-no-speed TheaterViewer --ez theaterdemo true --es drive unknown
adb shell pm grant $pkg android.permission.ACCESS_FINE_LOCATION || true
WAIT=8 nl theater-settings TheaterSettings --ez demo true --ez theaterdemo true --es drive parked
WAIT=8 nl theater-note TheaterSettings --ez demo true --ez theaterdemo true --es drive parked --ez theaternote true
WAIT=8 nl theater-empty Theater --ez demo true
WAIT=8 nl theater-quick Quick --ez demo true --ez theaterdemo true
WAIT=8 nl theater-home-light Theater --ez demo true --ez theaterdemo true --es drive parked --es colors preset:daylight
# The quick switch between Stereo, Maps and Music (docs/mockups/hearth-truck-quick-switch: A, B and C), each beside its
# board. The emulator has no Shizuku, so Stereo and Maps show "opens full screen" (the boards' Without Shizuku); the
# -shizuku pictures say Shizuku is running (looks only).
WAIT=8 nl quick-a-drive Main --ez demo true --es layout drive --es quick a
WAIT=8 nl quick-a-drive-shizuku Main --ez demo true --es layout drive --es quick a --ez quickshizuku true
WAIT=8 nl quick-a-side Main --ez demo true --es layout drive --es bar side --es quick a --es card stock --ez quickshizuku true
for bar in one curved side knobs pill slim keys tabs corners dock glass hvac; do WAIT=7 nl quick-a-bar-$bar Main --ez demo true --es layout drive --es bar $bar --es quick a --ez quickshizuku true; done
WAIT=8 nl quick-b-drive Main --ez demo true --es layout drive --es quick b --es card stock --ez quickshizuku true
WAIT=8 nl quick-b-expand Main --ez demo true --es layout drive --es quick b --ez quickexpand true --ez quickshizuku true
WAIT=8 nl quick-b-side Main --ez demo true --es layout drive --es bar side --es quick b --es card music --ez quickshizuku true
WAIT=8 nl quick-b-no-shizuku Main --ez demo true --es layout drive --es quick b
WAIT=8 nl quick-b-rugged Main --ez demo true --es layout rugged --es quick b --ez quickshizuku true
WAIT=8 nl quick-c-held Main --ez demo true --es layout drive --es quick c --es quickwedges stock --ez quickshizuku true
WAIT=8 nl quick-c-side Main --ez demo true --es layout drive --es bar side --es quick c --es card music --ez quickshizuku true
WAIT=8 nl quick-c-no-shizuku Main --ez demo true --es layout drive --es quick c --es quickwedges maps
for bar in one curved side knobs pill slim keys tabs corners dock glass hvac; do WAIT=7 nl quick-c-bar-$bar Main --ez demo true --es layout drive --es bar $bar --es quick c --ez quickshizuku true; done
WAIT=8 nl quick-abc Main --ez demo true --es layout drive --es quick a,b,c --ez quickshizuku true
WAIT=16 nl quick-settings-look Style --ez demo true --ez quicklook true
WAIT=8 nl quick-settings-bar Settings --ez demo true --es settings quick-switch
# a real hold on Swap (the One bar's key after Home): the wedges come up under the finger
adb shell am force-stop $pkg
adb shell am start -W -n $pkg/dev.hearthos.truck.MainActivity --es screen Main --ez nodim true --ez demo true --es layout drive --es quick c >/dev/null
sleep 6; adb shell input swipe 128 1829 128 1829 1400; sleep 1
adb exec-out screencap -p > "$out/new-quick-c-held-real.png"; echo "new-quick-c-held-real: $(stat -c %s "$out/new-quick-c-held-real.png") bytes"
# over another app (Android's Settings full screen): our bar with the switch, B's pull tabs, Swap held
adb shell appops set $pkg SYSTEM_ALERT_WINDOW allow || true
over() { # name [extra am args...]; HOLD="x y" holds the bar there
  local name="$1"; shift
  adb shell am force-stop $pkg
  adb shell am start -W -n $pkg/dev.hearthos.truck.MainActivity --es screen Main --ez nodim true --ez demo true --es layout drive "$@" >/dev/null
  sleep 5
  adb shell am start -W -a android.settings.SETTINGS >/dev/null
  sleep 4
  if [ -n "${HOLD:-}" ]; then adb shell input swipe $HOLD $HOLD 1400; sleep 2; fi
  adb exec-out screencap -p > "$out/new-$name.png"
  echo "new-$name: $(stat -c %s "$out/new-$name.png") bytes"
}
over quick-over-app-a --es quick a --es quickfront maps
over quick-over-app-b --es quick b --es quickfront maps
over quick-over-app-c --es quick c --es quickfront maps
HOLD="128 1829" over quick-over-app-c-held --es quick c --es quickfront maps
over quick-over-app-side --es quick a,b,c --es bar side --es quickfront stock
# what Android says about our bar's window over other apps (beside the pictures)
{ echo "== appops"; adb shell appops get $pkg SYSTEM_ALERT_WINDOW; echo "== windows"; adb shell dumpsys window windows | grep -iE "hearth|mCurrentFocus" | head -40
  echo "== log"; adb logcat -d -s HearthTruck:I | grep -iE "bar over|quick switch|overlay" | tail -30; } > "$out/new-quick-overlay-debug.txt" 2>&1
adb shell am force-stop com.android.settings || true
adb shell wm size reset
adb logcat -d -s AndroidRuntime:E | tail -40 > "$out/crashes.txt"
if grep -q "FATAL EXCEPTION" "$out/crashes.txt"; then
  grep -A8 "FATAL EXCEPTION" "$out/crashes.txt" | head -20 | sed 's/^/::error::/'
  exit 1
fi
# a page that wasn't running when its picture was taken fails the run (after every picture is taken)
[ "$gone" = 0 ]

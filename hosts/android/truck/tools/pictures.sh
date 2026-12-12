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
# The new look (docs/mockups/hearth-truck-new-look), at the head unit's own size (1200 × 1920) so each picture lies
# beside its mockup; example readings (debug build only) so the numbers match the mockups' too.
adb shell wm size 1200x1920
# Android shows "Viewing full screen" once when an app first hides the bars; it isn't the app's page, so CI says it's seen
adb shell settings put secure immersive_mode_confirmations confirmed || true
nl() { # name page [extra am args...]
  local name="$1" page="$2"; shift 2
  adb shell am force-stop $pkg
  adb shell am start -W -n $pkg/dev.hearthos.truck.MainActivity --es screen "$page" --ez nodim true "$@" >/dev/null
  sleep "${WAIT:-5}"
  adb shell am broadcast -a android.intent.action.CLOSE_SYSTEM_DIALOGS >/dev/null 2>&1 || true
  sleep 1
  adb exec-out screencap -p > "$out/new-$name.png"
  echo "new-$name: $(stat -c %s "$out/new-$name.png") bytes"
}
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
WAIT=12 nl more-look-picker Style --ez demo true --es layout towhaul --es bar keys
nl climate Climate --ez demo true
nl climate-waiting Climate
nl quick Quick --ez demo true
nl style Style --ez demo true
nl apps Apps
nl open-apps OpenApps
for p in carbon hud daylight hearth; do nl one-bar-$p Climate --ez demo true --es colors preset:$p; done
# Theater (docs/mockups/hearth-truck-theater): example sites in memory only; the truck parked, moving or with no speed
WAIT=8 nl theater-home Theater --ez demo true --ez theaterdemo true --es drive parked
WAIT=8 nl theater-title TheaterTitle --ez demo true --ez theaterdemo true --es drive parked
WAIT=8 nl theater-driving TheaterViewer --ez demo true --ez theaterdemo true --es drive moving
WAIT=9 nl theater-no-speed TheaterViewer --ez theaterdemo true --es drive unknown
WAIT=8 nl theater-settings TheaterSettings --ez demo true --ez theaterdemo true --es drive parked
WAIT=8 nl theater-note TheaterSettings --ez demo true --ez theaterdemo true --es drive parked --ez theaternote true
WAIT=8 nl theater-empty Theater --ez demo true
WAIT=8 nl theater-quick Quick --ez demo true --ez theaterdemo true
WAIT=8 nl theater-home-light Theater --ez demo true --ez theaterdemo true --es drive parked --es colors preset:daylight
# and at 150 % (the screen's text and pictures half again as big)
base=$(adb shell wm density | grep -o '[0-9]*' | tail -1)
if [ -n "$base" ]; then
  adb shell wm density $((base * 3 / 2))
  WAIT=8 nl theater-home-150 Theater --ez demo true --ez theaterdemo true --es drive parked
  WAIT=8 nl theater-title-150 TheaterTitle --ez demo true --ez theaterdemo true --es drive parked
  adb shell wm density reset
fi
adb shell wm size reset
adb logcat -d -s AndroidRuntime:E | tail -40 > "$out/crashes.txt"
if grep -q "FATAL EXCEPTION" "$out/crashes.txt"; then
  grep -A8 "FATAL EXCEPTION" "$out/crashes.txt" | head -20 | sed 's/^/::error::/'
  exit 1
fi

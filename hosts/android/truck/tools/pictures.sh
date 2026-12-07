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
adb shell settings put system accelerometer_rotation 0; adb shell settings put system user_rotation 1
for p in Gauges Truck Codes Trip Maps; do wait=4; [ "$p" = Truck ] && wait=10; shot "$p" aurora "$wait" "$p-aurora-wide"; done
adb logcat -d -s AndroidRuntime:E | tail -40 > "$out/crashes.txt"
if grep -q "FATAL EXCEPTION" "$out/crashes.txt"; then
  grep -A8 "FATAL EXCEPTION" "$out/crashes.txt" | head -20 | sed 's/^/::error::/'
  exit 1
fi

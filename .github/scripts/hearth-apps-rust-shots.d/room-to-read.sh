# Nothing cut off (Dec 26, 2026): Task Manager's names and buttons in the window as it opens, "52 px (Medium)" beside the bar's height, the bar
# layout that Mantel's own look brings, and 3D printers on a new PC (none), each as the desktop opens it, at 100 % and at 150 %.
room() { # name appid program args...
  name=$1; id=$2; shift 2
  "$@" >"/tmp/$name.log" 2>&1 &
  pid=$!
  for i in $(seq 1 600); do mapped "$id" && break; kill -0 $pid 2>/dev/null || break; sleep 0.01; done
  swaymsg "[app_id=\"^$id\$\"] floating enable, move position 0 0" >/dev/null 2>&1
  sleep 4
  grim "$ROOT/shots/$name.png" 2>/dev/null || echo "::warning title=$name::no picture"
  kill -0 $pid 2>/dev/null || echo "::error title=$name::it ended by itself: $(tail -c 900 "/tmp/$name.log" | tr '\n' '|')"
  kill $pid 2>/dev/null; wait $pid 2>/dev/null; sleep 0.3
}
RTR=/tmp/room-to-read; rm -rf "$RTR"; mkdir -p "$RTR/config"
swaymsg output HEADLESS-1 resolution 1920x1080 >/dev/null 2>&1
for s in 1 1.5; do
  swaymsg output HEADLESS-1 scale $s >/dev/null 2>&1; sleep 0.5
  t=$([ $s = 1 ] && echo 100 || echo 150)
  room room-to-read-tasks-$t hearth-tasks "$BIN/hearth-task-manager" --page processes
  look mantel dark
  room room-to-read-bar-$t hearth-settings "$BIN/hearth-settings-app" --page bar-dock
  look steam dark
  room room-to-read-printers-$t hearth-settings env XDG_CONFIG_HOME="$RTR/config" "$BIN/hearth-settings-app" --page printers3d
done
# Settings on a small screen (1280 x 800, and at 150 % of it): rows with long choices keep their name, the choices go under it, nothing is cut off
swaymsg output HEADLESS-1 resolution 1280x800 >/dev/null 2>&1
for s in 1 1.5; do
  swaymsg output HEADLESS-1 scale $s >/dev/null 2>&1; sleep 0.5
  t=$([ $s = 1 ] && echo 100 || echo 150)
  for g in bar-dock bar-dock:from:1 bar-dock:from:4 appearance:from:3 power firebox mouse; do room "room-to-read-small-$(echo $g | tr : -)-$t" hearth-settings "$BIN/hearth-settings-app" --page $g; done
done
[ -e "$RTR/config/nimbus/printers.json" ] && echo "::error title=printers::looking at an empty list wrote it"
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; swaymsg output HEADLESS-1 resolution 1280x800 >/dev/null 2>&1; sleep 0.3
true

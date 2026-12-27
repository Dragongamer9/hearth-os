# Hearth Cooler Screen (hosts/hearth-ui/apps/cooler-screen; boards docs/mockups/cooler-screen, checklist
# docs/mockups/checklists/cooler-screen.md): the boards' numbers as pretend readings (HEARTH_COOLER_FIXTURE), the
# boards' screens (HEARTH_COOLER_SCREENS: the TV and the Nautilus LCD) and what the service says it shows
# (HEARTH_COOLER_STATUS), in a made-up home. Board 1: each face as the cooler's screen shows it (640 x 480, drawn by the
# app itself with --face-png); boards 2–6: the app's pages, at 100 % and 150 %; Settings › Hearth › Cooler screen.
# Then: opening it saved nothing.
CB="$BIN/hearth-cooler-screen-app"
CH=/tmp/cooler-home; rm -rf "$CH"; mkdir -p "$CH/.config/nimbus" "$CH/.local/bin" "$CH/run"
# The boards' picture: a sunset, made here (PNG by hand: no Pillow needed)
python3 - "$CH/sunset.png" <<'PY'
import math, struct, sys, zlib
w, h = 640, 480
rows = []
for y in range(h):
    r = bytearray([0])
    for x in range(w):
        d = math.hypot(x - 0.3 * w, y - 0.4 * h) / (0.75 * w)
        s = math.hypot(x - 0.62 * w, y - 0.55 * h) / 150.0
        a = [(255, 179, 107), (255, 122, 61), (107, 42, 62), (27, 16, 38)]
        t = min(d, 0.999) * 3
        i = int(t)
        f = t - i
        c = [int(a[i][k] + (a[i + 1][k] - a[i][k]) * f) for k in range(3)]
        if s < 1:
            g = (1 - s) ** 0.6
            c = [int(c[k] + ((255, 225, 176)[k] - c[k]) * g) for k in range(3)]
        r += bytes(c)
    rows.append(bytes(r))
raw = zlib.compress(b"".join(rows), 6)
def chunk(t, d):
    return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)
open(sys.argv[1], "wb").write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", raw) + chunk(b"IEND", b""))
PY
# Sunday, December 6, 10:53 (the pictures' clock is UTC)
NOW=1796554380
cat > /tmp/cooler-fix.json <<EOF
{"cpu": 42.2, "gpu": 55.0, "coolant": 30.0, "fans": 1150, "pump": 2400, "cpuUse": 41, "gpuUse": 72, "drive": 38.9,
 "weather": 5.0, "songTitle": "Embers", "songArtist": "Hearth trailer music", "songPos": 84, "songLen": 221,
 "ithil": "The coolant's a calm 86°F. Want me to start your Iron Horizon save?", "now": $NOW, "offsetMin": 0}
EOF
cat > /tmp/cooler-game.json <<EOF
{"cpu": 52.0, "gpu": 70.0, "coolant": 33.0, "fans": 1450, "pump": 2400, "cpuUse": 41, "gpuUse": 72, "vramUsed": 7.1,
 "vramTotal": 12, "fps": 144, "game": "Iron Horizon", "playedMin": 72, "screenWord": "on the TV", "now": $NOW, "offsetMin": 0}
EOF
cat > /tmp/cooler-screens.json <<'EOF'
[{"name": "HDMI-A-1", "model": "TCL 55S41CG", "enabled": true, "main": true, "position": {"x": 0, "y": 0}, "physical_size": {"width": 1210},
  "modes": [{"width": 3840, "height": 2160, "current": true}]},
 {"name": "DP-3", "model": "Corsair Nautilus II 360 RS LCD", "enabled": true, "cooler": true, "position": {"x": 4840, "y": 0},
  "modes": [{"width": 640, "height": 480, "current": true}]}]
EOF
echo '[{"name": "HDMI-A-1", "model": "TCL 55S41CG", "enabled": true, "main": true, "position": {"x": 0, "y": 0}}]' > /tmp/cooler-no-lcd.json
printf '{"face": "temps", "next": "clock", "nextIn": 8, "at": %s000}\n' "$(date +%s)" > /tmp/cooler-status.json
printf '{"error": "The cooler'"'"'s screen isn'"'"'t connected", "at": %s000}\n' "$(date +%s)" > /tmp/cooler-status-err.json
printf '{"on": true, "picture": "%s"}\n' "$CH/sunset.png" > "$CH/.config/nimbus/cooler-screen.json"
cp "$CH/.config/nimbus/cooler-screen.json" /tmp/cooler-conf-before.json
# A pretend Store copy for Settings (Settings › Hearth › Cooler screen looks for the Store's command)
printf '#!/bin/sh\nexit 0\n' > "$CH/.local/bin/hearth-cooler-screen-app"; chmod +x "$CH/.local/bin/hearth-cooler-screen-app"
CE="HOME=$CH XDG_CONFIG_HOME=$CH/.config XDG_DATA_HOME=$CH/.local/share XDG_STATE_HOME=$CH/.local/state TZ=UTC HEARTH_COOLER_SCREENS=/tmp/cooler-screens.json HEARTH_COOLER_STATUS=/tmp/cooler-status.json"

# Board 1: every face, as the cooler's screen shows it
for f in temps clock game picture music ithil; do
  fx=/tmp/cooler-fix.json; [ "$f" = game ] && fx=/tmp/cooler-game.json
  env $CE HEARTH_COOLER_FIXTURE=$fx "$CB" --face-png "$f" --out "$ROOT/shots/cooler-1-face-$f.png" || echo "::error title=cooler face $f::it didn't draw"
done
# Ithil's room (the Ithil room boards, docs/mockups/cooler-screen-ithil): both looks in both styles, her words in the
# bubble (board 1), evening (board 3's anime) and Faces › Ithil's preview at her desk with a job from Hearth AI (board 4)
sed 's/"now": [0-9]*/"now": 1796583600/' /tmp/cooler-fix.json > /tmp/cooler-evening.json
sed 's/"ithil": "[^"]*",/"ithilState": "awake", "ithilDoing": "Fix the Store list",/' /tmp/cooler-fix.json > /tmp/cooler-desk-fix.json
for lk in orange black; do for st in real anime; do
  mkdir -p "/tmp/cooler-ith-$lk-$st/nimbus"
  printf '{"on": true, "ithilLook": "%s", "ithilStyle": "%s"}\n' "$lk" "$st" > "/tmp/cooler-ith-$lk-$st/nimbus/cooler-screen.json"
  env $CE XDG_CONFIG_HOME="/tmp/cooler-ith-$lk-$st" HEARTH_COOLER_FIXTURE=/tmp/cooler-fix.json "$CB" --face-png ithil --out "$ROOT/shots/cooler-8-ithil-$lk-$st-says.png" || echo "::error title=cooler ithil $lk $st::it didn't draw"
  env $CE XDG_CONFIG_HOME="/tmp/cooler-ith-$lk-$st" HEARTH_COOLER_FIXTURE=/tmp/cooler-evening.json "$CB" --face-png ithil --out "$ROOT/shots/cooler-8-ithil-$lk-$st-evening.png" || echo "::error title=cooler ithil $lk $st evening::it didn't draw"
done; done
env $CE HEARTH_COOLER_FIXTURE=/tmp/cooler-desk-fix.json "$CB" --face-png ithil --out "$ROOT/shots/cooler-8-ithil-desk.png" || echo "::error title=cooler ithil desk::it didn't draw"
sed 's/"cpu": 42.2/"cpu": 90.0/; s/"coolant": 30.0/"coolant": 40.0/; s/"fans": 1150/"fans": 1850/' /tmp/cooler-fix.json > /tmp/cooler-hot.json
env $CE HEARTH_COOLER_FIXTURE=/tmp/cooler-hot.json "$CB" --face-png temps --hot --out "$ROOT/shots/cooler-1-face-hot.png" || echo "::error title=cooler hot face::it didn't draw"
for f in "$ROOT"/shots/cooler-1-face-*.png; do
  python3 -c 'import struct,sys; d=open(sys.argv[1],"rb").read(24); w,h=struct.unpack(">II",d[16:24]); sys.exit(0 if (w,h)==(640,480) else 1)' "$f" || echo "::error title=cooler face::$(basename "$f") isn't 640 x 480"
done

# Boards 2–6: the app's pages
cooler_pages() {
  sfx=$1
  # (at rest for 20 s, like the others: in 2 s one tick of the kernel's clock already reads as 0.5 %)
  SHOT_WAIT=3 run "cooler-2-faces$sfx" hearth-cooler-screen 20 env $CE HEARTH_COOLER_FIXTURE=/tmp/cooler-fix.json "$CB"
  run "cooler-3-temps$sfx" hearth-cooler-screen 0 env $CE HEARTH_COOLER_FIXTURE=/tmp/cooler-fix.json "$CB" --page temps
  run "cooler-3-picture$sfx" hearth-cooler-screen 0 env $CE HEARTH_COOLER_FIXTURE=/tmp/cooler-fix.json "$CB" --page picture
  run "cooler-8-ithil-page$sfx" hearth-cooler-screen 0 env $CE HEARTH_COOLER_FIXTURE=/tmp/cooler-desk-fix.json "$CB" --page ithil
  run "cooler-6-about$sfx" hearth-cooler-screen 0 env $CE HEARTH_COOLER_FIXTURE=/tmp/cooler-fix.json "$CB" --page about
  run "cooler-4-playing$sfx" hearth-cooler-screen 0 env $CE HEARTH_COOLER_FIXTURE=/tmp/cooler-game.json "$CB" --page playing
  run "cooler-5-warnings$sfx" hearth-cooler-screen 0 env $CE HEARTH_COOLER_FIXTURE=/tmp/cooler-fix.json "$CB" --page warnings
  run "cooler-6-screen$sfx" hearth-cooler-screen 0 env $CE HEARTH_COOLER_FIXTURE=/tmp/cooler-fix.json HEARTH_COOLER_SCREENS=/tmp/cooler-no-lcd.json HEARTH_COOLER_STATUS=/tmp/cooler-status-err.json "$CB" --page screen
  # Steam's Game Mode with Hearth's gamescope stopped (the session went back to the regular one): why, and Try again;
  # "Show the cooler screen in Game Mode" below it
  run "cooler-6-screen-gamemode$sfx" hearth-cooler-screen 0 env $CE HEARTH_COOLER_FIXTURE=/tmp/cooler-fix.json HEARTH_COOLER_STATUS=/tmp/cooler-status-gm.json "$CB" --page screen
}
printf '{"face": "temps", "gameMode": true, "gamescopeFailed": true, "error": "Dark in Game Mode: Hearth\x27s gamescope stopped Game Mode (Dec 18, 3:12 AM: ended right after starting (code 1)), so Game Mode uses the regular one", "at": %s000}\n' "$(date +%s)" > /tmp/cooler-status-gm.json
python3 -c 'import json; json.load(open("/tmp/cooler-status-gm.json"))'
cooler_pages ""
run cooler-7-settings hearth-settings 0 env $CE PATH="$CH/.local/bin:$PATH" "$BIN/hearth-settings-app" --page cooler-screen
swaymsg output HEADLESS-1 scale 1.5 >/dev/null 2>&1; sleep 0.5
cooler_pages "-150"
run cooler-7-settings-150 hearth-settings 0 env $CE PATH="$CH/.local/bin:$PATH" "$BIN/hearth-settings-app" --page cooler-screen
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; sleep 0.3

cmp -s "$CH/.config/nimbus/cooler-screen.json" /tmp/cooler-conf-before.json && echo "::notice title=cooler screen::opening it saved nothing" || echo "::error title=cooler screen::opening it changed cooler-screen.json"

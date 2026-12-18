# Hearth › Rooms (docs/ROOMS.md, mockup docs/mockups/rooms/4-change.png): the rooms of the mockup (Desk, Couch, Away,
# Game, Night) from an example activities.json in a throwaway config folder, Couch picked; nothing of the runner's is
# written. (This file was Couch, Desk and Away, Firehold on Plasma's, which went with KDE Plasma on Dec 10, 2026.)
ROOMS_CFG=$(mktemp -d)
mkdir -p "$ROOMS_CFG/nimbus"
cat > "$ROOMS_CFG/nimbus/activities.json" <<'JSON'
{"current": "couch",
 "act:default": {"name": "Desk", "icon": "display", "line": "Mouse and keyboard", "color": "#ff8a3d", "order": -1},
 "act:couch": {"name": "Couch", "icon": "couch", "line": "TV · controller", "color": "#f2b01e", "order": 1, "screen": "HDMI-A-2",
               "sink": "alsa_output.hdmi", "reach": "family", "night": true, "opens": ["steam.desktop", "hearth-music.desktop"],
               "auto": {"controller": true, "tv": true, "time": ""},
               "pins": ["org.gnome.Nautilus.desktop", "firefox.desktop"], "ask": "ask", "quick": true,
               "through": [{"kind": "person", "name": "Mom"}, {"kind": "person", "name": "Dad"}, {"kind": "app", "id": "Discord", "name": "Discord", "mentions": true}, {"kind": "app", "id": "Hearth Helper", "name": "Hearth Helper"}],
               "rules": [{"when": "controller", "on": true}, {"when": "tv", "on": true}, {"when": "game", "on": false},
                         {"when": "time", "on": false, "from": "19:00", "days": [5, 6]}, {"when": "wifi", "on": false, "ssid": "Home 5G"}],
               "look": {"look": {"look": "glass"}, "accent": {"accent": "#f2b01e"}, "appMenu": {"appMenu": "tiles"}, "text": {"fontFamily": "Inter", "textScale": 1.5}}},
 "act:away": {"name": "Away", "icon": "car", "line": "Phone and laptop", "color": "#16b97a", "order": 2},
 "act:game": {"name": "Game", "icon": "pad", "line": "Game Mode", "color": "#e8344e", "order": 3},
 "act:night": {"name": "Night", "icon": "moon", "line": "Quiet and warm", "color": "#8b5cf6", "order": 4}}
JSON
# desk-05's Its own desktop: five blocks on Couch's desktop, one page (the one block format, blocks.json)
cat > "$ROOMS_CFG/nimbus/blocks.json" <<'JSON'
{"b:couch|desktop|continue": {"kind": "continue", "x": 0, "y": 0, "w": 5, "h": 4}, "b:couch|desktop|clock": {"kind": "clock", "x": 5, "y": 0, "w": 4, "h": 3},
 "b:couch|desktop|weather": {"kind": "weather", "x": 9, "y": 0, "w": 3, "h": 2}, "b:couch|desktop|friends": {"kind": "friends", "x": 9, "y": 2, "w": 3, "h": 3},
 "b:couch|desktop|music": {"kind": "media", "x": 0, "y": 4, "w": 5, "h": 2}, "s:couch|desktop": {"pages": 1}}
JSON
run settings-rooms-1 hearth-settings 0 env XDG_CONFIG_HOME="$ROOMS_CFG" HEARTH_ACTIVITIES_JSON="$ROOMS_CFG/nimbus/activities.json" "$BIN/hearth-settings-app" --page rooms
SHOT_WAIT=8 run settings-rooms-2-walks-in hearth-settings 0 env XDG_CONFIG_HOME="$ROOMS_CFG" HEARTH_ACTIVITIES_JSON="$ROOMS_CFG/nimbus/activities.json" "$BIN/hearth-settings-app" --page rooms --press "right down down down down down down down down down"
# below the fold: Who can reach you, Picture and sound, Walks you in when; then Its own look (desk-05)
SHOT_WAIT=8 run settings-rooms-3-reach hearth-settings 0 env XDG_CONFIG_HOME="$ROOMS_CFG" HEARTH_ACTIVITIES_JSON="$ROOMS_CFG/nimbus/activities.json" "$BIN/hearth-settings-app" --page rooms --press "right $(printf 'down %.0s' $(seq 1 18))"
# (one press every 250 ms after 0.9 s: 34 presses need about 10 s, 52 about 14 s; at 8 s both stopped on the Wi-Fi rule)
SHOT_WAIT=13 run settings-rooms-4-look hearth-settings 0 env XDG_CONFIG_HOME="$ROOMS_CFG" HEARTH_ACTIVITIES_JSON="$ROOMS_CFG/nimbus/activities.json" "$BIN/hearth-settings-app" --page rooms --press "right $(printf 'down %.0s' $(seq 1 38))"
SHOT_WAIT=18 run settings-rooms-5-look-all hearth-settings 0 env XDG_CONFIG_HOME="$ROOMS_CFG" HEARTH_ACTIVITIES_JSON="$ROOMS_CFG/nimbus/activities.json" "$BIN/hearth-settings-app" --page rooms --press "right $(printf 'down %.0s' $(seq 1 56))"

# ---- Rooms, fully customizable (docs/mockups/rooms-fully-custom, checklist rooms-fully-custom.md): the four boards, at
# 1920x1080 100 % (rf-*), 150 % (rf15-*) and on a 1280x800 handheld (rfh-*). Couch with settings of its own, the one
# rule list, Desk/Couch/Game/Night/Away in order with their colours.
cat > "$ROOMS_CFG/nimbus/activities.json" <<'JSON'
{"current": "default",
 "act:default": {"name": "Desk", "icon": "display", "line": "Mouse and keyboard", "color": "#ff8a3d", "order": -1, "wallpaper": "builtin:blue-hour", "look": {"wallpaper": {"wallpaper": "builtin:blue-hour"}}, "vpn": {"on": true, "name": "Work (WireGuard)"}},
 "act:couch": {"name": "Couch", "icon": "couch", "line": "TV and controller", "color": "#f2b01e", "order": 1, "screen": "HEADLESS-1", "sink": "alsa_output.hdmi", "reach": "family",
               "through": [{"kind": "person", "name": "Mom"}, {"kind": "person", "name": "Dad"}, {"kind": "app", "id": "Discord", "name": "Discord", "mentions": true}, {"kind": "person", "name": "Sam"}],
               "opens": ["steam.desktop"], "pins": ["steam.desktop", "firefox.desktop"], "power": "performance", "night": true,
               "look": {"look": {"look": "glass", "subTheme": "firelight"}, "accent": {"accent": "#f2b01e"}, "wallpaper": {"wallpaper": "anim:ember"}, "layout": {"barLayout": "liquid"},
                        "glass": {"glassMaterial": "on", "glassBlur": 60, "panelGlass": 0.4}, "bar": {"barEdge": "bottom", "barStyle": "large", "barSize": 56}, "dock": {"dockFloat": true},
                        "dockIcons": {"dockIconSize": 64, "dockGrow": true}, "appMenu": {"appMenu": "tiles"}, "quick": {"quickHidden": []}, "text": {"textScale": 1.5},
                        "night": {"nightLight": true, "nightFrom": "21:00", "nightTemp": 3400}, "sleep": {"screenOffMinutes": 0, "sleepMinutes": 0}, "controller": {"pointerSpeed": 1.3}},
               "display": {"w": 3840, "h": 2160, "r": 120}, "scale": 200, "mic": "alsa_input.headset", "notify": {"sound": "soft", "gamesQuiet": true}, "cursor": {"theme": "Adwaita", "size": 48},
               "controller": {"mode": "mouse"}, "shortcuts": [{"keys": "W-g", "app": "steam.desktop"}, {"keys": "W-m", "app": "firefox.desktop"}, {"keys": "W-S-t", "app": "firefox.desktop"}],
               "defaults": {"video": "firefox.desktop"}, "vpn": {"on": false, "name": ""}},
 "act:game": {"name": "Game", "icon": "pad", "line": "Game Mode", "color": "#e8344e", "order": 2, "reach": "none", "power": "performance", "look": {"look": {"look": "gaming"}, "layout": {"barLayout": "liquid"}}, "controller": {"mode": "steam"}},
 "act:night": {"name": "Night", "icon": "moon", "line": "Quiet and warm", "color": "#8b5cf6", "order": 3, "reach": "family", "power": "power-saver", "sink": "bt.sony", "look": {"look": {"look": "hearth-light"}, "wallpaper": {"wallpaper": "builtin:stars"}, "text": {"textScale": 1.25}}},
 "act:away": {"name": "Away", "icon": "car", "line": "Phone and laptop", "color": "#16b97a", "order": 4, "power": "power-saver", "sink": "laptop", "look": {"wallpaper": {"wallpaper": "builtin:plain"}, "bar": {"barEdge": "top", "barStyle": "small"}, "sleep": {"screenOffMinutes": 3, "sleepMinutes": 15}}, "vpn": {"on": true, "name": "Home (WireGuard)"}},
 "rules": [{"id": "g", "room": "game", "on": true, "when": "app", "app": "", "then": "just", "out": true},
           {"id": "tv", "room": "couch", "on": true, "when": "screen", "screen": "HDMI-A-2", "how": "on", "then": "ask", "out": true, "also": [{"when": "time", "from": "17:00"}, {"when": "place", "place": "Home"}]},
           {"id": "pad", "room": "couch", "on": true, "when": "controller", "which": "An Xbox controller", "then": "ask", "out": false},
           {"id": "away", "room": "away", "on": true, "when": "wifi", "ssid": "Home 5G", "off": true, "also": [{"when": "power", "plugged": false}], "then": "tell", "out": true},
           {"id": "night", "room": "night", "on": true, "when": "time", "days": [1, 2, 3, 4, 5], "from": "22:30", "until": "07:00", "then": "ask", "out": true},
           {"id": "sony", "room": "night", "on": false, "when": "device", "device": "Sony headphones", "also": [{"when": "time", "from": "21:00"}], "then": "tell"},
           {"id": "lg", "room": "default", "on": true, "when": "screen", "screen": "DP-1", "how": "plugged", "then": "tell", "out": true},
           {"id": "work", "room": "default", "on": true, "when": "time", "days": [1, 2, 3, 4, 5], "from": "08:00", "until": "18:00", "also": [{"when": "place", "place": "Home"}], "then": "just", "out": true}],
 "switching": {"on": true, "places": {"Home": ["Home 5G"]}}}
JSON
rf() { # name scale size view [room] [row]
  swaymsg output HEADLESS-1 mode "$3" >/dev/null 2>&1 || swaymsg output HEADLESS-1 resolution "$3" >/dev/null 2>&1 || true
  swaymsg output HEADLESS-1 scale "$2" >/dev/null 2>&1; sleep 0.4
  SHOT_WAIT=4 run "$1" hearth-settings 0 env XDG_CONFIG_HOME="$ROOMS_CFG" HEARTH_ACTIVITIES_JSON="$ROOMS_CFG/nimbus/activities.json" HEARTH_ROOMS_VIEW="$4" HEARTH_ROOMS_ROOM="${5:-}" HEARTH_ROOMS_ROW="${6:-}" "$BIN/hearth-settings-app" --page rooms
}
for v in "rf 1 1920x1080" "rf15 1.5 1920x1080" "rfh 1 1280x800"; do
  set -- $v
  rf "$1-4-overview" "$2" "$3" ""
  rf "$1-1-settings" "$2" "$3" room couch
  rf "$1-1-every" "$2" "$3" every
  rf "$1-2-editor" "$2" "$3" editor couch
  rf "$1-3-rules" "$2" "$3" rules
done
rf rf-1-row-display 1 1920x1080 room couch display
rf rf-1-row-shortcuts 1 1920x1080 room couch shortcuts
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; swaymsg output HEADLESS-1 mode 1920x1080 >/dev/null 2>&1 || true
rm -rf "$ROOMS_CFG"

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
rm -rf "$ROOMS_CFG"

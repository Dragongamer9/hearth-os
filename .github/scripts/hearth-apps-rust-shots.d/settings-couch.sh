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
               "auto": {"controller": true, "tv": true, "time": ""}},
 "act:away": {"name": "Away", "icon": "car", "line": "Phone and laptop", "color": "#16b97a", "order": 2},
 "act:game": {"name": "Game", "icon": "pad", "line": "Game Mode", "color": "#e8344e", "order": 3},
 "act:night": {"name": "Night", "icon": "moon", "line": "Quiet and warm", "color": "#8b5cf6", "order": 4}}
JSON
run settings-rooms-1 hearth-settings 0 env XDG_CONFIG_HOME="$ROOMS_CFG" HEARTH_ACTIVITIES_JSON="$ROOMS_CFG/nimbus/activities.json" "$BIN/hearth-settings-app" --page rooms
SHOT_WAIT=8 run settings-rooms-2-walks-in hearth-settings 0 env XDG_CONFIG_HOME="$ROOMS_CFG" HEARTH_ACTIVITIES_JSON="$ROOMS_CFG/nimbus/activities.json" "$BIN/hearth-settings-app" --page rooms --press "right down down down down down down down down down"
rm -rf "$ROOMS_CFG"

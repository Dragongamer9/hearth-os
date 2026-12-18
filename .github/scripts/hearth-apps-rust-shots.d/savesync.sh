# Settings › Your devices › Saves (cats/savesync.rs, the same page as Mantel's SetSaveSync.qml): what
# hearth-link-settings saves-status would answer on a laptop whose saves sync with the desktop (a game with two
# different saves to pick from, one waiting, one synced, every device's row), and with the desktop asleep (its words
# and Try again), at 100 % and 150 %.
SV=/tmp/savesync-shots; rm -rf "$SV"; mkdir -p "$SV/ok" "$SV/off" "$SV/home"
NOW=$(($(date +%s) * 1000))
cat > "$SV/ok/hearth-link-settings-saves-status.json" <<JSON
{"on": true, "readable": true, "defaulted": true, "holderId": "aa11", "looking": false, "problem": null,
 "holder": {"id": "aa11", "name": "chris-hearth", "me": false, "online": true}, "liveError": null,
 "last": {"at": $((NOW - 240000)), "online": true, "error": null},
 "candidates": [{"id": "aa11", "name": "chris-hearth"}, {"id": "bb22", "name": "dad-hearth"}],
 "devices": [{"id": "aa11", "name": "chris-hearth", "me": true, "at": $((NOW - 240000)), "pending": 0, "conflicts": 0},
             {"id": "cc33", "name": "chris-hearth-laptop", "at": $((NOW - 240000)), "pending": 1, "conflicts": 1},
             {"id": "dd44", "name": "chris-hearth-legiongo", "at": $((NOW - 7200000)), "pending": 0, "conflicts": 0}],
 "games": [{"id": "steam:1091500", "title": "Cyberpunk 2077", "state": "conflict", "conflict": {"local": {"at": $((NOW - 600000)), "size": 8800000}, "server": {"at": $((NOW - 86400000)), "size": 8600000, "fromName": "chris-hearth-legiongo"}}},
           {"id": "emu:dolphin", "title": "Dolphin (GameCube and Wii)", "state": "pending", "why": null},
           {"id": "gog:1207658924", "title": "The Witcher 3", "state": "synced", "at": $((NOW - 240000)), "from": "chris-hearth"}],
 "elsewhere": 4, "syncing": false}
JSON
cat > "$SV/off/hearth-link-settings-saves-status.json" <<JSON
{"on": true, "readable": true, "defaulted": true, "holderId": "aa11", "looking": false, "problem": null,
 "holder": {"id": "aa11", "name": "chris-hearth", "me": false, "online": false},
 "liveError": "chris-hearth isn't answering. It may be asleep or off: Hearth wakes it when there's a save to send",
 "last": {"at": $((NOW - 900000)), "online": false}, "candidates": [{"id": "aa11", "name": "chris-hearth"}], "devices": null,
 "games": [{"id": "steam:620", "title": "Portal 2", "state": "pending", "why": "Not sent yet: chris-hearth didn't wake up. If it's set to wake from the network, try again in a minute"}],
 "elsewhere": 0, "syncing": false}
JSON
SE="HOME=$SV/home XDG_CONFIG_HOME=$SV/home/.config XDG_STATE_HOME=$SV/home/.local/state"
run savesync-settings hearth-settings 0 env $SE HEARTH_JOB_FIXTURES="$SV/ok" "$BIN/hearth-settings-app" --page saves-sync
run savesync-settings-asleep hearth-settings 0 env $SE HEARTH_JOB_FIXTURES="$SV/off" "$BIN/hearth-settings-app" --page saves-sync
swaymsg output HEADLESS-1 scale 1.5 >/dev/null 2>&1; sleep 0.5
run savesync-settings-150 hearth-settings 0 env $SE HEARTH_JOB_FIXTURES="$SV/ok" "$BIN/hearth-settings-app" --page saves-sync
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; sleep 0.3

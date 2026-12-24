# Settings › Hearth › Firebox (cats/firebox.rs, the same page as Mantel's SetFirebox.qml) and Personalization › Glass's
# Use Firebox: what hearth-your-desktop would answer on a laptop on Firebox (the light blur, it has a battery) and on
# a PC that fell back to stock labwc after Firebox stopped twice (Try Firebox again shown), at 100 % and 150 %. Then:
# opening them saved nothing (red flag 9).
FB=/tmp/firebox-shots; rm -rf "$FB"; mkdir -p "$FB/on" "$FB/fell" "$FB/runoff" "$FB/setup" "$FB/home/.config/nimbus"
# a throwaway home's session.conf with no Firebox line (the default), copied in whole
printf 'NIMBUS_START_MODE=desktop\n' > /tmp/firebox-conf-before
cp /tmp/firebox-conf-before "$FB/home/.config/nimbus/session.conf"
cat > "$FB/on/hearth-your-desktop-status.json" <<'JSON'
{"wm": "labwc", "wmNow": "firebox", "firebox": true, "fireboxPref": "default", "fireboxHere": true, "fireboxFails": 0,
 "fireboxPaused": false, "fireboxFallback": null, "fireboxLight": {"light": true, "why": "battery"}, "notices": [], "notice": null}
JSON
cat > "$FB/fell/hearth-your-desktop-status.json" <<'JSON'
{"wm": "labwc", "wmNow": "labwc", "firebox": true, "fireboxPref": "default", "fireboxHere": true, "fireboxFails": 1,
 "fireboxPaused": false, "fireboxFallback": {"kind": "crashed", "why": "Firebox stopped twice within a few minutes"},
 "fireboxLight": {"light": false, "why": ""}, "notices": [], "notice": null}
JSON
# The owner's PC, Dec 12, 2026: Firebox running, the setting off: the switch shows on (live) and says so.
cat > "$FB/runoff/hearth-your-desktop-status.json" <<'JSON'
{"wm": "labwc", "wmNow": "firebox", "firebox": false, "fireboxPref": "off", "fireboxHere": true, "fireboxFails": 0,
 "fireboxPaused": false, "fireboxFallback": null, "fireboxLight": {"light": false, "why": ""}, "notices": [], "notice": null}
JSON
# An HP Chromebook, Dec 24, 2026: the Store's Session is here, sign-in was never set up: it says so, with the button.
cat > "$FB/setup/hearth-your-desktop-status.json" <<'JSON'
{"wm": "labwc", "wmNow": "labwc", "firebox": true, "fireboxPref": "default", "fireboxHere": true, "fireboxFails": 0,
 "fireboxPaused": false, "fireboxFallback": null, "fireboxLight": null, "sessionSetup": "setup", "notices": [], "notice": null}
JSON
FE="HOME=$FB/home XDG_CONFIG_HOME=$FB/home/.config XDG_STATE_HOME=$FB/home/.local/state"
run firebox-settings-on hearth-settings 0 env $FE HEARTH_JOB_FIXTURES="$FB/on" "$BIN/hearth-settings-app" --page firebox
run firebox-settings-running-set-off hearth-settings 0 env $FE HEARTH_JOB_FIXTURES="$FB/runoff" "$BIN/hearth-settings-app" --page firebox
run firebox-settings-fell-back hearth-settings 0 env $FE HEARTH_JOB_FIXTURES="$FB/fell" "$BIN/hearth-settings-app" --page firebox
run firebox-settings-set-up hearth-settings 0 env $FE HEARTH_JOB_FIXTURES="$FB/setup" "$BIN/hearth-settings-app" --page firebox
run firebox-glass-fell-back hearth-settings 0 env $FE HEARTH_JOB_FIXTURES="$FB/fell" "$BIN/hearth-settings-app" --page glass
swaymsg output HEADLESS-1 scale 1.5 >/dev/null 2>&1; sleep 0.5
run firebox-settings-fell-back-150 hearth-settings 0 env $FE HEARTH_JOB_FIXTURES="$FB/fell" "$BIN/hearth-settings-app" --page firebox
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; sleep 0.3
cmp -s "$FB/home/.config/nimbus/session.conf" /tmp/firebox-conf-before && echo "::notice title=firebox settings::opening it saved nothing" || echo "::error title=firebox settings::opening it changed session.conf"

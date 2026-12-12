# Settings › Hearth › Trivet (cats/trivet.rs; board 5 of docs/mockups/trivet, checklist docs/mockups/checklists/trivet.md):
# Trivet's settings in a made-up home with Trivet "installed" (a stand-in command in ~/.local/bin) and what Trivet last saw
# of the three sites (sites.json, fresh), at 100 % and 150 %. Then: opening it saved nothing. Trivet's own window is
# pictured by trivet.yml.
TH=/tmp/trivet-home; rm -rf "$TH"; mkdir -p "$TH/.config/nimbus" "$TH/.local/bin" "$TH/.local/state/hearth-trivet"
printf '#!/bin/sh\nexit 0\n' > "$TH/.local/bin/hearth-trivet"; chmod +x "$TH/.local/bin/hearth-trivet"
now=$(( $(date +%s) * 1000 ))
cat > "$TH/.local/state/hearth-trivet/sites.json" <<EOF2
{"at": $now, "sites": {"claude": {"signedIn": true, "box": true, "checked": $(( now - 120000 )), "ok": true, "why": "works"},
 "chatgpt": {"signedIn": true, "box": true, "checked": $(( now - 120000 )), "ok": true, "why": "works"},
 "grok": {"signedIn": true, "box": true, "checked": $(( now - 120000 )), "ok": true, "why": "works"}}, "readersSerial": 1, "problem": null}
EOF2
printf '{"layout": "side", "rulesUpdated": %s, "rulesFrom": "/home/d/hearth-os/CLAUDE.md"}\n' "$(( now - 600000 ))" > "$TH/.config/nimbus/trivet.json"
cp "$TH/.config/nimbus/trivet.json" /tmp/trivet-conf-before.json
TE="HOME=$TH XDG_CONFIG_HOME=$TH/.config XDG_DATA_HOME=$TH/.local/share XDG_STATE_HOME=$TH/.local/state TZ=UTC"
run trivet-5-settings hearth-settings 0 env $TE PATH="$TH/.local/bin:$PATH" "$BIN/hearth-settings-app" --page trivet
swaymsg output HEADLESS-1 scale 1.5 >/dev/null 2>&1; sleep 0.5
run trivet-5-settings-150 hearth-settings 0 env $TE PATH="$TH/.local/bin:$PATH" "$BIN/hearth-settings-app" --page trivet
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; sleep 0.3
cmp -s "$TH/.config/nimbus/trivet.json" /tmp/trivet-conf-before.json && echo "::notice title=trivet settings::opening it saved nothing" || echo "::error title=trivet settings::opening it changed trivet.json"

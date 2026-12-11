# Hearth Helper's first window (hosts/hearth-ui/apps/helper window.rs; the approved boards docs/mockups/hearth-helper
# are NOT what this pictures yet: none of their checklist is ticked by it). A made-up home: changes allowed, the Claude
# app and Claude Code there, a few changes in What the helper changed (one taken back, one a command). 1 as it is
# with things in it (measured at rest); 2 a new PC with nothing; 3 a list that can't be read. Then: opening it wrote
# nothing, and the helper's own commands work on the made-up home (Undo puts Steam's file back).
# Sourced by hearth-apps-rust-test.sh inside its headless screen; run() pictures each one.
HH=/tmp/helper-home; rm -rf "$HH"; mkdir -p "$HH/.config/Claude" "$HH/.local/share/Steam/config" "$HH/.local/share/Steam/steamapps"
HB="$BIN/hearth-helper"
HENV="HOME=$HH XDG_CONFIG_HOME=$HH/.config XDG_DATA_HOME=$HH/.local/share XDG_STATE_HOME=$HH/.local/state"
printf '%s\n' '{"numStartups": 3}' > "$HH/.claude.json"
printf '"InstallConfigStore"\n{\n\t"Software"\n\t{\n\t\t"Valve"\n\t\t{\n\t\t\t"Steam"\n\t\t\t{\n\t\t\t\t"CompatToolMapping"\n\t\t\t\t{\n\t\t\t\t\t"1245620"\n\t\t\t\t\t{\n\t\t\t\t\t\t"name"\t\t"proton_8"\n\t\t\t\t\t\t"config"\t\t""\n\t\t\t\t\t\t"priority"\t\t"250"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n' > "$HH/.local/share/Steam/config/config.vdf"
printf '"AppState"\n{\n\t"appid"\t\t"1245620"\n\t"name"\t\t"ELDEN RING"\n}\n' > "$HH/.local/share/Steam/steamapps/appmanifest_1245620.acf"
hsay() { echo "::notice title=helper::$1"; }
hbad() { echo "::error title=helper::$1"; }
# its own commands, on the made-up home
env $HENV "$HB" allow on >/tmp/helper-allow.json 2>&1 || hbad "allow on failed: $(cat /tmp/helper-allow.json | tr '\n' ' ')"
env $HENV "$HB" setup-claude >/tmp/helper-claude.json 2>&1 || hbad "setup-claude failed"
grep -q '"hearth-helper"' "$HH/.config/Claude/claude_desktop_config.json" 2>/dev/null && grep -q '"numStartups": *3' "$HH/.claude.json" && grep -q hearth-part "$HH/.claude.json" && hsay "setup-claude added its entry to both of Claude's files and kept what was there" || hbad "setup-claude: $(cat /tmp/helper-claude.json | tr '\n' ' ' | cut -c1-600)"
env $HENV "$HB" run steam_set_proton '{"app": "1245620", "tool": "proton_10", "why": "Elden Ring stops right after Play"}' >/tmp/helper-set.json 2>&1 || hbad "steam_set_proton failed: $(cat /tmp/helper-set.json | tr '\n' ' ' | cut -c1-600)"
env $HENV "$HB" run run_command '{"command": "ls ~/.local/share/Steam/steamapps | head -3", "why": "which games are installed"}' >/tmp/helper-cmd.json 2>&1 || hbad "run_command failed: $(cat /tmp/helper-cmd.json | tr '\n' ' ' | cut -c1-600)"
grep -q 'appmanifest_1245620' /tmp/helper-cmd.json && hsay "run_command ran and gave back what it printed" || hbad "run_command's output: $(cat /tmp/helper-cmd.json | tr '\n' ' ' | cut -c1-600)"
env $HENV "$HB" run run_command '{"command": "sudo reboot", "why": "x"}' >/tmp/helper-no.json 2>&1 && hbad "run_command ran sudo" || hsay "run_command refused sudo: $(cat /tmp/helper-no.json | tr '\n' ' ' | cut -c1-200)"
env $HENV "$HB" run steam_set_proton '{"app": "1245620", "tool": "proton_experimental", "why": "try the newest one"}' >/dev/null 2>&1
id=$(env $HENV "$HB" changes | python3 -c 'import json,sys; c=json.load(sys.stdin)["changes"]; print(next(x["id"] for x in c if "proton_experimental" in x["what"]))')
env $HENV "$HB" undo "$id" >/tmp/helper-undo.json 2>&1 || hbad "undo failed: $(cat /tmp/helper-undo.json | tr '\n' ' ' | cut -c1-600)"
grep -q '"proton_10"' "$HH/.local/share/Steam/config/config.vdf" && hsay "Undo put Steam's file back to what it was before that change (proton_10)" || hbad "after Undo, Steam's file: $(tr '\n\t' '  ' < "$HH/.local/share/Steam/config/config.vdf" | cut -c1-400)"
before=$(cd "$HH" && find . -type f ! -name '*.lock' -exec md5sum {} + | sort | md5sum)
run helper-1-window hearth-helper 20 env $HENV "$HB"
after=$(cd "$HH" && find . -type f ! -name '*.lock' -exec md5sum {} + | sort | md5sum)
[ "$before" = "$after" ] && hsay "opening the window wrote nothing" || hbad "opening the window changed a file in the home folder"
# a new PC: nothing allowed, no Claude, nothing changed
HN=/tmp/helper-new; rm -rf "$HN"; mkdir -p "$HN"
run helper-2-new-pc hearth-helper 0 env HOME=$HN XDG_CONFIG_HOME=$HN/.config XDG_DATA_HOME=$HN/.local/share XDG_STATE_HOME=$HN/.local/state "$HB"
[ -z "$(find "$HN" -type f ! -name '*.lock' | head -1)" ] && hsay "on a new PC, opening it made no files" || hbad "on a new PC, opening it made: $(find "$HN" -type f | head -5 | tr '\n' ' ')"
# a list that can't be read: said, never shown as empty
HU=/tmp/helper-unreadable; rm -rf "$HU"; mkdir -p "$HU/.local/share/nimbus/helper"
printf '{ not a list' > "$HU/.local/share/nimbus/helper/changes.json"
run helper-3-unreadable hearth-helper 0 env HOME=$HU XDG_CONFIG_HOME=$HU/.config XDG_DATA_HOME=$HU/.local/share XDG_STATE_HOME=$HU/.local/state "$HB"
# the yes/no the helper opens before what could stop the PC starting (tools/ask.rs); pictured, never answered here
printf '%s' '{"what": "This changes how the PC starts.", "detail": "grub-install /dev/nvme0n1 && update-grub", "ai": "Claude", "seconds": 180}' > /tmp/helper-ask.json
run helper-4-ask hearth-helper 0 env $HENV "$HB" ask /tmp/helper-ask.json
# what has its own tool says which, and runs nothing
env $HENV "$HB" run run_command '{"command": "systemctl reboot", "why": "x"}' >/tmp/helper-pw.json 2>&1 && hbad "run_command ran a restart" || hsay "run_command pointed a restart at the power tool: $(cat /tmp/helper-pw.json | tr '\n' ' ' | cut -c1-160)"

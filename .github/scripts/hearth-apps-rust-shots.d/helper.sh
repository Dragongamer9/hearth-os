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
# ChatGPT and Grok Build (ai_setup.rs; the owner, Dec 18, 2026: "ANYthing that you can do with the helper GPT can do it
# as well"). ChatGPT's file as the ChatGPT app rewrote it on the owner's PC that day: it works, but says Claude. The
# helper must call it connected, say what to put right, and Connect must fix only Hearth's lines.
mkdir -p "$HH/.codex" "$HH/.grok" "$HH/.local/bin"
ln -sf "$HB" "$HH/.local/bin/hearth-helper"
cat > "$HH/.codex/config.toml" <<'TOML'
model = "gpt-5.2-codex"

[mcp_servers.hearth-helper]
command = "/bin/sh"
args = [
    "-c",
    'exec "$(/usr/libexec/hearth/hearth-part path hearth-helper /usr/libexec/hearth/apps/hearth-helper)" connector',
]

[mcp_servers.hearth-helper.env]
HEARTH_HELPER_AI = "Claude"

[projects."/home/chris/hearth-os"]
trust_level = "trusted"
TOML
st=$(env $HENV "$HB" setup-chatgpt status 2>&1)
echo "$st" | python3 -c 'import json,sys; a=json.load(sys.stdin)["apps"][0]; sys.exit(0 if a["connected"] and a["named"] == "Claude" and "Claude" in (a["fix"] or "") else 1)' \
  && hsay "ChatGPT's reformatted file reads as connected, naming Claude, with a fix offered: $(echo "$st" | tr '\n' ' ' | cut -c1-500)" \
  || hbad "ChatGPT's reformatted file: $(echo "$st" | tr '\n' ' ' | cut -c1-700)"
run helper-5-chatgpt-needs-fix hearth-helper 0 env $HENV "$HB"
run helper-6-settings-chatgpt-needs-fix hearth-settings 0 env $HENV "$BIN/hearth-settings-app" --page hearth-helper
env $HENV "$HB" setup-chatgpt >/tmp/helper-gpt.json 2>&1
env $HENV "$HB" setup-grok >/tmp/helper-grok.json 2>&1
head -1 "$HH/.codex/config.toml" | grep -qx 'model = "gpt-5.2-codex"' && grep -q 'trust_level = "trusted"' "$HH/.codex/config.toml" && grep -q 'HEARTH_HELPER_AI = "ChatGPT"' "$HH/.codex/config.toml" && ! grep -q '"Claude"' "$HH/.codex/config.toml" && [ -f "$HH/.codex/config.toml.bak" ] \
  && hsay "Connect put ChatGPT's entry right and kept the rest (and a .bak): $(cat /tmp/helper-gpt.json | tr '\n' ' ' | cut -c1-300)" \
  || hbad "setup-chatgpt: $(cat /tmp/helper-gpt.json | tr '\n' ' ' | cut -c1-400) file: $(tr '\n' '|' < "$HH/.codex/config.toml" | cut -c1-600)"
grep -q 'HEARTH_HELPER_AI = "Grok"' "$HH/.grok/config.toml" && hsay "Grok Build connected" || hbad "setup-grok: $(cat /tmp/helper-grok.json | tr '\n' ' ' | cut -c1-400)"
# the connector itself, as ChatGPT's app starts it: tools/list and a call, with ChatGPT's own name for itself
printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"codex-mcp-client","version":"1"}}}' '{"jsonrpc":"2.0","method":"notifications/initialized"}' '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"pc_facts","arguments":{}}}' \
  | env $HENV HEARTH_HELPER_AI=ChatGPT timeout 20 "$HB" connector > /tmp/helper-mcp.txt 2>/tmp/helper-mcp.err
python3 - /tmp/helper-mcp.txt <<'PY' && hsay "ChatGPT's connector: $(cat /tmp/helper-mcp.sum)" || hbad "ChatGPT's connector: $(head -c 600 /tmp/helper-mcp.txt) $(head -c 300 /tmp/helper-mcp.err)"
import json, sys
lines = [json.loads(l) for l in open(sys.argv[1]) if l.strip()]
assert len(lines) == 3, lines
tools = lines[1]["result"]["tools"]
assert len(tools) > 20 and all(t["inputSchema"]["type"] == "object" for t in tools)
assert lines[2]["result"]["isError"] is False
open("/tmp/helper-mcp.sum", "w").write("%d tools listed, pc_facts answered" % len(tools))
PY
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
# Settings › Hearth › Hearth Helper with all three AIs connected, and both at 150 % (red flag 16)
run helper-7-settings hearth-settings 0 env $HENV "$BIN/hearth-settings-app" --page hearth-helper
was=$(swaymsg -t get_outputs | python3 -c 'import json,sys; o=json.load(sys.stdin)[0]; m=o.get("current_mode") or {}; print("%sx%s %s" % (m.get("width", 1280), m.get("height", 800), o.get("scale", 1)))')
swaymsg output HEADLESS-1 resolution 1920x1080 scale 1.5 >/dev/null 2>&1; sleep 0.6
run helper-8-window-150 hearth-helper 0 env $HENV "$HB"
run helper-9-settings-150 hearth-settings 0 env $HENV "$BIN/hearth-settings-app" --page hearth-helper
set -- $was; swaymsg output HEADLESS-1 resolution "$1" scale "$2" >/dev/null 2>&1; sleep 0.5

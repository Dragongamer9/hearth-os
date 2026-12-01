# Hearth Memory (hosts/hearth-ui/apps/memory; boards docs/mockups/hearth-memory, checklist
# docs/mockups/checklists/hearth-memory.md): the boards' numbers as the app's own Look (made by memory-fixture.py),
# shown through HEARTH_MEMORY_FIXTURE, with the boards' settings in two made-up homes. 1 This PC (a graphics card);
# 2 the handheld (shared memory); 3 Your devices; 4 the controller view (its notice); 5 Settings. Then: opening it saved
# nothing; 0 the real look of this machine (no fixture), which must come up without a card or other devices.
swaymsg output HEADLESS-1 resolution 1920x1080 >/dev/null 2>&1; sleep 0.5
MP=/tmp/memory-pc; MA=/tmp/memory-ally; rm -rf "$MP" "$MA"; mkdir -p "$MP" "$MA"
python3 "$ROOT/.github/scripts/hearth-apps-rust-shots.d/memory-fixture.py" "$MP" "$MA" /tmp/memory-pc.json /tmp/memory-ally.json || echo "::error title=memory fixture::it couldn't be made"
MB="$BIN/hearth-memory-app"
PENV="HOME=$MP XDG_CONFIG_HOME=$MP/.config XDG_DATA_HOME=$MP/.local/share XDG_STATE_HOME=$MP/.local/state HEARTH_MEMORY_FIXTURE=/tmp/memory-pc.json"
AENV="HOME=$MA XDG_CONFIG_HOME=$MA/.config XDG_DATA_HOME=$MA/.local/share XDG_STATE_HOME=$MA/.local/state HEARTH_MEMORY_FIXTURE=/tmp/memory-ally.json"
SHOT_WAIT=3 run memory-1-this-pc hearth-memory 0 env $PENV "$MB" --mouse
SHOT_WAIT=3 run memory-2-handheld hearth-memory 0 env $AENV "$MB" --mouse
run memory-3-your-devices hearth-memory 0 env $AENV "$MB" --mouse --page devices
SHOT_WAIT=3 run memory-4-controller hearth-memory 0 env $AENV HEARTH_MEMORY_TOAST=1 "$MB" --controller
run memory-5-settings hearth-memory 0 env $AENV "$MB" --mouse --page settings
python3 "$ROOT/.github/scripts/hearth-apps-rust-shots.d/memory-fixture.py" --check "$MP" "$MA" && echo "::notice title=memory::opening it saved nothing"
# This machine as it is: no fixture, no graphics card, no other devices, a made-up home (nothing of the runner's)
MR=/tmp/memory-real; rm -rf "$MR"; mkdir -p "$MR"
SHOT_WAIT=6 run memory-0-real hearth-memory 0 env HOME=$MR XDG_CONFIG_HOME=$MR/.config XDG_DATA_HOME=$MR/.local/share XDG_STATE_HOME=$MR/.local/state HEARTH_DEVICE_STATUS=/nonexistent "$MB" --mouse
[ -e "$MR/.config/nimbus/memory.json" ] && echo "::error title=memory real look::opening it wrote a settings file" || echo "::notice title=memory real look::no settings written"
[ -e "$MR/.drirc" ] && echo "::error title=memory real look::opening it wrote ~/.drirc" || true
swaymsg output HEADLESS-1 resolution 1280x800 >/dev/null 2>&1; sleep 0.3

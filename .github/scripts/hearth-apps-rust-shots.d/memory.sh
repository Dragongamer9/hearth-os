# Hearth Memory (hosts/hearth-ui/apps/memory; boards docs/mockups/hearth-memory, checklist
# docs/mockups/checklists/hearth-memory.md): the boards' numbers as the app's own Look (made by memory-fixture.py),
# shown through HEARTH_MEMORY_FIXTURE, with the boards' settings in two made-up homes. 1 This PC (an Nvidia card, as
# its driver really allows); 1b the same PC with a Radeon card (games may borrow RAM up to a limit); 2 the handheld
# (shared memory, a new limit waiting for a restart); 3 Your devices; 4 the controller on the normal look (its ring;
# the controller look was retired on Dec 5); 5 Settings. Each at 100 % and at 150 % (red flag 16). Then: opening it
# saved nothing; 0 the real look of this machine (no fixture), which must come up without a card, a helper or other
# devices.
swaymsg output HEADLESS-1 resolution 1920x1080 >/dev/null 2>&1; sleep 0.5
MP=/tmp/memory-pc; MA=/tmp/memory-ally; rm -rf "$MP" "$MA"; mkdir -p "$MP" "$MA"
python3 "$ROOT/.github/scripts/hearth-apps-rust-shots.d/memory-fixture.py" "$MP" "$MA" /tmp/memory-pc.json /tmp/memory-ally.json /tmp/memory-radeon.json || echo "::error title=memory fixture::it couldn't be made"
MB="$BIN/hearth-memory-app"
PENV="HOME=$MP XDG_CONFIG_HOME=$MP/.config XDG_DATA_HOME=$MP/.local/share XDG_STATE_HOME=$MP/.local/state HEARTH_MEMORY_FIXTURE=/tmp/memory-pc.json"
RENV="HOME=$MP XDG_CONFIG_HOME=$MP/.config XDG_DATA_HOME=$MP/.local/share XDG_STATE_HOME=$MP/.local/state HEARTH_MEMORY_FIXTURE=/tmp/memory-radeon.json"
AENV="HOME=$MA XDG_CONFIG_HOME=$MA/.config XDG_DATA_HOME=$MA/.local/share XDG_STATE_HOME=$MA/.local/state HEARTH_MEMORY_FIXTURE=/tmp/memory-ally.json"
for SC in 1 1.5; do
  sfx=""; [ "$SC" = 1.5 ] && sfx="-150"
  swaymsg output HEADLESS-1 scale "$SC" >/dev/null 2>&1; sleep 0.5
  SHOT_WAIT=3 run memory-1-this-pc$sfx hearth-memory 0 env $PENV "$MB" --mouse
  SHOT_WAIT=3 run memory-1b-radeon$sfx hearth-memory 0 env $RENV "$MB" --mouse
  SHOT_WAIT=3 run memory-2-handheld$sfx hearth-memory 0 env $AENV "$MB" --mouse
  run memory-3-your-devices$sfx hearth-memory 0 env $AENV "$MB" --mouse --page devices
  SHOT_WAIT=3 run memory-4-controller$sfx hearth-memory 0 env $AENV "$MB" --controller
  run memory-5-settings$sfx hearth-memory 0 env $AENV "$MB" --mouse --page settings
  # Settings › Hearth › Memory › Hearth Memory (red flag 24), with the app on PATH as the Store puts it
  run memory-6-settings-app$sfx hearth-settings 0 env $AENV PATH="$BIN:$PATH" "$BIN/hearth-settings-app" --page hearth-memory
done
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; sleep 0.5
python3 "$ROOT/.github/scripts/hearth-apps-rust-shots.d/memory-fixture.py" --check "$MP" "$MA" && echo "::notice title=memory::opening it saved nothing"
# This machine as it is: no fixture, no graphics card, no helper, no other devices, a made-up home (nothing of the runner's)
MR=/tmp/memory-real; rm -rf "$MR"; mkdir -p "$MR"
SHOT_WAIT=6 run memory-0-real hearth-memory 0 env HOME=$MR XDG_CONFIG_HOME=$MR/.config XDG_DATA_HOME=$MR/.local/share XDG_STATE_HOME=$MR/.local/state HEARTH_DEVICE_STATUS=/nonexistent "$MB" --mouse
[ -e "$MR/.config/nimbus/memory.json" ] && echo "::error title=memory real look::opening it wrote a settings file" || echo "::notice title=memory real look::no settings written"
[ -e "$MR/.drirc" ] && echo "::error title=memory real look::opening it wrote ~/.drirc" || true
# the helper's own status, as this machine answers it (no root needed): it must say why each part can't work here
python3 -I "$ROOT/hosts/hearth-ui/apps/memory/system/hearth-memory-root" status > /tmp/memory-status.json 2>&1 \
  && echo "::notice title=memory helper status::$(head -c 600 /tmp/memory-status.json)" \
  || echo "::error title=memory helper status::$(head -c 600 /tmp/memory-status.json)"
swaymsg output HEADLESS-1 resolution 1280x800 >/dev/null 2>&1; sleep 0.3

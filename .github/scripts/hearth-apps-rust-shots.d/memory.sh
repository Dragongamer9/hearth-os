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
# The graphics layer (apps/memory/layer): loaded by the Vulkan loader from a home folder's implicit_layer.d, on, and a
# program using Vulkan still runs (lavapipe here: one heap for everything, so it's left alone by design).
ML=/tmp/memory-layer; rm -rf "$ML"; mkdir -p "$ML/.local/share/vulkan/implicit_layer.d" "$ML/.config/hearth"
if [ -f "$BIN/libhearth_memory_layer.so" ]; then
  printf '{"file_format_version":"1.2.0","layer":{"name":"VK_LAYER_HEARTH_memory","type":"GLOBAL","library_path":"%s","api_version":"1.3.0","implementation_version":"1","description":"test","disable_environment":{"HEARTH_MEMORY_LAYER_OFF":"1"}}}' "$BIN/libhearth_memory_layer.so" > "$ML/.local/share/vulkan/implicit_layer.d/hearth_memory.json"
  echo '{"on":true,"sharedGb":8,"spillAt":0.8}' > "$ML/.config/hearth/memory-layer.json"
  if env HOME=$ML XDG_DATA_HOME=$ML/.local/share XDG_CONFIG_HOME=$ML/.config VK_LOADER_DEBUG=error vulkaninfo > /tmp/ml.txt 2>&1; then
    grep -q VK_LAYER_HEARTH_memory /tmp/ml.txt && echo "::notice title=memory layer::loaded, vulkaninfo ran through it ($(grep -m1 -i 'deviceName' /tmp/ml.txt | tr -s ' '))" \
      || echo "::error title=memory layer::vulkaninfo ran but didn't list VK_LAYER_HEARTH_memory"
  else
    echo "::error title=memory layer::vulkaninfo failed with the layer on: $(tail -c 1500 /tmp/ml.txt | tr '\n' '|')"
  fi
  env HOME=$ML XDG_DATA_HOME=$ML/.local/share XDG_CONFIG_HOME=$ML/.config vkcube --c 30 >/tmp/ml-cube.txt 2>&1 && echo "::notice title=memory layer::vkcube drew 30 frames through it" || echo "::notice title=memory layer::vkcube didn't run here: $(tail -c 300 /tmp/ml-cube.txt | tr '\n' '|')"
else
  echo "::error title=memory layer::libhearth_memory_layer.so isn't next to the apps"
fi

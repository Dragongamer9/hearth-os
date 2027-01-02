# The graphics card's memory and the PC's, each lending the other (memory/): one program and the layer for games. Both are off until somebody
# turns them on. Sourced by build.sh.
cbuild "$here/memory/Cargo.toml" -p brackhorn-memory -p brackhorn-memory-layer
install -m755 "$out/target-c/$CT/release/brackhorn-memory" "$root/bin/brackhorn-memory"
install -Dm755 "$out/target-c/$CT/release/libbrackhorn_memory_layer.so" "$root/usr/lib/brackhorn/memory/libbrackhorn_memory_layer.so"
install -Dm644 "$here/memory/layer/memory-layer.json" "$root/usr/share/vulkan/implicit_layer.d/brackhorn_memory.json"
install -Dm644 "$here/memory/brackhorn-memory.rules" "$root/usr/share/polkit-1/rules.d/49-brackhorn-memory.rules"

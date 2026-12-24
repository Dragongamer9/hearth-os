# Nvidia's own driver: a layer inside the system, put on top at the start only on a PC with a card it supports (init/src/gpu.rs).
# After 95 and 96: its list of libraries is made from the finished system. Sourced by build.sh.
if [ -s "$out/nvidia-modules/release" ]; then
  bash "$here/games/nvidia-layer.sh" "$out" | tee "$out/nvidia-layer.log"
  layer="$(ls -t "$out"/parts/nvidia-*-"$(cat "$out/nvidia-modules/release")".sqfs | head -1)"
  install -Dm644 "$layer" "$root/usr/share/hearth/layers/$(basename "$layer")"
  install -Dm644 "$out/parts/nvidia-cards" "$root/usr/share/hearth/nvidia-cards"
  # The license goes with it where a person can read it without the card, too.
  mkdir -p "$root/usr/share/licenses/nvidia"; unsquashfs -q -n -cat "$layer" usr/share/licenses/nvidia/LICENSE > "$root/usr/share/licenses/nvidia/LICENSE"
  echo "::notice title=Nvidia::$(tail -1 "$out/nvidia-layer.log")"
else echo "::warning title=Nvidia::there are no Nvidia modules for this kernel: its cards run on nouveau"; fi

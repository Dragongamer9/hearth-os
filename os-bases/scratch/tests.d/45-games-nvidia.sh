#!/usr/bin/env bash
# Nvidia's own driver as it's packed: nouveau gives way in the lists, and every library in it finds what it needs. How it starts, and
# falls back, is 63-nvidia.sh's.
set -euo pipefail
out="$(realpath "$1")"
layer="$(ls "$out"/root/usr/share/hearth/layers/nvidia-*.sqfs | head -1)"; w="$(mktemp -d)"; trap 'rm -rf "$w"' EXIT
unsquashfs -q -n -d "$w/l" "$layer" >/dev/null; rel="$(ls "$w/l/lib/modules")"
# ("!" alone doesn't stop a script here: said and stopped by hand)
if grep -q ' nouveau$' "$w/l/lib/modules/$rel/modules.alias"; then echo "nouveau is still in the lists"; exit 1; fi
grep -q '^alias pci:v000010DE.* nvidia_drm$' "$w/l/lib/modules/$rel/modules.alias"
# every library the part's libraries and programs ask for is in the part or in Hearth
miss=0
for d in lib lib32 ../bin; do
  for f in "$w/l/usr/$d"/*; do [ -f "$f" ] && [ ! -L "$f" ] || continue
    for n in $(readelf -d "$f" 2>/dev/null | sed -n 's/.*NEEDED.*\[\(.*\)\]/\1/p'); do
      s="${d#../bin}"; s="${s:-lib}"
      if [ ! -e "$w/l/usr/$s/$n" ] && [ ! -e "$out/root/usr/$s/$n" ]; then echo "$d/$(basename "$f") asks for $n, which isn't there"; miss=$((miss+1)); fi
    done
  done
done
[ "$miss" = 0 ] || { echo "$miss missing libraries"; exit 1; }
# exactly as Nvidia ships it: its license is there, and nothing was stripped (the files are the download's, byte for byte)
[ -s "$w/l/usr/share/licenses/nvidia/LICENSE" ]
here="$(cd "$(dirname "$0")/.." && pwd)"; conf() { sed -n "s/^$1 = //p" "$here/games/versions.conf"; }
run="$out/downloads/nvidia-$(conf nvidia.version).run"
[ -f "$run" ] || { run="$w/n.run"; curl -fsSL --retry 3 -o "$run" "$(conf nvidia.url)"; }
echo "$(conf nvidia.sha256)  $run" | sha256sum -c - >/dev/null
sh "$run" --extract-only --target "$w/run" >/dev/null; same=0
for f in "$w/l/usr/lib"/lib*.so.* "$w/l/lib/firmware/nvidia"/*/*.bin "$w/l/bin"/*; do [ -L "$f" ] && continue
  b="$(basename "$f")"; o="$w/run/$b"; [ -f "$o" ] || o="$w/run/firmware/$b"; cmp -s "$f" "$o" || { echo "$b isn't what Nvidia ships"; exit 1; }; same=$((same + 1)); done
echo "$(basename "$layer"): every library finds what it needs, $same files byte for byte Nvidia's"

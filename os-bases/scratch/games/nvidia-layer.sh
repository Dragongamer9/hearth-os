#!/usr/bin/env bash
# Nvidia's own driver as a layer over the system (init/src/layers.rs), used only on a PC with a card it supports, with nouveau
# and Mesa's NVK to fall back to (init/src/gpu.rs):
#   - Nvidia's open kernel modules, built from source and signed with the kernel (devices/nvidia-modules.sh)
#   - Nvidia's driver for programs (OpenGL, Vulkan, CUDA, video, 64-bit and 32-bit) and its firmware, exactly as Nvidia ships
#     it. Its license (LICENSE in the download, 1.1 d) lets it be passed on for a kernel under an open source license when its
#     files aren't modified (unpacking is fine) and the license goes with it: nothing of it is stripped or patched here, and
#     its LICENSE is in the layer.
# For GTX 16, RTX 20 and newer (the open modules' cards, by Nvidia's own list).
#   nvidia-layer.sh OUT   -> OUT/parts/nvidia-<version>-<kernel>.sqfs, its .json for the Hearth Store, OUT/parts/nvidia-cards
set -euo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")" && pwd)"; mods="$out/nvidia-modules"; root="$out/root"
conf() { sed -n "s/^$1 = //p" "$here/versions.conf"; }
v="$(conf nvidia.version)"; rel="$(cat "$mods/release" 2>/dev/null || true)"
[ -n "$rel" ] || { echo "there are no Nvidia modules for this kernel"; exit 3; }
[ "$(cat "$mods/version")" = "$v" ] || { echo "the modules are $(cat "$mods/version"), the driver is $v"; exit 1; }
[ -d "$out/modules/lib/modules/$rel" ] || { echo "the modules are for $rel, which isn't the kernel here"; exit 1; }
mkdir -p "$out/parts" "$out/downloads"; layer="$out/parts/nvidia-$v-$rel.sqfs"; run="$out/downloads/nvidia-$v.run"
stamp="$(cat "$0" "$here/versions.conf" "$here/../devices/nvidia"/* "$mods"/*.xz "$root/etc/ld.so.cache" | sha256sum | cut -c1-16)"
if [ -f "$layer" ] && [ "$(cat "$layer.stamp" 2>/dev/null)" = "$stamp" ]; then echo "Nvidia's driver $v for Linux $rel: made already"; exit 0; fi
w="$(mktemp -d -p "$out")"; trap 'rm -rf "$w"' EXIT; L="$w/layer"; mkdir -p "$L"
[ -f "$run" ] || curl -fsSL --retry 3 -o "$run" "$(conf nvidia.url)"
echo "$(conf nvidia.sha256)  $run" | sha256sum -c - >/dev/null || { echo "Nvidia's download isn't what was recorded: $(sha256sum "$run")"; rm -f "$run"; exit 1; }

# --- the kernel's side
m="$L/lib/modules/$rel/extra"; mkdir -p "$m"; cp "$mods"/*.ko.xz "$m/"
# The drivers' lists again, with Nvidia's in: its card gets nvidia, its screen side and its compute side, and no longer nouveau
# (which stays in modules.dep: hearth-init loads it by name when Nvidia's doesn't work).
mkdir -p "$w/dep/lib/modules"; cp -a "$out/modules/lib/modules/$rel" "$w/dep/lib/modules/"; mkdir -p "$w/dep/lib/modules/$rel/extra"; cp "$m"/*.xz "$w/dep/lib/modules/$rel/extra/"
depmod -b "$w/dep" "$rel"
a="$w/dep/lib/modules/$rel/modules.alias"
grep -vE ' (nouveau|nova_core|nova_drm|nvidiafb)$' "$a" | grep -vE '^alias pci:v000010DE.* nvidia_(drm|uvm)$' > "$w/alias"
grep -E '^alias pci:v000010DE.* nvidia$' "$a" > "$w/nv" || { echo "nvidia.ko names no graphics card"; exit 1; }
{ cat "$w/alias"; sed 's/ nvidia$/ nvidia_drm/' "$w/nv"; sed 's/ nvidia$/ nvidia_uvm/' "$w/nv"; } > "$L/lib/modules/$rel/modules.alias"
for f in modules.dep modules.symbols modules.softdep; do cp "$w/dep/lib/modules/$rel/$f" "$L/lib/modules/$rel/"; done
install -Dm644 "$here/../devices/nvidia/modprobe.conf" "$L/usr/lib/modprobe.d/60-hearth-nvidia.conf"
install -Dm644 "$here/../devices/nvidia/udev.rules" "$L/usr/lib/udev/rules.d/71-hearth-nvidia.rules"
install -Dm644 "$here/../devices/nvidia/powerd.service" "$L/etc/hearth/services/nvidia-powerd.service"
# every setting in modprobe.conf is one the driver has
while read -r _ mod set; do for s in $set; do modinfo -p "$m/$mod.ko.xz" > "$w/settings"; grep -q "^${s%%=*}:" "$w/settings" || { echo "$mod has no setting ${s%%=*}"; exit 1; }; done; done < <(grep '^options ' "$here/../devices/nvidia/modprobe.conf")

# --- the programs' side, from Nvidia's own installer, only unpacked
sh "$run" --extract-only --target "$w/run" >/dev/null; n="$w/run"
python3 -I "$here/../devices/nvidia-pick.py" "$n" "$L" "$v"
cp "$mods/COPYING" "$L/usr/share/licenses/nvidia/open-kernel-modules"
# The libraries' own names (libnvidia-egl-gbm.so.1): every library asks for another by that.
for d in lib lib32; do for x in "$L/usr/$d"/*.so*; do [ -L "$x" ] && continue
  so="$(readelf -d "$x" 2>/dev/null | sed -n 's/.*SONAME.*\[\(.*\)\]/\1/p')"
  if [ -n "$so" ] && [ ! -e "$L/usr/$d/$so" ]; then ln -s "$(basename "$x")" "$L/usr/$d/$so"; fi
done; done
# The list of every library, the system's and these (Steam's box asks it which graphics drivers to bring along).
mkdir -p "$w/all/etc" "$w/all/usr/lib" "$w/all/usr/lib32" "$L/etc"
for r in "$root" "$L"; do for d in lib lib32; do find "$r/usr/$d" -maxdepth 1 -name '*.so*' -print0 | xargs -0 -r cp -al -t "$w/all/usr/$d/"; done; done
cp "$root/etc/ld.so.conf" "$w/all/etc/"; /sbin/ldconfig -r "$w/all" -C /etc/ld.so.cache -f /etc/ld.so.conf 2>/dev/null; cp "$w/all/etc/ld.so.cache" "$L/etc/"
/sbin/ldconfig -r "$w/all" -C /etc/ld.so.cache -p > "$w/libs"; grep -q libGLX_nvidia.so.0 "$w/libs"

# A folder of the layer where the system has a link (/usr/bin) would hide everything behind the link.
(cd "$L" && find . -mindepth 1 -type d) | while read -r d; do if [ -L "$root/$d" ]; then echo "the layer has a folder $d where the system has a link"; exit 1; fi; done
rm -f "$layer"; mksquashfs "$L" "$layer" -all-root -comp zstd -noappend -quiet >/dev/null
python3 -I "$here/../devices/nvidia-pick.py" --cards "$n/supported-gpus/supported-gpus.json" > "$out/parts/nvidia-cards"
printf '{"id": "nvidia", "version": "%s", "name": "Nvidia driver", "file": "%s", "kernel": "%s", "sha256": "%s", "size": %s, "restart": true}\n' "$v" "$(basename "$layer")" "$rel" "$(sha256sum "$layer" | cut -d' ' -f1)" "$(stat -c %s "$layer")" > "${layer%.sqfs}.json"
echo "$stamp" > "$layer.stamp"
echo "Nvidia's driver $v for Linux $rel: $(du -h "$layer" | cut -f1) ($(find "$L/usr/lib" -maxdepth 1 -type f | wc -l) libraries for 64-bit, $(find "$L/usr/lib32" -maxdepth 1 -type f | wc -l) for 32-bit, unpacked $(du -sh "$L" | cut -f1)), for $(wc -l < "$out/parts/nvidia-cards") cards"

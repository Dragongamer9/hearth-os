#!/usr/bin/env bash
# Nvidia's own driver as a part of its own a person can pick (never in the system, never put on by itself): a layer over
# /usr (init/src/layers.rs) with
#   - Nvidia's open kernel modules (MIT and GPL-2.0), built from their source against Hearth's own kernel ($out/kernel-devel)
#   - Nvidia's driver for programs (OpenGL, Vulkan, CUDA, 64-bit and 32-bit) and its firmware, exactly as Nvidia ships it.
#     Its license (https://www.nvidia.com/en-us/drivers/nvidia-license/linux/, 1.1 d) lets it be passed on "for use with
#     operating system kernels distributed under the terms of an OSI-approved open source license" when its files aren't
#     modified (unpacking is fine) and the license goes with it: nothing of it is stripped or patched here, and its
#     LICENSE is in the part.
# For GTX 16, RTX 20 and newer. Without this part those cards run on Mesa's NVK.
#   nvidia-layer.sh OUT   -> OUT/parts/nvidia-<version>-<kernel>.sqfs
set -euo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")" && pwd)"
conf() { sed -n "s/^$1 = //p" "$here/versions.conf"; }
v="$(conf nvidia.version)"; kd="$out/kernel-devel"; rel="$(cat "$kd/include/config/kernel.release" 2>/dev/null || true)"
[ -f "$kd/Makefile" ] || { echo "there's no kernel-devel for this kernel"; exit 3; }
[ -d "$out/modules/lib/modules/$rel" ] || { echo "kernel-devel is for $rel, which isn't the kernel here"; exit 1; }
mkdir -p "$out/parts" "$out/downloads"; layer="$out/parts/nvidia-$v-$rel.sqfs"
w="$(mktemp -d)"; trap 'rm -rf "$w"' EXIT; L="$w/layer"
get() { # url, sha256 setting, file
  [ -f "$3" ] || curl -fsSL --retry 3 -o "$3" "$1"
  local got want; got="$(sha256sum "$3" | cut -d' ' -f1)"; want="$(conf "$2")"
  if [ "$want" = first ]; then echo "::notice title=Not checked yet::$(basename "$1") sha256 $got (write it into games/versions.conf as $2)"
  elif [ "$want" != "$got" ]; then rm -f "$3"; echo "$(basename "$1") isn't what was recorded ($got)"; exit 1; fi
}
get "$(conf nvidia.source)" nvidia.source.sha256 "$out/downloads/nvidia-open-$v.tar.gz"
get "$(conf nvidia.url)" nvidia.sha256 "$out/downloads/nvidia-$v.run"
# --- the kernel's side
mkdir -p "$w/src" && tar xzf "$out/downloads/nvidia-open-$v.tar.gz" -C "$w/src" --strip-components=1
# The screen (DRM) side is on from the start: Firebox and gamescope need it, and there's no other place to ask for it.
f="$w/src/kernel-open/nvidia-drm/nvidia-drm-os-interface.c"
sed -i -E 's/^(bool nv_drm_(modeset|fbdev)_module_param = )false;/\1true;/' "$f"
grep -qE '^bool nv_drm_modeset_module_param = true;' "$f" || { echo "Nvidia's nvidia-drm changed: look at nvidia-layer.sh"; grep -n 'module_param = ' "$f" || true; exit 1; }
make -s -C "$w/src" -j"$(nproc)" modules SYSSRC="$kd" SYSOUT="$kd" CC=gcc LD=ld IGNORE_CC_MISMATCH=1 > "$w/make.log" 2>&1 || { grep -E -B2 -A6 'error:|Error [0-9]' "$w/make.log" | head -60; tail -15 "$w/make.log"; exit 1; }
m="$L/usr/lib/modules/$rel/extra"; mkdir -p "$m"
for k in nvidia nvidia-modeset nvidia-drm nvidia-uvm nvidia-peermem; do
  if [ -f "$w/src/kernel-open/$k.ko" ]; then strip --strip-debug "$w/src/kernel-open/$k.ko"; vm="$(modinfo -F vermagic "$w/src/kernel-open/$k.ko" 2>&1)"; [ "${vm%% *}" = "$rel" ] || { echo "$k is for another kernel: it says '$vm', Hearth's is $rel (kernel-devel: $(cat "$kd/include/config/kernel.release" 2>&1); modules: $(ls "$out/modules/lib/modules" | tr '\n' ' '))"; exit 1; }; xz --check=crc32 -f "$w/src/kernel-open/$k.ko"; cp "$w/src/kernel-open/$k.ko.xz" "$m/"; fi
done
test -f "$m/nvidia.ko.xz" && test -f "$m/nvidia-drm.ko.xz"
# The drivers' lists again, with Nvidia's in: its card gets nvidia, its screen side and its compute side, and no longer nouveau.
mkdir -p "$w/dep/lib/modules"; cp -a "$out/modules/lib/modules/$rel" "$w/dep/lib/modules/"; mkdir -p "$w/dep/lib/modules/$rel/extra"; cp "$m"/*.xz "$w/dep/lib/modules/$rel/extra/"
depmod -b "$w/dep" "$rel"
a="$w/dep/lib/modules/$rel/modules.alias"
grep -vE ' (nouveau|nova_core|nova_drm|nvidiafb)$' "$a" | grep -vE '^alias pci:v000010DE.* nvidia_(drm|uvm)$' > "$w/alias"
grep -E '^alias pci:v000010DE.* nvidia$' "$a" | sed -n 's/ nvidia$/ nvidia_drm/p' > "$w/more"; sed 's/ nvidia_drm$/ nvidia_uvm/' "$w/more" >> "$w/more2"
[ -s "$w/more" ] || { echo "nvidia.ko names no graphics card"; exit 1; }
cat "$w/alias" "$w/more" "$w/more2" > "$L/usr/lib/modules/$rel/modules.alias"
cp "$w/dep/lib/modules/$rel/modules.dep" "$w/dep/lib/modules/$rel/modules.symbols" "$w/dep/lib/modules/$rel/modules.softdep" "$L/usr/lib/modules/$rel/"
# --- the programs' side, from Nvidia's own installer, only unpacked
sh "$out/downloads/nvidia-$v.run" --extract-only --target "$w/run" >/dev/null
n="$w/run"; mkdir -p "$L/usr/lib" "$L/usr/lib32" "$L/usr/bin" "$L/usr/share/licenses/nvidia"
cp "$n/LICENSE" "$L/usr/share/licenses/nvidia/"; cp "$w/src/COPYING" "$L/usr/share/licenses/nvidia/open-kernel-modules"
place() { # from folder, to folder: every library that's Nvidia's (libglvnd's and the settings window's stay out: Hearth has its own)
  # (libnvidia-pkcs11 is the copy for OpenSSL 1.1, which nothing here has; the one for OpenSSL 3 stays)
  local x b so
  for x in "$1"/*.so*; do b="$(basename "$x")"
    case "$b" in libGL.so*|libEGL.so*|libGLX.so*|libGLdispatch*|libOpenGL*|libGLESv*.so.2*|libGLESv1_CM.so.1*|libnvidia-gtk*|libnvidia-wayland-client*|libvdpau*|nvidia_drv*|libglxserver*|libnvidia-pkcs11.so*|libnvidia-egl-*xcb*|libnvidia-egl-*xlib*) case "$b" in *_nvidia.so*) ;; libnvidia-egl-*) ;; *) continue ;; esac ;; esac
    cp -a "$x" "$2/$b"
    so="$(readelf -d "$x" 2>/dev/null | sed -n 's/.*SONAME.*\[\(.*\)\]/\1/p')"
    if [ -n "$so" ] && [ "$so" != "$b" ]; then ln -sfn "$b" "$2/$so"; fi
  done
}
place "$n" "$L/usr/lib"; place "$n/32" "$L/usr/lib32"
for d in lib lib32; do ln -sfn "libcuda.so.1" "$L/usr/$d/libcuda.so"; mkdir -p "$L/usr/$d/gbm"; ln -sfn "../libnvidia-allocator.so.$v" "$L/usr/$d/gbm/nvidia-drm_gbm.so"; done
for b in nvidia-smi nvidia-modprobe nvidia-debugdump; do if [ -f "$n/$b" ]; then install -m755 "$n/$b" "$L/usr/bin/$b"; fi; done
chmod 4755 "$L/usr/bin/nvidia-modprobe"   # makes /dev/nvidia*, as Nvidia installs it
mkdir -p "$L/usr/lib/firmware/nvidia/$v"; cp "$n"/firmware/gsp_*.bin "$L/usr/lib/firmware/nvidia/$v/"
put() { [ -f "$n/$1" ] || { echo "Nvidia's $1 isn't in its download"; exit 1; }; mkdir -p "$L/$(dirname "$2")"; cp "$n/$1" "$L/$2"; }
put nvidia_icd.json usr/share/vulkan/icd.d/nvidia_icd.json; put 10_nvidia.json usr/share/glvnd/egl_vendor.d/10_nvidia.json
put 10_nvidia_wayland.json usr/share/egl/egl_external_platform.d/10_nvidia_wayland.json; put 15_nvidia_gbm.json usr/share/egl/egl_external_platform.d/15_nvidia_gbm.json
if [ -f "$n/nvidia_layers.json" ]; then put nvidia_layers.json usr/share/vulkan/implicit_layer.d/nvidia_layers.json; fi
rm -f "$layer"; mksquashfs "$L" "$layer" -all-root -comp zstd -noappend -quiet >/dev/null
printf '{"id": "nvidia", "version": "%s", "name": "Nvidia driver", "file": "%s", "kernel": "%s", "sha256": "%s", "size": %s, "restart": true}\n' "$v" "$(basename "$layer")" "$rel" "$(sha256sum "$layer" | cut -d' ' -f1)" "$(stat -c %s "$layer")" > "${layer%.sqfs}.json"
echo "Nvidia's driver $v for Linux $rel: $(du -h "$layer" | cut -f1) ($(ls "$L/usr/lib" | wc -l) files for 64-bit, $(ls "$L/usr/lib32" | wc -l) for 32-bit)"

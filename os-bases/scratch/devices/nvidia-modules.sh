#!/usr/bin/env bash
# Nvidia's open kernel modules (MIT and GPL-2.0), from their source, built against this kernel's kernel-devel and signed with
# this kernel's own key. The key is made for each kernel build and goes away with the kernel's source (build.sh), so this runs
# there, before that; the finished modules are kept beside the kernel's own.
#   nvidia-modules.sh KERNEL_TREE OUT   -> OUT/nvidia-modules/{*.ko.xz,COPYING,version,release}
set -euo pipefail
tree="$(realpath "$1")"; out="$(realpath "$2")"; here="$(cd "$(dirname "$0")/.." && pwd)"
conf() { sed -n "s/^$1 = //p" "$here/games/versions.conf"; }
v="$(conf nvidia.version)"; kd="$out/kernel-devel"; rel="$(cat "$kd/include/config/kernel.release")"
to="$out/nvidia-modules"; rm -rf "${to:?}"; w="$(mktemp -d)"; trap 'rm -rf "$w"' EXIT
curl -fsSL --retry 3 -o "$w/source.tar.gz" "$(conf nvidia.source)"
got="$(sha256sum "$w/source.tar.gz" | cut -d' ' -f1)"; want="$(conf nvidia.source.sha256)"
if [ "$want" = first ]; then echo "::notice title=Not checked yet::Nvidia's open kernel modules $v sha256 $got (write it into games/versions.conf as nvidia.source.sha256)"
elif [ "$want" != "$got" ]; then echo "Nvidia's source isn't what was recorded ($got)"; exit 1; fi
mkdir "$w/src"; tar xzf "$w/source.tar.gz" -C "$w/src" --strip-components=1
make -s -C "$w/src" -j"$(nproc)" modules SYSSRC="$kd" SYSOUT="$kd" CC=gcc LD=ld IGNORE_CC_MISMATCH=1 > "$w/make.log" 2>&1 || { grep -E -B2 -A6 'error:|Error [0-9]' "$w/make.log" | head -60; tail -15 "$w/make.log"; exit 1; }
mkdir -p "$to"
for k in nvidia nvidia-modeset nvidia-drm nvidia-uvm; do
  f="$w/src/kernel-open/$k.ko"; strip --strip-debug "$f"
  vm="$(modinfo -F vermagic "$f")"; [ "${vm%% *}" = "$rel" ] || { echo "$k is for another kernel: it says '$vm', Hearth's is $rel"; exit 1; }
  "$tree/scripts/sign-file" sha512 "$tree/certs/signing_key.pem" "$tree/certs/signing_key.x509" "$f"
  [ -n "$(modinfo -F sig_id "$f")" ] || { echo "$k isn't signed"; exit 1; }
  xz --check=crc32 "$f"; cp "$f.xz" "$to/"
done
cp "$w/src/COPYING" "$to/"; echo "$v" > "$to/version"; echo "$rel" > "$to/release"
echo "::notice title=Nvidia::open kernel modules $v for Linux $rel, signed by $(modinfo -F signer "$to/nvidia.ko.xz"): $(du -sh "$to" | cut -f1)"

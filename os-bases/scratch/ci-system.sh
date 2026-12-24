#!/usr/bin/env bash
# For the jobs that try the system scratch-base.yml built: a virtual PC's tools, and this run's system in OUT.   ci-system.sh OUT
# (SYSTEM_RUN in the environment: another run's system)
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; mkdir -p "$1"; out="$(realpath "$1")"
sudo rm -rf /usr/share/dotnet /usr/local/lib/android /opt/ghc /opt/hostedtoolcache/CodeQL /usr/share/swift
sudo apt-get update -qq
sudo apt-get install -y -qq build-essential musl-tools qemu-system-x86 ovmf mtools squashfs-tools e2fsprogs fdisk netpbm dosfstools librsvg2-bin python3-pil python3-yaml xxd zstd kmod attr >/dev/null
for l in "$here"/apt.d/*.list; do [ -f "$l" ] || continue; mapfile -t p < <(grep -v '^#' "$l" | tr -s ' \t' '\n' | grep .); [ ${#p[@]} -eq 0 ] || sudo apt-get install -y -qq "${p[@]}" >/dev/null; done
rustup target add x86_64-unknown-linux-musl >/dev/null 2>&1   # (tests that bring a small program of their own into the virtual PC)
if [ -e /dev/kvm ]; then sudo chmod 666 /dev/kvm; fi
for a in scratch-built:built scratch-system:system; do
  for try in 1 2 3; do gh run download "${SYSTEM_RUN:-$GITHUB_RUN_ID}" -n "${a%:*}" -D /tmp/part && break; [ "$try" -lt 3 ] || exit 1; sleep 10; rm -rf /tmp/part; done
  sudo tar --zstd --numeric-owner --xattrs --xattrs-include='*' -xpf "/tmp/part/${a#*:}.tar.zst" -C "$out"; rm -rf /tmp/part
done
sudo chown "$(id -u):$(id -g)" "$out"
df -h / | tail -1; ls "$out"

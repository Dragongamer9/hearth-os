#!/usr/bin/env bash
# Ubuntu's software Vulkan card (lavapipe), 64-bit and 32-bit, for tests in a virtual PC, which has no card with Vulkan: only
# the libraries Hearth doesn't have itself. Hearth's glibc is this Ubuntu's version, so they run there. Nothing of it goes
# into Hearth.   lavapipe.sh OUT FOLDER   -> FOLDER/lvp64, FOLDER/lvp32 (used from /run/games/t)
set -euo pipefail
out="$(realpath "$1")"; t="$(realpath "$2")"; w="$(mktemp -d)"; trap 'rm -rf "$w"' EXIT
sudo dpkg --add-architecture i386; sudo apt-get update -qq
for a in amd64:lvp64:lib:x86_64 i386:lvp32:lib32:i386; do
  IFS=: read -r arch dir lib cpu <<< "$a"; mkdir -p "$w/$arch" "$t/$dir"
  pk="$(apt-cache depends --recurse --no-recommends --no-suggests --no-conflicts --no-breaks --no-replaces --no-enhances "mesa-vulkan-drivers:$arch" | grep -E '^[a-z0-9]' | grep -vE '^(libc6|libc-bin|debconf|gcc-.*-base)(:|$)' | sort -u)"
  (cd "$w/$arch" && for p in $pk; do case "$p" in *:*) q="$p" ;; *) q="$p:$arch" ;; esac; apt-get download -qq "$q" >/dev/null 2>&1 || apt-get download -qq "$p" >/dev/null 2>&1 || true; done; for d in *.deb; do dpkg-deb -x "$d" x; done)
  find "$w/$arch/x" -name '*.so*' \( -type f -o -type l \) -path "*$cpu-linux-gnu*" ! -path '*/dri/*' ! -path '*/gconv/*' -exec cp -a --update=none {} "$t/$dir/" \;
  for f in "$t/$dir"/*; do n="$(basename "$f")"
    if [ -e "$out/root/usr/$lib/$n" ]; then rm -f "$f"; continue; fi
    case "$n" in libvulkan_lvp.so) ;; libvulkan_*) rm -f "$f" ;; esac
  done
  test -e "$t/$dir/libvulkan_lvp.so" || { echo "no lavapipe for $arch"; exit 1; }
  printf '{"ICD": {"api_version": "1.4.0", "library_path": "/run/games/t/%s/libvulkan_lvp.so"}, "file_format_version": "1.0.0"}\n' "$dir" > "$t/$dir/lvp.json"
done

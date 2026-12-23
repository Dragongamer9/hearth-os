#!/usr/bin/env bash
# Games in a virtual PC of its own: Vulkan draws (64 and 32-bit), gamescope runs a program, the built-in Proton runs small
# Windows programs that draw with DXVK, and Steam sets itself up and gets to its sign-in window (never signed in to).
# A virtual PC has no graphics card with Vulkan, so the test brings Ubuntu's software one (lavapipe) on a drive of its own;
# nothing of it goes into Hearth.   40-games.sh OUT
set -euo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"; top="$PWD"
[ -s "$out/initramfs.cpio.gz" ] || { echo "the system was not put together"; exit 1; }
conf() { sed -n "s/^$1 = //p" "$here/games/versions.conf"; }
w="$(mktemp -d)"; trap 'rm -rf "$w"' EXIT; t="$w/drive/t"; mkdir -p "$t"
sudo dpkg --add-architecture i386; sudo apt-get update -qq
sudo apt-get install -y -qq gcc-mingw-w64-x86-64 gcc-mingw-w64-i686 imagemagick >/dev/null
# the Windows programs
x86_64-w64-mingw32-gcc -O2 -s -o "$t/d3d11-64.exe" "$here/games/tests/d3d11.c" -ld3d11 -ldxgi -ldxguid -luuid
i686-w64-mingw32-gcc -O2 -s -o "$t/d3d11-32.exe" "$here/games/tests/d3d11.c" -ld3d11 -ldxgi -ldxguid -luuid
# lavapipe and what it needs, only the libraries Hearth doesn't have itself
for a in amd64:lvp64:lib:x86_64 i386:lvp32:lib32:i686; do
  IFS=: read -r arch dir lib cpu <<< "$a"; mkdir -p "$w/deb-$arch" "$t/$dir"
  pk="$(apt-cache depends --recurse --no-recommends --no-suggests --no-conflicts --no-breaks --no-replaces --no-enhances "mesa-vulkan-drivers:$arch" | grep -E '^[a-z0-9]' | grep -vE '^(libc6|libc-bin|debconf|gcc-.*-base)(:|$)' | sort -u)"
  (cd "$w/deb-$arch" && for p in $pk; do case "$p" in *:*) q="$p" ;; *) q="$p:$arch" ;; esac; apt-get download -qq "$q" >/dev/null 2>&1 || apt-get download -qq "$p" >/dev/null 2>&1 || true; done; for d in *.deb; do dpkg-deb -x "$d" x; done)
  find "$w/deb-$arch/x" -name '*.so*' \( -type f -o -type l \) -path "*$( [ "$arch" = i386 ] && echo i386 || echo x86_64 )-linux-gnu*" ! -path '*/dri/*' ! -path '*/gconv/*' -exec cp -a --update=none {} "$t/$dir/" \;
  for f in "$t/$dir"/*; do if [ -e "$out/root/usr/$lib/$(basename "$f")" ] || { case "$f" in */libvulkan_*) true ;; *) false ;; esac && [ "$(basename "$f")" != libvulkan_lvp.so ]; }; then rm -f "$f"; fi; done
  test -e "$t/$dir/libvulkan_lvp.so" || { echo "no lavapipe for $arch"; exit 1; }
  printf '{"ICD": {"api_version": "1.4.0", "library_path": "/run/games/t/%s/libvulkan_lvp.so"}, "file_format_version": "1.0.0"}\n' "$dir" > "$t/$dir/lvp.json"
done
# Steam's launcher, from Valve
curl -fsSL -o "$t/steam-launcher.tar.gz" "$(conf steam.url)"; got="$(sha256sum "$t/steam-launcher.tar.gz" | cut -d' ' -f1)"; want="$(conf steam.sha256)"
if [ "$want" = first ]; then echo "::notice title=Not checked yet::Steam's launcher $(conf steam.version): sha256 $got (write it into games/versions.conf)"; elif [ "$want" != "$got" ]; then echo "Steam's launcher isn't what was recorded ($got)"; exit 1; fi
echo "$got" > "$t/steam.sha256"
chmod -R a+rX "$w/drive"; truncate -s 5G "$w/drive.img"; mkfs.ext4 -q -L GAMESTEST -d "$w/drive" "$w/drive.img"
# The system as it is, read-only, plus the test's own service.
printf 'run = /bin/sh /usr/share/hearth/games-in-vm.sh\nrestart = never\n' > "$w/zz.service"
mksquashfs "$out/root" "$w/system.sqfs" -all-root -comp zstd -Xcompression-level 3 -noappend -quiet \
  -p "etc/hearth/services/zz-gamestest.service f 644 0 0 cat $w/zz.service" -p "usr/share/hearth/games-in-vm.sh f 755 0 0 cat $here/games/tests/in-vm.sh" >/dev/null
# A disk with a data partition of its own to hold Steam and Wine's folders.
truncate -s 14G "$w/data.img"; printf 'label: gpt\nname="HEARTH-DATA", type=0FC63DAF-8483-4772-8E79-3D69D8477DE4\n' | sfdisk -q "$w/data.img"
mkfs.ext4 -q -L HEARTH-DATA -E offset=1048576 "$w/data.img" $((14 * 1024 * 1024 - 2048))k
accel=(); [ -w /dev/kvm ] && accel=(-enable-kvm -cpu host)
timeout 3600 qemu-system-x86_64 "${accel[@]}" -m 9216 -smp 4 -display none -vga none -device virtio-gpu-pci -serial "file:$top/test-40-games-boot.log" -no-reboot -nic user,model=virtio-net-pci \
  -kernel "$out/bzImage" -drive "file=$w/system.sqfs,format=raw,if=virtio,readonly=on" -drive "file=$w/data.img,format=raw,if=virtio" -drive "file=$w/drive.img,format=raw,if=virtio" \
  -append "console=ttyS0 panic=-1 root=/dev/vda rootfstype=squashfs ro init=/init hearth.test.games=1" || true
mkdir -p "$w/back"; debugfs -R "rdump /back $w/back" "$w/drive.img" >/dev/null 2>&1 || true
shopt -s nullglob; pics=("$w"/back/back/*.png "$w"/back/back/*.bmp "$w"/back/back/*.ppm)
if [ ${#pics[@]} -gt 0 ]; then montage -label '%t' "${pics[@]}" -tile 2x -geometry 960x600+8+8 "$top/hearth-scratch-games.png" || true; fi
for l in "$w"/back/back/*.log "$w"/back/back/*.txt; do echo "=== $(basename "$l")"; awk '{k = $0; sub(/^\[[^]]*\] */, "", k); sub(/^\[[^]]*\] */, "", k)} !s[k]++' "$l" | { grep -av 'crash key\|Set percent' || true; } | tail -c 60000; done > "$top/test-40-games-logs.log"
log="$top/test-40-games-boot.log"; tr -d '\r' < "$log" | grep -a '^GAMES\|^   ' | head -150 || true
grep -a '^GAMES' "$log" | tr -d '\r' | cut -c1-400 | awk 'BEGIN{ORS="%0A"} {print}' | sed 's/^/::notice title=Games::/'; echo
if grep -aq '^GAMES BAD' "$log"; then echo "::group::every log"; cut -c1-300 "$top/test-40-games-logs.log" | tail -c 150000; echo "::endgroup::"; fi
grep -aq '^GAMES DONE' "$log" || { echo "the test didn't finish:"; tail -30 "$log" | tr -d '\r'; exit 1; }
if grep -a '^GAMES BAD' "$log"; then exit 1; fi
echo "$(grep -ac '^GAMES GOOD' "$log") right, $(grep -ac '^GAMES SKIP' "$log") skipped"

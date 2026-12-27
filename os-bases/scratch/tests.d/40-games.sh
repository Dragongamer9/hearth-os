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
sudo apt-get install -y -qq gcc-mingw-w64-x86-64 gcc-mingw-w64-i686 imagemagick >/dev/null
# the Windows programs
x86_64-w64-mingw32-gcc -O2 -s -o "$t/d3d11-64.exe" "$here/games/tests/d3d11.c" -ld3d11 -ldxgi -ldxguid -luuid
i686-w64-mingw32-gcc -O2 -s -o "$t/d3d11-32.exe" "$here/games/tests/d3d11.c" -ld3d11 -ldxgi -ldxguid -luuid
# the software card (lavapipe)
bash "$here/games/tests/lavapipe.sh" "$out" "$t"
# Steam's launcher, from Valve
curl -fsSL -o "$t/steam-launcher.tar.gz" "$(conf steam.url)"; got="$(sha256sum "$t/steam-launcher.tar.gz" | cut -d' ' -f1)"; want="$(conf steam.sha256)"
if [ "$want" = first ]; then echo "::notice title=Not checked yet::Steam's launcher $(conf steam.version): sha256 $got (write it into games/versions.conf)"; elif [ "$want" != "$got" ]; then echo "Steam's launcher isn't what was recorded ($got)"; exit 1; fi
echo "$got" > "$t/steam.sha256"
[ "$(stat -c %s "$t/steam-launcher.tar.gz")" = "$(conf steam.size)" ] || { echo "WRONG: Steam's launcher is $(stat -c %s "$t/steam-launcher.tar.gz") bytes, games/versions.conf says $(conf steam.size)"; exit 1; }
# Every controller Valve's own rules give Steam (in its launcher) is one Hearth's rules give it too.
mkdir -p "$w/launcher"; tar xzf "$t/steam-launcher.tar.gz" -C "$w/launcher" --strip-components=1
python3 "$here/games/tests/pads.py" "$w/launcher/subprojects/steam-devices/60-steam-input.rules" "$here/games/60-hearth-controllers.rules" || exit 1
chmod -R a+rX "$w/drive"; truncate -s 5G "$w/drive.img"; mkfs.ext4 -q -L GAMESTEST -d "$w/drive" "$w/drive.img"
# The system as it is, read-only, plus the test's own service.
printf 'run = /bin/sh /usr/share/hearth/games-in-vm.sh\nrestart = never\n' > "$w/zz.service"
mksquashfs "$out/root" "$w/system.sqfs" -all-root -comp zstd -Xcompression-level 3 -noappend -quiet \
  -p "etc/hearth/services/zz-gamestest.service f 644 0 0 cat $w/zz.service" -p "usr/share/hearth/games-in-vm.sh f 755 0 0 cat $here/games/tests/in-vm.sh" \
  -p "usr/share/hearth/libs32.py f 755 0 0 cat $here/games/tests/libs32.py" >/dev/null
# A disk with a data partition of its own to hold Steam and Wine's folders.
truncate -s 14G "$w/data.img"; printf 'label: gpt\nname="HEARTH-DATA", type=0FC63DAF-8483-4772-8E79-3D69D8477DE4\n' | sfdisk -q "$w/data.img"
mkfs.ext4 -q -L HEARTH-DATA -E offset=1048576 "$w/data.img" $((14 * 1024 * 1024 - 2048))k
# A handheld's memory card, in a reader of the PC's own: a part for each kind of file system, and one with nothing on it, which has to
# stay that way.
sudo apt-get install -y -qq btrfs-progs exfatprogs >/dev/null
truncate -s 1G "$w/card.img"; printf 'label: gpt\nsize=256M\nsize=256M\nsize=256M\nsize=128M\n' | sfdisk -q "$w/card.img"
truncate -s 256M "$w/p1" "$w/p2" "$w/p3"
mkfs.ext4 -q -L USD00 -E root_owner=1000:1000 "$w/p1"; mkfs.btrfs -q -L CARDB "$w/p2"; mkfs.exfat -q -L CARDX "$w/p3" >/dev/null
n=0; for p in p1 p2 p3; do dd if="$w/$p" of="$w/card.img" bs=1M seek=$((1 + 256 * n)) conv=notrunc,sparse status=none; n=$((n+1)); done
[ ! -e /dev/kvm ] || [ -w /dev/kvm ] || sudo chmod 666 /dev/kvm; accel=(); [ -w /dev/kvm ] && accel=(-enable-kvm -cpu host)
timeout 3600 qemu-system-x86_64 "${accel[@]}" -m 9216 -smp 4 -display none -vga none -device virtio-gpu-pci -serial "file:$top/test-40-games-boot.log" -no-reboot -nic user,model=virtio-net-pci \
  -kernel "$out/bzImage" -drive "file=$w/system.sqfs,format=raw,if=virtio,readonly=on" -drive "file=$w/data.img,format=raw,if=virtio" -drive "file=$w/drive.img,format=raw,if=virtio" \
  -device sdhci-pci -drive "id=card,if=none,file=$w/card.img,format=raw" -device sd-card,drive=card \
  -append "console=ttyS0 panic=-1 root=/dev/vda rootfstype=squashfs ro init=/init hearth.test.games=1" || true
mkdir -p "$w/back"; debugfs -R "rdump /back $w/back" "$w/drive.img" >/dev/null 2>&1 || true
# Steam's sign-in window by itself, its sign-in code covered (nobody is signed in). The uncovered one is gone before any picture is made.
raw="$w/back/back/steam-sign-in.png"
if [ -s "$raw" ]; then
  convert "$raw" -fuzz 2% -trim +repage "$w/sign.png" || true; rm -f "$raw"
  if [ "$(identify -format %wx%h "$w/sign.png" 2>/dev/null)" = 700x440 ] && convert "$w/sign.png" -fill '#3a3d45' -draw 'roundrectangle 459,124 658,323 10,10' "$raw"; then cp "$raw" "$top/hearth-scratch-steam-sign-in.png"
  else rm -f "$raw"; echo "no picture of Steam's sign-in window: it has another size than 700x440, so its code can't be covered"; fi
else echo "no picture of Steam's sign-in window"; fi
shopt -s nullglob; pics=("$w"/back/back/*.png "$w"/back/back/*.bmp "$w"/back/back/*.ppm)
if [ ${#pics[@]} -gt 0 ]; then montage -label '%t' "${pics[@]}" -tile 2x -geometry 960x600+8+8 "$top/hearth-scratch-games.png" || true; fi
for l in "$w"/back/back/*.log "$w"/back/back/*.txt; do echo "=== $(basename "$l")"; awk '{k = $0; sub(/^\[[^]]*\] */, "", k); sub(/^\[[^]]*\] */, "", k)} !s[k]++' "$l" | { grep -av 'crash key\|Set percent' || true; } | tail -c 60000; done > "$top/test-40-games-logs.log"
log="$top/test-40-games-boot.log"; tr -d '\r' < "$log" | grep -a '^GAMES\|^   ' | head -150 || true
grep -a '^GAMES' "$log" | tr -d '\r' | cut -c1-400 | awk 'BEGIN{ORS="%0A"} {print}' | sed 's/^/::notice title=Games::/'; echo
if grep -aq '^GAMES BAD' "$log"; then echo "::group::every log"; cut -c1-300 "$top/test-40-games-logs.log" | tail -c 150000; echo "::endgroup::"; fi
grep -aq '^GAMES DONE' "$log" || { echo "the test didn't finish:"; tail -30 "$log" | tr -d '\r'; exit 1; }
if grep -a '^GAMES BAD' "$log"; then exit 1; fi
echo "$(grep -ac '^GAMES GOOD' "$log") right, $(grep -ac '^GAMES SKIP' "$log") skipped"

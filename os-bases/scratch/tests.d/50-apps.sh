#!/usr/bin/env bash
# Every app opens (the apps part): the system starts the ordinary way in a virtual PC, from a read-only disk, as on a real PC, with a
# second disk that brings a test AppImage and a tiny Flatpak app and takes back the pictures and logs.
#   50-apps.sh OUT
set -euo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"; top="$PWD"
w="$(mktemp -d)"; trap 'sudo rm -rf "$w"' EXIT
sudo apt-get install -y -qq flatpak ostree squashfs-tools imagemagick >/dev/null 2>&1 || sudo apt-get install -y -qq flatpak ostree imagemagick
mkdir -p "$w/r"
# A test AppImage: AppImage's own runtime (pinned; it's what every AppImage begins with) and a small script.
curl -fsSL -o "$w/runtime" https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
want="$(awk '$1=="appimage-runtime"{print $2}' "$here/apps/firefox")"; got="$(sha256sum "$w/runtime" | cut -d' ' -f1)"
[ "$want" = "$got" ] || { [ "$want" = first ] && echo "AppImage runtime sha256 $got (write it into apps/firefox)"; } || { echo "the AppImage runtime isn't what was recorded ($got)"; exit 1; }
a="$w/Hearth-Test.AppDir"; mkdir -p "$a"
printf '#!/bin/sh\n{ echo "from $APPDIR"; for x in "$@"; do echo "$x"; done; } > "$HOME/appimage-ran"\n' > "$a/AppRun"; chmod 755 "$a/AppRun"
printf '[Desktop Entry]\nType=Application\nName=Hearth Test\nExec=AppRun\nIcon=hearth-test\nCategories=Utility;\n' > "$a/hearth-test.desktop"
cp "$here/../../branding/icons/png/256x256/hearth-files.png" "$a/hearth-test.png" 2>/dev/null || rsvg-convert -w 256 -h 256 "$here/../../os/branding/hearth-logo.svg" -o "$a/hearth-test.png"
ln -s hearth-test.png "$a/.DirIcon"
mksquashfs "$a" "$w/a.sqfs" -all-root -comp zstd -noappend -quiet >/dev/null
cat "$w/runtime" "$w/a.sqfs" > "$w/r/Hearth-Test.AppImage"; chmod 755 "$w/r/Hearth-Test.AppImage"
# A tiny Flatpak: a runtime with Hearth's own shell and commands (static), and an app that says what it can see.
R=fun.hearthos.TestRuntime
rt="$w/rt"; mkdir -p "$rt/files/bin" "$rt/files/lib" "$rt/files/etc"
printf '[Runtime]\nname=%s\nruntime=%s/x86_64/1\nsdk=%s/x86_64/1\n' $R $R $R > "$rt/metadata"
cp "$out/uutils/bin/coreutils" "$out/brush/bin/brush" "$rt/files/bin/"
for c in cat echo ls id; do ln -s coreutils "$rt/files/bin/$c"; done; ln -s brush "$rt/files/bin/sh"
ap="$w/ap"; mkdir -p "$ap/files/bin" "$ap/export/share/applications"
printf '[Application]\nname=fun.hearthos.Test\nruntime=%s/x86_64/1\nsdk=%s/x86_64/1\ncommand=hello\n' $R $R > "$ap/metadata"
printf '#!/bin/sh\necho "in the box: $*"\nif ls "$HOME/Documents" >/dev/null 2>&1 || ls /home/hearth/Documents >/dev/null 2>&1; then echo "sees your files"; else echo "cannot see your files"; fi\n' > "$ap/files/bin/hello"; chmod 755 "$ap/files/bin/hello"
printf '[Desktop Entry]\nType=Application\nName=Hearth Flatpak Test\nExec=flatpak run fun.hearthos.Test\nCategories=Utility;\n' > "$ap/export/share/applications/fun.hearthos.Test.desktop"
flatpak build-export --runtime --files=files -s test "$w/r/flatpak-repo" "$rt" 1 >/dev/null
flatpak build-export -s test "$w/r/flatpak-repo" "$ap" stable >/dev/null
ls "$w/r"
truncate -s 1500M "$w/results.img"; mkfs.ext4 -q -d "$w/r" "$w/results.img"

# The check is a service of its own here, added to this disk only: it opens everything, then turns the PC off.
printf 'after = dbus\nrun = /bin/sh /etc/hearth/apps-check.sh\nrestart = never\n' > "$w/check.service"
cat > "$w/check.sh" <<'S'
c=/usr/share/hearth/checks/apps_check.py
{ python3 $c quick; python3 $c full /dev/vdb; } > /run/apps-full.log 2>&1
cp /run/apps-full.log /run/apps-check/
for l in /run/log/*.log; do echo "=== $l"; tail -n 40 "$l"; done > /run/apps-check/system.log 2>&1
sync; poweroff
S
. "$(dirname "$0")/../pack.sh"
sudo mksquashfs "$out/root" "$w/system.sqfs" -all-root "${squash[@]}" -noappend -quiet -p "etc/hearth/services/zz-apps-check.service f 644 0 0 cat $w/check.service" -p "etc/hearth/apps-check.sh f 644 0 0 cat $w/check.sh" >/dev/null
[ ! -e /dev/kvm ] || [ -w /dev/kvm ] || sudo chmod 666 /dev/kvm; accel=(); [ -w /dev/kvm ] && accel=(-enable-kvm -cpu host)
timeout 2400 qemu-system-x86_64 "${accel[@]}" -m 8192 -smp 4 -display none -vga none -device virtio-gpu-pci -device virtio-keyboard-pci -device virtio-mouse-pci -serial file:"$top/test-50-apps-boot.log" -no-reboot \
  -nic user,model=virtio-net-pci -device intel-hda -device hda-duplex -kernel "$out/bzImage" \
  -drive file="$w/system.sqfs",format=raw,if=virtio,readonly=on -drive file="$w/results.img",format=raw,if=virtio \
  -append "console=ttyS0 root=/dev/vda rootfstype=squashfs ro init=/init panic=10" || true
mkdir -p "$w/back" "$top/apps-pictures"
debugfs -R "rdump / $w/back" "$w/results.img" >/dev/null 2>&1 || true
cp "$w/back/apps-full.log" "$top/test-50-apps-full.log" 2>/dev/null || true
for l in "$w"/back/logs/*.log; do [ -s "$l" ] && { echo "=== $(basename "$l")"; tail -c 3000 "$l"; }; done > "$top/test-50-apps-logs.log" 2>/dev/null || true
if ls "$w"/back/pictures/*.png >/dev/null 2>&1; then
  cp "$w"/back/pictures/*.png "$top/apps-pictures/"
  montage -label '%t' "$w"/back/pictures/*.png -tile 4x -geometry 640x360+8+8 -background '#1b1b1f' -fill white "$top/hearth-scratch-apps.png" || true
  # It goes where the other pictures go (made before this test ran).
  [ -n "${GH_TOKEN:-}" ] && gh release upload hearth-scratch-pictures "$top/hearth-scratch-apps.png" --clobber || true
fi
cat "$top/test-50-apps-full.log" 2>/dev/null || { echo "the checks didn't finish:"; tr -d '\r' < "$top/test-50-apps-boot.log" | tail -30; exit 1; }
cp "$w/back/system.log" "$top/test-50-apps-system.log" 2>/dev/null || true
if grep -q '^BAD' "$top/test-50-apps-full.log"; then
  echo "--- the programs' own logs"; tail -c 12000 "$top/test-50-apps-logs.log"
  echo "--- what went wrong"; grep -E '^BAD|^ .*(internet|picture)' "$top/test-50-apps-full.log" | cut -c1-600; exit 1
fi
[ "$(grep -c '^all right' "$top/test-50-apps-full.log")" = 2 ]

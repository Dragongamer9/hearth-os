#!/usr/bin/env bash
# An ordinary day on the desktop, in virtual PCs, with pictures (qt/day.py): files and a USB stick, the web, printing and a Store app,
# light and dark at every scale, sleep, a second person.   34-qt-day.sh OUT [files|work|looks|people|sleep ...]
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"; shift
[ $# -gt 0 ] || set -- ${DAY_PARTS:-files work looks people sleep}
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1 tesseract-ocr cups-ipp-utils mtools squashfs-tools imagemagick; do
  sudo apt-get install -y -qq "$p" >/dev/null 2>apt.err || echo "couldn't install $p: $(grep '^E:' apt.err | head -2)"; done
sudo modprobe vgem 2>/dev/null || true; sudo udevadm settle 2>/dev/null || true; sudo chmod 666 /dev/dri/* 2>/dev/null
[ -e /dev/dri/renderD128 ] || { echo "WRONG: no render node on this machine: the desktop couldn't be tried"; exit 1; }

# A USB stick from a shop, with a picture, a page and somebody's AppImage on it (AppImage's own runtime, pinned as in 50-apps.sh, and a script).
rm -rf day-stick day-app; mkdir -p day-stick day-app
cp "$here"/../../os/branding/wallpapers/hearth-cat.jpg "day-stick/Holiday photo.jpg" 2>/dev/null || cp "$(ls "$here"/../../os/branding/wallpapers/hearth-*.jpg | head -1)" "day-stick/Holiday photo.jpg"
printf 'Milk\nBread\n' > "day-stick/Shopping list.txt"
if curl -fsSL -o day-runtime https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 && [ "$(sha256sum day-runtime | cut -d' ' -f1)" = "$(awk '$1=="appimage-runtime"{print $2}' "$here/apps/firefox")" ]; then
  printf '#!/bin/sh\necho ran >> "$HOME/appimage-ran"\nnotify-send "The AppImage runs"\nexec sleep 8\n' > day-app/AppRun; chmod 755 day-app/AppRun
  printf '[Desktop Entry]\nType=Application\nName=Day Test\nExec=AppRun\nIcon=day-test\nCategories=Utility;\n' > day-app/day-test.desktop
  cp "$here/../../branding/icons/png/256x256/hearth-files.png" day-app/day-test.png; ln -s day-test.png day-app/.DirIcon
  mksquashfs day-app day.sqfs -all-root -comp zstd -noappend -quiet >/dev/null; cat day-runtime day.sqfs > day-stick/DayTest.AppImage; chmod 755 day-stick/DayTest.AppImage
else echo "WRONG: no AppImage to try (its runtime couldn't be fetched, or isn't what was recorded)"; fi

# A printer on this machine, which the virtual PC finds at 10.0.2.2: what it prints is kept in day-printed.
rm -rf day-printed day-said.log; mkdir day-printed
ippeveprinter -r off -k -d "$PWD/day-printed" -p 8631 -f application/pdf,image/pwg-raster,image/urf,image/jpeg "Den Printer" > day-printer.log 2>&1 & printer=$!
trap 'kill $printer 2>/dev/null' EXIT

bad=0
for part in "$@"; do
  d=day-disk.img; rm -f $d day-usb.img; truncate -s 40G $d; truncate -s 300M day-usb.img
  printf 'label: gpt\nstart=2048, size=83881984, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, name="HEARTH-DATA"\n' | sfdisk -q $d
  mkfs.ext4 -q -F -L HEARTH-DATA -E offset=1048576 $d 41940992k
  printf 'label: dos\nstart=2048, type=c\n' | sfdisk -q day-usb.img; mkfs.vfat -F 32 -n "HOLIDAY" --offset 2048 day-usb.img 306000 >/dev/null; mcopy -s -i day-usb.img@@1M day-stick/* ::
  timeout 2700 python3 "$here/qt/day.py" "$out" $d day-usb.img "$part" 2>&1 | tee -a day-said.log; [ "${PIPESTATUS[0]}" = 0 ] || bad=1
  if [ "$part" = files ]; then mdir -b -i day-usb.img@@1M ::; fi
  rm -f $d day-usb.img
done
tail -5 day-printer.log; echo; grep -aE '^day,|^\[ *[0-9]+ s\] WRONG|Traceback' day-said.log | cut -c1-500 | tail -30; rm -rf day-stick day-app day.sqfs day-runtime; exit $bad

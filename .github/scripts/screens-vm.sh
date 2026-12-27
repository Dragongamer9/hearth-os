#!/usr/bin/env bash
# Screens in a virtual PC: Hearth OS's own labwc and Quickshell (the released image) on a graphics card with two screens,
# the owner's TV and his cooler's LCD (their EDIDs). hosts/linux/test/screens-vm says what is tried.
#   screens-vm.sh IMAGE OUTDIR      (the repo as it was before is in $OLD, for "before" and "after")
set -uo pipefail
IMAGE=$1; OUT=$2; REPO=$(cd "$(dirname "$0")/../.." && pwd); T=$REPO/hosts/linux/test/screens-vm
mkdir -p "$OUT"; W=/mnt/screens; sudo mkdir -p "$W/m"; sudo chown "$(id -u)" "$W"
ann() { local t=$1; shift; echo "::$t title=Screens (VM)::$(echo "$*" | sed 's/%/%25/g' | cut -c1-3500)"; }
sudo apt-get update -qq >/dev/null; sudo apt-get install -y -qq qemu-system-x86 qemu-system-gui btrfs-progs socat libdrm-dev libwayland-dev wayland-protocols pkg-config gcc python3-pil >/dev/null
sudo chmod 666 /dev/kvm
P=$(pkg-config --variable=pkgdatadir wayland-protocols)/staging/drm-lease/drm-lease-v1.xml
wayland-scanner client-header "$P" "$W/drm-lease-v1-client-protocol.h"; wayland-scanner private-code "$P" "$W/drm-lease-v1.c"
gcc -O2 -Wall -Wextra -Werror -DHEARTH_WAYLAND -I"$W" -o "$W/hearth-cooler-kms" "$REPO/hosts/gamescope-hearth/hearth-cooler-kms.c" "$W/drm-lease-v1.c" $(pkg-config --cflags --libs libdrm wayland-client) > "$OUT/gcc.log" 2>&1 \
  || { ann error "the helper didn't compile: $(grep -E 'error|warning' "$OUT/gcc.log" | head -8 | tr '\n' '|')"; exit 1; }
sudo podman pull -q "$IMAGE" || exit 1        # (after the helper: it's big)
truncate -s 40G "$W/disk.img"; mkfs.btrfs -q "$W/disk.img"; sudo mount -o loop "$W/disk.img" "$W/m"
c=$(sudo podman create "$IMAGE" true); sudo podman export "$c" | sudo tar -x -C "$W/m" || { ann error "the image didn't unpack"; exit 1; }
K=$(ls "$W/m/usr/lib/modules" | sort -V | tail -1)
sudo cp "$W/m/usr/lib/modules/$K/vmlinuz" "$W/vmlinuz"; sudo cp "$W/m/usr/lib/modules/$K/initramfs.img" "$W/initrd"; sudo chmod 644 "$W/vmlinuz" "$W/initrd"
sudo mkdir -p "$W/m/ci" "$W/m/repo" "$W/m/repo-old" "$W/m/root"; [ -L "$W/m/root" ] && sudo rm "$W/m/root"; sudo mkdir -p "$W/m/root"
sudo cp "$T"/*.sh "$T"/*.py "$REPO/tools/cooler-screen-probe.py" "$W/hearth-cooler-kms" "$W/m/ci/"
[ -x "${APP:-}" ] && sudo cp "$APP" "$W/m/ci/"
sudo chmod 755 "$W/m"/ci/*
for s in tv cooler; do python3 "$T/edid.py" $s "$W/$s.bin"; sudo cp "$W/$s.bin" "$W/m/ci/"; done
for x in "$REPO:repo" "$OLD:repo-old"; do sudo mkdir -p "$W/m/${x##*:}/hosts/linux"; sudo cp -a "${x%%:*}/hosts/linux/desktop" "$W/m/${x##*:}/hosts/linux/"; done
sudo umount "$W/m"
S=$OUT/serial.log; : > "$S"
qemu-system-x86_64 -m 7168 -smp 4 -enable-kvm -cpu host -machine q35 -kernel "$W/vmlinuz" -initrd "$W/initrd" \
  -append "root=/dev/vda rw rootfstype=btrfs init=/ci/init.sh console=ttyS0,115200 selinux=0" \
  -drive file="$W/disk.img",format=raw,if=virtio -vga none -device virtio-gpu-pci,id=gpu0,max_outputs=2,xres=3840,yres=2160,max_hostmem=1G \
 -global ICH9-LPC.disable_s3=0 -display none -vnc 127.0.0.1:1,display=gpu0,head=1 -net none -serial file:"$S" -monitor unix:"$W/mon",server,nowait > "$OUT/qemu.log" 2>&1 &
q=$!; t0=$(date +%s)
python3 "$T/head2.py" 5901 640 480 "$W/edids" > "$OUT/head2.log" 2>&1 & h=$!
shot() { echo "screendump $W/s.ppm gpu0 $2" | socat - "unix-connect:$W/mon" >/dev/null 2>&1; sleep 0.7; python3 -c "
from PIL import Image
i = Image.open('$W/s.ppm').convert('RGB'); i.save('$OUT/$1.png')
print('SHOT $1', i.size, 'average', tuple(sum(p[k] for p in i.resize((16, 12)).getdata()) // 192 for k in range(3)))" >> "$OUT/shots.txt" 2>&1; }
seen=0; again=0
while kill -0 $q 2>/dev/null; do
  sleep 0.5
  grep -aq 'HCI| EDIDS-READ' "$S" && touch "$W/edids"
  n=$(grep -ac 'HCI| AGAIN' "$S"); [ "$n" -gt "$again" ] && { again=$n; touch "$W/edids.again"; }
  n=$(grep -ac 'HCI| SHOT ' "$S"); while [ "$seen" -lt "$n" ]; do seen=$((seen+1)); x=$(tr -d '\r' < "$S" | grep -a 'HCI| SHOT ' | sed -n "${seen}p" | sed 's/.*SHOT //'); case "$x" in tv-*) shot "$x" 0 ;; *) shot "$x" 1 ;; esac; done
  grep -aq 'HCI| ALL-DONE' "$S" && { sleep 3; kill $q; break; }
  grep -aq 'Entering emergency mode' "$S" && { sleep 2; kill $q; break; }
  [ $(( $(date +%s) - t0 )) -gt 2100 ] && { shot stuck 0; ann error "the virtual PC didn't finish in 35 minutes"; kill $q; break; }
done
kill $h 2>/dev/null
tr -d '\r' < "$S" | sed -n 's/^.*HCI| //p' > "$OUT/result.txt"; cat "$OUT/result.txt" "$OUT/shots.txt" 2>/dev/null
split -C 3300 "$OUT/result.txt" "$W/part."; for f in "$W"/part.*; do ann notice "$(sed 's/$/%0A/' "$f" | tr -d '\n' | sed 's/%0A/ ; /g')"; done
[ -s "$OUT/shots.txt" ] && ann notice "$(tr '\n' ';' < "$OUT/shots.txt")"
grep -q '^ALL-DONE' "$OUT/result.txt" || { ann error "it didn't get to the end: $(tr -d '\r' < "$S" | tail -25 | tr '\n' '|') $(tail -3 "$OUT/qemu.log")"; exit 1; }
b=$(grep '^BAD' "$OUT/result.txt"); [ -z "$b" ] || { ann error "$(echo "$b" | tr '\n' ';')"; exit 1; }

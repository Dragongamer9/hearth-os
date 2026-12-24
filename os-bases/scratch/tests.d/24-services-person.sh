#!/usr/bin/env bash
# The services as a normal person uses them, on a virtual PC with a USB stick, a spare drive and an NVMe drive
# (services/test/person.py).   24-services-person.sh OUT
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"
rm -f person-*.img; truncate -s 4G person-disk.img; truncate -s 600M person-stick.img; truncate -s 64M person-spare.img person-nvme.img
printf 'label: gpt\nstart=2048, size=8384512, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, name="HEARTH-DATA"\n' | sfdisk -q person-disk.img
mkfs.ext4 -q -F -L HEARTH-DATA -E offset=1048576 person-disk.img 1048064k
printf 'label: dos\nstart=2048, type=c\n' | sfdisk -q person-stick.img
mkfs.vfat -F 32 -n "FROM SHOP" --offset 2048 person-stick.img 613000 >/dev/null; echo Hello > person-hello.txt; mcopy -i person-stick.img@@1M person-hello.txt ::hello.txt
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1; do
  sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
sudo modprobe vgem 2>/dev/null || true; sudo udevadm settle 2>/dev/null || true; sudo chmod 666 /dev/dri/* 2>/dev/null
[ -e /dev/dri/renderD128 ] || { echo "WRONG: no render node on this machine: the desktop couldn't be tried"; exit 1; }
timeout 2400 python3 "$here/services/test/person.py" "$out" person-disk.img person-stick.img person-spare.img person-nvme.img; c=$?
rm -f person-*.img person-hello.txt; exit $c

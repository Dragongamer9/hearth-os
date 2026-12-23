#!/usr/bin/env bash
# Nvidia's own driver as a part: built against this kernel, laid over a copy of the system, and asked for in a virtual PC. There's
# no Nvidia card there, so what's checked is that the kernel takes the module (its symbols and version fit; it answers "no
# such device"), that nouveau gives way in the lists, and that every library in the part finds what it needs.
set -euo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"; top="$PWD"
if [ ! -f "$out/kernel-devel/Makefile" ]; then echo "skipped: this kernel was built without kernel-devel (the devices part's build.sh makes it)"; exit 0; fi
sudo apt-get install -y -qq kmod squashfs-tools >/dev/null
bash "$here/games/nvidia-layer.sh" "$out" | tee nvidia-layer.log
layer="$(ls "$out"/parts/nvidia-*.sqfs | head -1)"; w="$(mktemp -d)"; trap 'sudo rm -rf "$w"' EXIT
unsquashfs -q -n -d "$w/l" "$layer" >/dev/null; rel="$(ls "$w/l/usr/lib/modules")"
# ("!" alone doesn't stop a script here: said and stopped by hand)
if grep -q ' nouveau$' "$w/l/usr/lib/modules/$rel/modules.alias"; then echo "nouveau is still in the lists"; exit 1; fi
grep -q '^alias pci:v000010DE.* nvidia_drm$' "$w/l/usr/lib/modules/$rel/modules.alias"
# every library the part's libraries ask for is in the part or in Hearth
miss=0
for d in lib lib32; do
  for f in "$w/l/usr/$d"/*.so*; do [ -L "$f" ] && continue
    for n in $(readelf -d "$f" 2>/dev/null | sed -n 's/.*NEEDED.*\[\(.*\)\]/\1/p'); do
      if [ ! -e "$w/l/usr/$d/$n" ] && [ ! -e "$out/root/usr/$d/$n" ]; then echo "$d/$(basename "$f") asks for $n, which isn't there"; miss=$((miss+1)); fi
    done
  done
done
mkdir -p "$w/x/lib/modules/$rel" "$w/x/etc/hearth/services"
cp -a "$w/l/usr/lib/modules/$rel/." "$w/x/lib/modules/$rel/"
cat > "$w/x/nv.sh" <<'S'
exec > /dev/console 2>&1
/sbin/modprobe nvidia; dmesg 2>/dev/null | grep -i nvrm | head; cat /proc/kmsg > /run/kmsg & sleep 3; grep -iE 'nvidia|nvrm|unknown symbol|version magic|disagrees' /run/kmsg | head -20
echo "NV DONE"; echo o > /proc/sysrq-trigger; sleep 30
S
printf 'run = /bin/sh /nv.sh\nrestart = never\n' > "$w/x/etc/hearth/services/zz-nv.service"
(cd "$w/x" && find . | cpio -o -H newc --quiet --owner 0:0 | gzip -1) > "$w/x.gz"; cat "$out/initramfs.cpio.gz" "$w/x.gz" > "$w/both.gz"
accel=(); [ -w /dev/kvm ] && accel=(-enable-kvm -cpu host)
timeout 600 qemu-system-x86_64 "${accel[@]}" -m 10240 -smp 2 -display none -vga none -serial "file:$top/test-45-nvidia-boot.log" -no-reboot -nic none -kernel "$out/bzImage" -initrd "$w/both.gz" -append "console=ttyS0 panic=-1 hearth.test.nvidia=1" || true
tr -d '\r' < test-45-nvidia-boot.log | grep -aiE 'nvidia|nvrm|NV DONE|unknown symbol|version magic' | head -20
grep -aq 'NV DONE' test-45-nvidia-boot.log
if grep -aiE 'unknown symbol|version magic|disagrees about' test-45-nvidia-boot.log; then echo "the kernel doesn't take Nvidia's module"; exit 1; fi
grep -aqi 'NVRM: No NVIDIA GPU found' test-45-nvidia-boot.log
[ "$miss" = 0 ] || { echo "$miss missing libraries"; exit 1; }
echo "$(tail -1 nvidia-layer.log); the kernel takes it"

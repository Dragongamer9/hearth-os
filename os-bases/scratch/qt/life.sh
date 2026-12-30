#!/usr/bin/env bash
# A first day in a virtual PC that starts from its own drive at 1920x1080 (qt/life.py says what each part does).
#   life.sh OUT first|apps|kinds|settings|changes|hands|full|web|store|crash|rest|browser|unheard|rows|basics|packed|wifi|wifiwrong|wifiqml|wifiout|clip|speed ...
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"; shift
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1 tesseract-ocr imagemagick; do
  sudo apt-get install -y -qq "$p" >/dev/null 2>apt.err || echo "couldn't install $p: $(grep '^E:' apt.err | head -2)"; done
sudo modprobe vgem 2>/dev/null || true; sudo udevadm settle 2>/dev/null || true; sudo chmod 666 /dev/dri/* 2>/dev/null
[ -e /dev/dri/renderD128 ] || { echo "WRONG: no render node on this machine: the desktop couldn't be tried"; exit 1; }
[ -s "$out/system.sqfs" ] || { sudo mksquashfs "$out/root" "$out/system.sqfs" -all-root ${PACK:--comp zstd -Xcompression-level 6} -noappend -quiet -wildcards -e 'usr/share/hearth/proton/GE-*' 'usr/share/hearth/layers/*'; sudo chown "$(id -u)" "$out/system.sqfs"; }
export SYSTEM="$out/system.sqfs" PC_SIZE="${PC_SIZE:-1920x1080}"
bad=0
for part in "$@"; do
  SECONDS=0; web=; more=
  data=12288; [ "$part" = full ] && data=5120
  DATA_MIB=$data "$here/disk.sh" "$out" life.img 'good=a' empty || exit 1
  # as a real PC starts, and the test's shell on a line of its own
  at=$((2048 * 512)); mcopy -n -i "life.img@@$at" ::/hearth/a/cmdline life.cmd || exit 1
  sed 's/hearth.test=1//; s/ip=dhcp//; s/$/ hearth.test.shell=ttyS1 hearth.desktop=before/' life.cmd | tr -d '\n' > life.new && mcopy -o -i "life.img@@$at" life.new ::/hearth/a/cmdline || exit 1
  # (BOOT_EFI: another start program than the system's own, tried)
  [ -z "${BOOT_EFI:-}" ] || mcopy -o -i "life.img@@$at" "$BOOT_EFI" ::/EFI/BOOT/BOOTX64.EFI || exit 1
  cp /usr/share/OVMF/OVMF_VARS_4M.fd life.vars
  case "$part" in
    hands|rows) rustc --edition 2024 -O --target x86_64-unknown-linux-musl -o life-hands.img "$here/install/test/hands.rs" && truncate -s 8M life-hands.img || exit 1; more=life-hands.img ;;
    packed) for c in xz zstd; do rm -f "life-$c.img"; mksquashfs "$out/root/usr/lib/hearth-browser/firefox" "life-$c.img" -all-root -comp $c -noappend -quiet -no-progress || exit 1; ls -la "life-$c.img"; done; more="life-xz.img life-zstd.img" ;;
    web) command -v ffmpeg >/dev/null || sudo apt-get install -y -qq ffmpeg >/dev/null 2>&1
      rm -rf life-web; mkdir life-web; python3 "$here/qt/life-web.py" life-web 8900 > life-web.log 2>&1 & web=$!; sleep 15 ;;
  esac
  DAY_VARS=life.vars DAY_MORE="$more" timeout "${LIFE_SECONDS:-7200}" python3 "$here/qt/life.py" "$out" life.img - "$part" 2>&1 || bad=1
  [ -z "$web" ] || { kill $web; tail -5 life-web.log; }
  echo "$part took $SECONDS s"; rm -f life.img life.vars life.cmd life.new life-hands.img
done
exit $bad

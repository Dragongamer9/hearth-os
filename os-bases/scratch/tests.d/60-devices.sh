#!/usr/bin/env bash
# Pretend PCs: one full of parts that sleeps and wakes, one whose kernel crashes, one that hangs.
#   60-devices.sh OUT
set -uo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
out="$(realpath "$1")"
work="$(mktemp -d)"
# KEEP: a folder for the logs (the try-out's).
trap '[ -n "${KEEP:-}" ] && mkdir -p "$KEEP" && cp "$work"/*.log "$KEEP/"; rm -rf "$work"' EXIT
accel=(); [ -w /dev/kvm ] && accel=(-enable-kvm -cpu host)
clean() { tr -d '\r' < "$1" | sed 's/\x1b\[[0-9;?]*[a-zA-Z]//g'; }
fail() { echo "$1"; [ -n "${2:-}" ] && clean "$2" | grep -aE '60-devices: (WRONG|DEVICES)|\[hearth-|panic|BUG|Call Trace|suspend|PM:' | tail -45; exit 1; }

monitor() { python3 - "$work/mon" "$1" <<'PY'
import socket, sys, time
s = socket.socket(socket.AF_UNIX); s.connect(sys.argv[1]); time.sleep(0.3); s.recv(4096)
s.sendall((sys.argv[2] + '\n').encode()); time.sleep(0.5); s.close()
PY
}

# --- 1. A PC full of parts, that sleeps twice
truncate -s 256M "$work"/{nvme,sata,stick,uas}.img
mkfs.ext4 -q "$work/nvme.img"; mkfs.ext4 -q "$work/sata.img"; mkfs.vfat -F 32 -n HEARTHTEST "$work/stick.img" >/dev/null; mkfs.ext4 -q "$work/uas.img"
log="$work/full.log"
timeout 700 qemu-system-x86_64 -M q35 "${accel[@]}" -m 6144 -smp 4 -display none -vga none -global ICH9-LPC.disable_s3=0 -device virtio-gpu-pci \
  -serial stdio -monitor "unix:$work/mon,server,nowait" -no-reboot \
  -drive "file=$work/nvme.img,format=raw,if=none,id=n1" -device nvme,serial=HEARTHNVME,drive=n1 \
  -drive "file=$work/sata.img,format=raw,if=none,id=s1" -device ide-hd,drive=s1,serial=HEARTHSATA \
  -device qemu-xhci,id=xhci -drive "file=$work/stick.img,format=raw,if=none,id=u1" -device usb-storage,bus=xhci.0,drive=u1,serial=HEARTHSTICK \
  -drive "file=$work/uas.img,format=raw,if=none,id=u2" -device usb-uas,bus=xhci.0,id=uas -device scsi-hd,bus=uas.0,drive=u2 \
  -device usb-tablet,bus=xhci.0 -device usb-audio,bus=xhci.0,audiodev=a0 -audiodev none,id=a0 \
  -device intel-hda -device hda-duplex,audiodev=a0 -device i6300esb \
  -device e1000e,netdev=e1 -netdev user,id=e1 -device igb,netdev=e2 -netdev user,id=e2 -device virtio-net-pci,netdev=e3 -netdev user,id=e3 \
  -kernel "$out/bzImage" -initrd "$out/initramfs.cpio.gz" \
  -append "console=ttyS0 panic=-1 ignore_loglevel no_console_suspend hearth.test=1 hearth.test.only=1 hearth.test.parts=1 hearth.test.devices=full hearth.test.sleep=1" > "$log" 2>&1 &
qemu=$!; woke=0
for _ in $(seq 690); do
  if [ $woke = 0 ] && grep -aq 'SLEEP-DEEP: sleeping now' "$log"; then sleep 12; monitor system_wakeup; woke=1; fi
  if [ $woke = 1 ] && grep -aq 'SLEEP-IDLE: sleeping now' "$log"; then sleep 12; monitor system_powerdown; woke=2; asleep=$SECONDS; fi
  if [ $woke = 2 ] && [ $((SECONDS - asleep)) -gt 25 ] && ! grep -aq 'SLEEP-IDLE: awake' "$log"; then echo "the power button didn't wake it: a key"; monitor 'sendkey ret'; woke=3; fi
  # Not awake after a minute: no use waiting for the rest.
  if [ $woke = 3 ] && [ $((SECONDS - asleep)) -gt 60 ] && ! grep -aq 'SLEEP-IDLE: awake' "$log"; then echo "nothing woke it"; kill $qemu; break; fi
  kill -0 $qemu 2>/dev/null || break
  sleep 1
done
wait $qemu
clean "$log" | grep -aE '60-devices: ' | sed 's/.*60-devices: //'
clean "$log" | grep -aq 'CHECK-OK 60-devices' || fail "the PC full of parts isn't right" "$log"
[ "${ONLY:-}" = full ] && exit 0

# --- 2 and 3. A PC with a disk (NVMe, UEFI): its kernel crashes once, then starts and tells; then hearth-init hangs once,
# the watchdog restarts it, and it tells that too; then it's turned off and started again: "turned off properly".
disk="$work/disk.img"
"$here/disk.sh" "$out" "$disk" 'good=a' empty 'hearth.test.crash=1 hearth.test.only=1' >/dev/null || fail "the disk couldn't be made"
cp /usr/share/OVMF/OVMF_VARS_4M.fd "$work/vars.fd"
start() { # log seconds
  timeout "$2" qemu-system-x86_64 -M q35 "${accel[@]}" -m 4096 -smp 2 -display none -serial stdio -monitor none \
    -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd -drive "if=pflash,format=raw,file=$work/vars.fd" \
    -drive "file=$disk,format=raw,if=none,id=d1" -device nvme,serial=HEARTHDISK,drive=d1 -device i6300esb -action watchdog=reset \
    -nic user,model=virtio-net-pci > "$1" 2>&1
}
start "$work/crash.log" 600
clean "$work/crash.log" | grep -aq 'LAST-START-CRASHED' || fail "after a kernel crash it didn't start again and tell" "$work/crash.log"
echo "crash: $(clean "$work/crash.log" | grep -a 'LAST-START-CRASHED' | head -1)"
at=$((2048 * 512))
mcopy -n -i "$disk@@$at" ::/hearth/a/cmdline "$work/cmdline" && sed -i 's/hearth.test.crash=1/hearth.test.hang=1/' "$work/cmdline" && mcopy -o -i "$disk@@$at" "$work/cmdline" ::/hearth/a/cmdline || fail "the start line couldn't be changed"
start "$work/hang.log" 600
clean "$work/hang.log" | grep -aq 'last start: it stopped without turning off' || fail "after a hang the watchdog didn't restart it" "$work/hang.log"
echo "hang: $(clean "$work/hang.log" | grep -a 'watchdog: the PC' | head -1); it started again"
start "$work/after.log" 600
clean "$work/after.log" | grep -aq 'last start: turned off properly' || fail "a start that was turned off isn't told apart" "$work/after.log"
echo "a PC full of parts slept and woke twice; a crash and a hang restart by themselves and are told"

#!/usr/bin/env bash
# Builds Asterinas (the Rust kernel) with Hearth's start-up image and boots it in QEMU, inside Asterinas's own
# build container. Stops when hearth-init says HEARTH-BOOT-OK or HEARTH-BOOT-FAILED (or after 10 minutes).
#   kernel.sh ASTERINAS_DIR INITRAMFS LOG
set -uo pipefail
src="$1"; initramfs="$2"; log="$3"
cd "$src"
make install_osdk >/dev/null || exit 1
accel=()
[ -w /dev/kvm ] && accel=(--qemu-args="-accel kvm")
cd kernel
export QEMU_DISPLAY=none NETDEV=none
# Build first (so the time limit is for booting only).
cargo osdk build --initramfs="$initramfs" --kcmd-args="console=hvc0" --kcmd-args="HEARTH_TEST=1" --init-args="--test" || exit 1
: > "$log"
cargo osdk run --initramfs="$initramfs" --kcmd-args="console=hvc0" --kcmd-args="HEARTH_TEST=1" --init-args="--test" "${accel[@]}" > "$log" 2>&1 &
pid=$!
for _ in $(seq 600); do
  cat "$log" qemu-serial.log 2>/dev/null | grep -q 'HEARTH-BOOT-\(OK\|FAILED\)\|panicked\|The init process terminates' && break
  kill -0 "$pid" 2>/dev/null || break
  sleep 1
done
sleep 2
pkill -f qemu-system 2>/dev/null
kill "$pid" 2>/dev/null
wait "$pid" 2>/dev/null
# What the virtual machine's serial line said, too.
[ -f qemu-serial.log ] && { echo "---- serial ----"; cat qemu-serial.log; } >> "$log"
grep -q HEARTH-BOOT-OK "$log"

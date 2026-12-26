#!/usr/bin/env bash
# Firmware updates (fwupd) in a virtual PC with an NVMe drive: it's found with its version, and Settings' helper gets its answers
# (checks.d/75-firmware.sh). Only asked: nothing's firmware is written.   76-firmware.sh OUT
. "$(dirname "$0")/../install/vm.sh"
test_system
SYSTEM="$w/system.sqfs" "$here/disk.sh" "$out" "$w/fw.img" 'good=a' empty 'hearth.test.run=/dev/vdb loglevel=4'
truncate -s 1G "$w/fw-drive.img"
steps fw "$here/checks.d/75-firmware.sh" < <(echo 'for _ in $(seq 60); do [ -S /run/dbus/system_bus_socket ] && break; sleep 0.5; done; sleep 5; NVME=1 exec bash /run/test/75-firmware.sh')
"$here/run-disk.sh" "$w/fw.img" "$w/fw" "$w/fw.steps" -drive "file=$w/fw-drive.img,format=raw,if=none,id=n" -device nvme,drive=n,serial=PRETEND || fail "firmware updates"
rm -f "${w:?}"/fw*.img "${w:?}/fw.steps"
echo "$(said fw | grep -a '^75-firmware' | tr '\n' ' ')"

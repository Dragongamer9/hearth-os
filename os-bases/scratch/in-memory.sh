#!/usr/bin/env bash
# How much memory (MB) a virtual PC needs that starts from the start-up image and so keeps the whole system in memory.   in-memory.sh OUT LEAST
# The kernel gives the system half of what the start-up image itself leaves. With too little it starts all the same, with the end of the system missing
# (run 51992279194: no drive was opened, udev didn't run, and only one line of the kernel's said why). So: measured, said, and stopped here when
# this machine hasn't got that much. (pc.py asks here too.)
set -euo pipefail
size="$(sudo du -sm --exclude='usr/share/hearth/proton/GE-*' --exclude='usr/share/hearth/layers' "$1/root" | cut -f1)"
packed=$(($(stat -c %s "$1/initramfs.cpio.gz") >> 20)); need=$((2 * size + packed + 1024)); [ "$need" -ge "$2" ] || need=$2
have=$(($(awk '/^MemTotal/{print $2}' /proc/meminfo) >> 10))
echo "the system is $size MB, all of it in the virtual PC's memory: it gets $need MB" >&2
[ "$need" -le $((have - 1024)) ] || { echo "WRONG: the system is $size MB, and a virtual PC that keeps it in memory needs $need MB: this machine has $have. This test has to start from a drive instead" >&2; exit 1; }
echo "$need"

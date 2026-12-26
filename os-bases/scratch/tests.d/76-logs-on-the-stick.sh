#!/usr/bin/env bash
# A start from the USB stick that never gets to the screen, and the power button held: its logs are on the stick's own small partition, as
# a text file any PC can open, with nothing personal in it.   76-logs-on-the-stick.sh OUT
. "$(dirname "$0")/../install/vm.sh"
test_system
SYSTEM="$w/system.sqfs" HEARTH_REAL=1 DATA_MIB=1024 "$here/disk.sh" "$out" "$w/stick.img" 'good=a' empty 'console=ttyS0 hearth.test.noscreen=1' >/dev/null
at=$(sfdisk -d "$w/stick.img" | sed -n 's/.*start= *\([0-9]*\).*name="HEARTH-LOGS".*/\1/p'); [ -n "$at" ] || fail "the stick has no place for logs"
sfdisk -d "$w/stick.img" | tail -1 | grep -q HEARTH-DATA || fail "the data partition isn't the last one: it couldn't grow"
cp /usr/share/OVMF/OVMF_VARS_4M.fd "$w/stick.vars"
once() { # LOG: a start left alone, its power cut once the logs had time to come (the menu goes on by itself after 15 seconds)
  timeout 300 qemu-system-x86_64 $([ -w /dev/kvm ] && echo -enable-kvm -cpu host) -M q35 -m 3072 -smp 2 -display none -vga std -serial "file:$w/$1" -nic none \
    -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd -drive "if=pflash,format=raw,file=$w/stick.vars" \
    -device qemu-xhci,id=x -drive "file=$w/stick.img,format=raw,if=none,id=u,cache=writethrough" -device usb-storage,bus=x.0,drive=u & local pid=$!
  for _ in $(seq 240); do grep -aq 'started login' "$w/$1" 2>/dev/null && break; sleep 1; done; sleep 40
  kill -9 "$(pgrep -P $pid qemu)" 2>/dev/null || true; wait $pid 2>/dev/null || true
  tr -d '\r' < "$w/$1" > "$w/$1.txt"; has "$1" "started login"
}
file() { rm -f "$w/log.out"; mcopy -n -i "$w/stick.img@@$((at * 512))" "::/$1" "$w/log.out" || fail "$1 isn't on the stick: $(mdir -b -i "$w/stick.img@@$((at * 512))" ::/ 2>&1)"; }
once stick1; file "Hearth log 1.txt"
for t in "Nothing was sent" "had not got to the screen" "This start's logs" "hearth-init.log" "This PC's parts"; do grep -aqF -- "$t" "$w/log.out" || { mdir -i "$w/stick.img@@$((at * 512))" ::/; echo "$(wc -c < "$w/log.out") bytes, beginning: $(head -c 700 "$w/log.out" | cat -v)"; cp "$w/log.out" "$w/zz-the-log.txt"; fail "the log on the stick doesn't say: $t"; }; done
grep -qE '([0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2}' "$w/log.out" && fail "a hardware address is in it"
echo "the first one: $(wc -c < "$w/log.out") bytes"
once stick2; file "Hearth log 2.txt"
grep -qF "stopped without turning off" "$w/log.out" || fail "the second doesn't say how the start before ended"
file "Hearth log 1.txt"
fsck.vfat -n "$w/stick.img" >/dev/null 2>&1 || true
rm -f "${w:?}/stick.img"
echo "a start from the stick that never got to the screen left its logs on the stick, for any PC, twice over"

#!/usr/bin/env bash
# The graphics card's memory and the PC's (memory/), in a virtual PC. There's no graphics card there: the processor's own Vulkan is dressed up as
# one (memory/test/pretend), so this shows what's done with a card's memory, not how quick a real one is.   77-memory.sh OUT
#  1. How much of the PC's memory the graphics may use: a new amount is tried once, goes back by itself, and one that works stays.
#  2. Games, lending the card's memory, and every way that can go wrong (memory/test/in_vm.py).
# TRY: the programs for the test (memory-try, pretend/, lvp64/), made here when they aren't.
. "$(dirname "$0")/../install/vm.sh"
t="${TRY:-$w/memtry}"
if [ ! -x "$t/memory-try" ]; then
  mkdir -p "$t/pretend"; cargo build --release --manifest-path "$here/memory/Cargo.toml" -p memory-try -p pretend-card --target-dir "$out/target-try" >/dev/null 2>&1 || fail "the test's programs"
  cp "$out/target-try/release/memory-try" "$t/"; cp "$out/target-try/release/libpretend_card.so" "$t/pretend/"
fi
if [ "${ONLY_PART:-2}" = 2 ] && [ ! -d "$t/lvp64" ]; then
  bash "$here/games/tests/lavapipe.sh" "$out" "$t" >/dev/null; rm -rf "$t/lvp32"; sed -i 's#/run/games/t#/run/test#' "$t/lvp64/lvp.json"
fi
echo '{"file_format_version": "1.2.0", "layer": {"name": "VK_LAYER_TEST_pretend", "type": "GLOBAL", "library_path": "./libpretend_card.so", "api_version": "1.4.0", "implementation_version": "1", "description": "a pretend card"}}' > "$t/pretend/pretend.json"
printf 'mkdir -p /run/test && mount -o ro /dev/vdb /run/test && exec bash /run/test/run.sh\n' > "$w/mem-check"
rm -f "${w:?}/mem.sqfs"; mksquashfs "$out/root" "$w/mem.sqfs" -all-root -comp zstd -Xcompression-level 3 -noappend -quiet \
  -p "usr/share/hearth/checks.d/77-memory.sh f 755 0 0 cat $w/mem-check" -wildcards -e 'usr/share/hearth/checks.d/*' 'usr/share/hearth/layers/*' 'usr/share/hearth/proton/*'

if [ "${ONLY_PART:-1}" = 1 ]; then
SYSTEM="$w/mem.sqfs" DATA_MIB=1024 "$here/disk.sh" "$out" "$w/mem.img" 'good=a' empty >/dev/null
mcopy -n -i "$w/mem.img@@$((2048 * 512))" ::/hearth/a/cmdline "$w/cmdline.0"
line() { sed "s/ hearth.test=1//; s|\$| $1|" "$w/cmdline.0" | tr -d '\n' > "$w/cmdline"; echo >> "$w/cmdline"; mcopy -o -i "$w/mem.img@@$((2048 * 512))" "$w/cmdline" ::/hearth/a/cmdline; }
# (the serial line's own screen card loads ttm, the part of the kernel that takes the amount; AMD's own driver isn't shown here)
try() { # NAME, its steps on stdin: a start that gets to the screen
  steps "$1"; line "hearth.test=1 hearth.test.run=/dev/vdb"; MEM=12288 "$here/run-disk.sh" "$w/mem.img" "$w/$1" "$w/$1.steps" || fail "$1"; }
power_cut() { # NAME TEXT: an ordinary start, its power cut once it has said TEXT
  local log="$w/$1" pid; line "loglevel=4"
  timeout 300 qemu-system-x86_64 $([ -w /dev/kvm ] && echo -enable-kvm -cpu host) -m 12288 -smp 2 -display none -serial "file:$log" \
    -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd -drive "file=$w/mem.img,format=raw,if=virtio,cache=writethrough" -nic none & pid=$!
  for _ in $(seq 800); do grep -aqF -- "$2" "$log" 2>/dev/null && break; sleep 0.2; done
  kill -9 "$(pgrep -P $pid qemu)" 2>/dev/null || true; wait $pid 2>/dev/null || true
  tr -d '\r' < "$log" | sed 's/\x1b\[[0-9;?]*[a-zA-Z]//g' > "$log.txt"; has "$1" "$2"; }
look='for _ in $(seq 60); do [ -e /run/hearth/drivers-loaded ] && break; sleep 1; done; sleep 2; P="$(cat /sys/module/ttm/parameters/pages_limit)"; echo "PAGES $P"; cat /data/system/graphics-memory.json 2>/dev/null; mkdir -p /run/brackhorn/memory; echo "{}" > /run/brackhorn/memory/test.json; '
uses='the graphics may use'
try gm1 < <(echo "$look"'brackhorn-memory limit 30 && exit 1; brackhorn-memory limit 7')
own="$(said gm1 | sed -n 's/^.*PAGES \([0-9]*\).*/\1/p' | head -1)"; [ "${own:-0}" -gt 1000000 ] || fail "ttm isn't there: '$own'"
power_cut gm2 "$uses 7 GB"
try gm3 < <(echo "$look[ \"\$P\" = $own ] || exit 1; brackhorn-memory limit 6"); has gm3 GRAPHICS-MEMORY-WENT-BACK
try gm4 < <(echo "$look[ \"\$P\" = 1572864 ]"); has gm4 "6 GB works: it stays"
power_cut gm5 "$uses 6 GB"
try gm6 < <(echo "$look[ \"\$P\" = 1572864 ]"); hasnt gm6 WENT-BACK
power_cut gm7 "$uses 6 GB"; power_cut gm8 "$uses 6 GB"
try gm9 < <(echo "$look[ \"\$P\" = $own ]"); has gm9 "the last two starts with it never got to the screen"
# an amount that leaves nothing for programs, and a file that's damaged: the PC starts, with Linux's own
try gm10 < <(echo "$look"'echo "{\"gb\": 11, \"state\": \"good\"}" > /data/system/graphics-memory.json')
try gm11 < <(echo "$look[ \"\$P\" = $own ] && echo '{half' > /data/system/graphics-memory.json"); has gm11 WENT-BACK
try gm12 < <(echo "$look[ \"\$P\" = $own ]")
rm -f "$w/mem.img"
echo "GRAPHICS-MEMORY: tried once, goes back by itself, one that works stays (Linux's own here: $own pages)"
fi

if [ "${ONLY_PART:-2}" = 2 ]; then
SYSTEM="$w/mem.sqfs" DATA_MIB=3000 "$here/disk.sh" "$out" "$w/mem.img" 'good=a' empty 'hearth.test.only=1 hearth.test.parts=1 loglevel=4'
steps lend "$t/memory-try" "$t/pretend" "$t/lvp64" "$here/memory/test/in_vm.py" <<'S'
exec > /dev/console 2>&1
exec python3 -B /run/test/in_vm.py
S
MEM=4096 SECONDS_MOST=3000 "$here/run-disk.sh" "$w/mem.img" "$w/lend" "$w/lend.steps" || { said lend | grep -a '77-memory\|memory:\|Traceback\|Error' | tail -60; fail "lending"; }
said lend | grep -a '77-memory' | tail -60
! said lend | grep -aq '77-memory: WRONG' || fail "lending"
fi
rm -f "${w:?}"/mem.img "${w:?}/mem.sqfs"

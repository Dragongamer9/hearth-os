#!/usr/bin/env bash
# Nvidia's own driver, from a disk in a virtual PC. There's no Nvidia card there, so one is pretended (hearth.test.nvidia=): what's
# shown is that the layer goes on top only with a card, that the kernel takes its signed modules, and that every way it can
# go wrong ends with a screen and is said. That it draws on a real card isn't shown here.   63-nvidia.sh OUT
. "$(dirname "$0")/../install/vm.sh"
[ -n "$(ls "$out"/root/usr/share/hearth/layers/nvidia-*.sqfs 2>/dev/null)" ] || fail "Nvidia's driver isn't in the system"
grep -q '^2F04 .*RTX 5070' "$out/root/usr/share/hearth/nvidia-cards" || fail "the RTX 5070 isn't in the list of cards"
[ ! -e "$out/root/usr/lib/libGLX_nvidia.so.0" ] || fail "Nvidia's libraries are in the system itself"
rm -f "$w/nv.sqfs"; mksquashfs "$out/root" "$w/nv.sqfs" -all-root -comp zstd -Xcompression-level 3 -noappend -quiet -wildcards -e 'usr/share/hearth/proton/GE-*'
SYSTEM="$w/nv.sqfs" DATA_MIB=1024 "$here/disk.sh" "$out" "$w/nv.img" 'good=a' empty >/dev/null
mcopy -n -i "$w/nv.img@@$((2048 * 512))" ::/hearth/a/cmdline "$w/cmdline.0"
line() { # the start line: the usual one without the checks, and more
  sed "s/ hearth.test=1//; s|\$| $1|" "$w/cmdline.0" | tr -d '\n' > "$w/cmdline"; echo >> "$w/cmdline"
  mcopy -o -i "$w/nv.img@@$((2048 * 512))" "$w/cmdline" ::/hearth/a/cmdline
}
run() { "$here/run-disk.sh" "$w/nv.img" "$w/$1" "$w/$1.steps" -m 4096 || fail "$1"; }
until_said() { # LOG TEXT SECONDS: an ordinary start, its power cut once it has said TEXT
  local log="$w/$1" pid
  timeout 420 qemu-system-x86_64 $([ -w /dev/kvm ] && echo -enable-kvm -cpu host) -m 4096 -smp 2 -display none -serial "file:$log" -vga none -device virtio-vga \
    -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd -drive "file=$w/nv.img,format=raw,if=virtio,cache=writethrough" -nic none & pid=$!
  for _ in $(seq "$(($3 * 4))"); do grep -aqF -- "$2" "$log" 2>/dev/null && break; sleep 0.25; done
  sleep "${4:-0}"; kill -9 "$(pgrep -P $pid qemu)" 2>/dev/null || true; wait $pid 2>/dev/null || true
  tr -d '\r' < "$log" | sed 's/\x1b\[[0-9;?]*[a-zA-Z]//g' > "$log.txt"; has "$1" "$2"
}

# 1. No card: nothing of it is on top.
steps nocard < <(echo '[ ! -e /usr/lib/libGLX_nvidia.so.0 ] && [ ! -e /run/hearth/graphics.json ] && [ ! -e /data/system/graphics.json ]')
line "hearth.test=1 hearth.test.run=/dev/vdb"; run nocard; hasnt nocard "graphics:"

# 2. A card that the driver doesn't take: nouveau in the same start, said. Its modules are signed with this kernel's key.
steps falls < <(cat <<'S'
for _ in $(seq 60); do [ -e /run/hearth/drivers-loaded ] && break; sleep 1; done
hearth-graphics; cat /run/hearth/problems
grep -E '^(nvidia|nouveau)' /proc/modules
[ -e /usr/lib/libGLX_nvidia.so.0 ] && [ -s /usr/share/licenses/nvidia/LICENSE ] || { echo "the layer isn't on top"; exit 1; }
grep -q 'No NVIDIA GPU found' /run/log/kernel.log || { echo "nvidia.ko never looked for a card"; grep -iE 'nvidia|nvrm|module' /run/log/kernel.log | tail; exit 1; }
grep -iE 'verification failed|unknown symbol|version magic|disagrees' /run/log/kernel.log && exit 1
t=$(cat /proc/sys/kernel/tainted); echo "tainted: $t"; [ $((t & 8192)) = 0 ] || { echo "unsigned"; exit 1; }
grep -q '^nvidia' /proc/modules && { echo "nvidia is still in the kernel"; exit 1; }
grep -q '^nouveau ' /proc/modules || { echo "nouveau isn't loaded"; exit 1; }
nvidia-smi; r=$?; [ $r != 127 ] && [ $r != 126 ] || exit 1
grep -q '"driver":"nouveau"' /run/hearth/graphics.json && grep -q NVIDIA-FELL-BACK /run/hearth/problems && echo SAME-START-FALLBACK
S
)
line "hearth.test=1 hearth.test.nvidia=card hearth.test.run=/dev/vdb"; run falls; has falls SAME-START-FALLBACK

# 3. The same in an ordinary start: the sign-in screen comes up on the other card, with Nvidia's libraries there. That was the second
# time, so the next start leaves it out; and a person can ask for it again.
line "hearth.test.nvidia=card"; until_said ordinary 'running slot a (the main one)' 240; has ordinary NVIDIA-FELL-BACK
steps off < <(cat <<'S'
[ ! -e /usr/lib/libGLX_nvidia.so.0 ] || exit 1; hearth-graphics | tee /tmp/g; grep -q '"failed":2' /tmp/g || exit 1
hearth-graphics again && echo ASKED-AGAIN
S
)
line "hearth.test=1 hearth.test.nvidia=card hearth.test.run=/dev/vdb"; run off; has off 'it went wrong 2 times'; has off ASKED-AGAIN

# 4. The driver takes the card and no screen comes (the power is cut before one does): the next start goes without it, then
# once more, then not any more. A start that gets to the screen is a good one.
line "hearth.test.nvidia=black"; took="a test: Nvidia's driver took the card"; without='the last start with it never got to the screen'
until_said black1 "$took" 120 2; until_said black2 "$without" 120 2; until_said black3 "$took" 120 2; until_said black4 "$without" 120 2
until_said black5 'it went wrong 2 times' 120
steps good2 < <(cat <<'S'
n=/home/hearth/Documents/n; echo x >> $n; for _ in $(seq 60); do [ -e /run/hearth/drivers-loaded ] && break; sleep 1; done; sleep 2; hearth-graphics
grep -q '"driver":"nvidia"' /run/hearth/graphics.json || exit 1
[ "$(wc -l < $n)" -ge 3 ] && echo KEPT-ON && exit 0; exit 10
S
)
line "hearth.test=1 hearth.test.nvidia=0 hearth.test.run=/dev/vdb"; steps again < <(echo 'hearth-graphics again'); run again
line "hearth.test=1 hearth.test.nvidia=black hearth.test.run=/dev/vdb"; run good2; has good2 KEPT-ON

# 5. Its part of the system is damaged: the start goes on without it.
steps broken < <(echo '[ ! -e /usr/lib/libGLX_nvidia.so.0 ] && cat /run/hearth/problems')
rm -rf "${w:?}/bad"; mkdir "$w/bad"; f="$(basename "$(ls "$out"/root/usr/share/hearth/layers/nvidia-*.sqfs)")"; head -c 1000000 /dev/zero > "$w/bad/$f"
rm -f "$w/nv.sqfs"; mksquashfs "$out/root" "$w/nv.sqfs" -all-root -comp zstd -Xcompression-level 3 -noappend -quiet -p "usr/share/hearth/layers/$f f 644 0 0 cat $w/bad/$f" -wildcards -e 'usr/share/hearth/proton/GE-*' "usr/share/hearth/layers/$f"
SYSTEM="$w/nv.sqfs" DATA_MIB=1024 "$here/disk.sh" "$out" "$w/nv.img" 'good=a' empty >/dev/null
line "hearth.test=1 hearth.test.nvidia=card hearth.test.run=/dev/vdb"; run broken; has broken NVIDIA-FELL-BACK
rm -f "$w"/nv.sqfs "$w"/nv.img
echo "Nvidia's driver goes on top only with a card; its signed modules load; every failure ended with a screen and was said"

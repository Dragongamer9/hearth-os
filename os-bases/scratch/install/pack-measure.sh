#!/usr/bin/env bash
# Which way of packing the system is best to start programs from: for each, its size, how long packing takes, and with nothing in
# memory: 4,000 small reads here and there in programs and libraries, the browser's files read once, and every file's first bytes.
#   pack-measure.sh OUT ["comp level block" ...]
set -euo pipefail
out="$(realpath "$1")"; shift; w="$out/pack-measure"; mkdir -p "$w/at"
[ $# -gt 0 ] || set -- "xz - 128K" "zstd 15 128K" "zstd 19 128K" "zstd 19 64K" "zstd 19 256K" "zstd 19 1M" "zstd 22 128K"
trap 'sudo umount "$w/at" 2>/dev/null || true' EXIT
cat > "$w/read.py" <<'P'
import os, random, sys, time
top = sys.argv[1]; random.seed(7)
def cold():
    os.sync(); open('/proc/sys/vm/drop_caches', 'w').write('3')
files = []
for d, _, n in os.walk(top + '/usr/lib'):
    for f in n:
        p = os.path.join(d, f)
        if not os.path.islink(p) and os.path.isfile(p) and '.so' in f and os.path.getsize(p) > 200000: files.append(p)
files.sort(); at = []
for _ in range(4000):
    p = random.choice(files); at.append((p, random.randrange(os.path.getsize(p) // 4096) * 4096))
took = []
for _ in range(3):
    cold(); t = time.time()
    for p, o in at:
        h = os.open(p, os.O_RDONLY); os.posix_fadvise(h, 0, 0, os.POSIX_FADV_RANDOM); os.pread(h, 4096, o); os.close(h)
    took.append(time.time() - t)
small = sorted(took)[1]
b = [os.path.join(d, f) for d, _, n in os.walk(top + '/usr/lib/hearth-browser') for f in n]
b = sorted(p for p in b if os.path.isfile(p) and not os.path.islink(p))
took = []
for _ in range(3):
    cold(); t = time.time()
    for p in b: open(p, 'rb').read()
    took.append(time.time() - t)
whole = sorted(took)[1]
cold(); t = time.time()
for d, _, n in os.walk(top + '/usr/share'):
    for f in n:
        p = os.path.join(d, f)
        if os.path.isfile(p) and not os.path.islink(p): open(p, 'rb').read(4096)
print('4,000 small reads %.2f s | the browser read once %.2f s (%d files) | first bytes of /usr/share %.2f s' % (small, whole, len(b), time.time() - t))
P
for how in "$@"; do
  read -r c l b <<< "$how"; o=(-comp "$c" -b "$b"); [ "$l" = - ] || o+=(-Xcompression-level "$l")
  rm -f "$w/s.sqfs"; t=$SECONDS; sudo mksquashfs "$out/root" "$w/s.sqfs" -all-root "${o[@]}" -noappend -quiet >/dev/null
  t=$((SECONDS - t)); sudo mount -o loop,ro "$w/s.sqfs" "$w/at"
  echo "PACK $c level $l block $b: $(($(stat -c %s "$w/s.sqfs") >> 20)) MB, packed in $t s | $(sudo python3 -I "$w/read.py" "$w/at")"; sudo umount "$w/at"
done

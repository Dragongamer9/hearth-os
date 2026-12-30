#!/usr/bin/env bash
# A normal start on a pretend PC with a screen: the start-up picture comes soon, stays while the graphics card's own driver
# takes the screen over from the firmware's, and goes only when the desktop shows (no black or text in between).
#   62-start-picture.sh OUT
set -uo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"; out="$(realpath "$1")"
work="$(mktemp -d)"
trap '[ -n "${KEEP:-}" ] && mkdir -p "$KEEP" && cp "$work"/*.log "$work"/*.png "$KEEP/" 2>/dev/null; rm -rf "$work"' EXIT
[ ! -e /dev/kvm ] || [ -w /dev/kvm ] || sudo chmod 666 /dev/kvm; accel=(); [ -w /dev/kvm ] && accel=(-enable-kvm -cpu host)
DATA_MIB=1024 "$here/disk.sh" "$out" "$work/disk.img" 'good=a' empty >/dev/null || { echo "WRONG: the disk couldn't be made"; exit 1; }
at=$((2048 * 512)); mcopy -n -i "$work/disk.img@@$at" ::/hearth/a/cmdline "$work/cmdline"
# As a real PC starts it: nothing on the screen but the picture, no checks.
sed -i 's/hearth.test=1//; s/ip=dhcp//; s/$/ quiet loglevel=3 vt.global_cursor_default=0/' "$work/cmdline"; tr -d '\n' < "$work/cmdline" > "$work/c" && mcopy -o -i "$work/disk.img@@$at" "$work/c" ::/hearth/a/cmdline
cp /usr/share/OVMF/OVMF_VARS_4M.fd "$work/vars.fd"
timeout 150 qemu-system-x86_64 -M q35 "${accel[@]}" -m 4096 -smp 4 -display none -vga std -serial "file:$work/start.log" -monitor "unix:$work/mon,server,nowait" \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd -drive "if=pflash,format=raw,file=$work/vars.fd" \
  -drive "file=$work/disk.img,format=raw,if=none,id=d1" -device nvme,serial=HEARTHDISK,drive=d1 -device virtio-keyboard-pci -device virtio-mouse-pci -nic none &
qemu=$!
python3 - "$work" <<'PY'
import os, socket, sys, time
work = sys.argv[1]
for _ in range(50):
    try:
        s = socket.socket(socket.AF_UNIX); s.connect(work + '/mon'); break
    except OSError:
        time.sleep(0.1)
s.settimeout(5)
def answer():
    got = b''
    while not got.rstrip().endswith(b'(qemu)'):
        more = s.recv(4096)
        if not more:
            raise EOFError
        got += more
def ask(cmd):
    s.sendall((cmd + '\n').encode()); answer()
def look(path):
    with open(path, 'rb') as f:
        d = f.read()
    head, size, top, px = d.split(b'\n', 3) if d[:2] == b'P6' else (b'', b'0 0', b'', b'')
    w, h = map(int, size.split())
    n = orange = lit = 0
    for i in range(0, w * h * 3 - 3, 3 * 97):
        r, g, b = px[i], px[i + 1], px[i + 2]
        n += 1; orange += r > 210 and 100 < g < 215 and b < 140 and r - b > 90; lit += r + g + b > 24
    if not n or lit < n * 0.02:
        return 'dark'
    if orange <= n * 0.0006:   # (the beast's horns)
        return 'other'
    # The sign-in and first start's pages have a flame of their own: the start-up picture is the first one seen, at any size.
    cells = [sum(px[(y * h // 36 * w + x * w // 64) * 3:][:3]) for y in range(1, 36) for x in range(64)]
    first.extend(cells if not first else [])
    bright = [i for i, c in enumerate(first) if c > 150]
    return 'flame' if sum(abs(cells[i] - first[i]) < 150 for i in bright) > len(bright) * 0.6 else 'other'
first = []
answer()
begun = time.time(); seen = []; kept = 0
while time.time() - begun < 75:
    p = work + '/f.ppm'
    try:
        ask('screendump ' + p)
        k = look(p)
    except EOFError:
        break
    except (OSError, ValueError, IndexError) as e:
        # the screen isn't there yet, or is being set anew
        print(f'no look at {time.time() - begun:.1f} s: {e}'); time.sleep(0.2); continue
    if not seen or seen[-1][0] != k:
        seen.append([k, time.time() - begun, 1]); os.system(f'pnmtopng {p} > {work}/{len(seen):02d}-{k}.png 2>/dev/null')
    else:
        seen[-1][2] += 1
    time.sleep(0.15)
ask_quit = s.sendall(b'quit\n')
print('the screen: ' + ', '.join(f'{k} from {t:.1f} s ({n} looks)' for k, t, n in seen))
flames = [i for i, x in enumerate(seen) if x[0] == 'flame']
if not flames:
    print('WRONG: the start-up picture never showed'); sys.exit(1)
between = seen[flames[0]:flames[-1] + 1]
# (A desktop that takes the screen and fails leaves it empty for as long as it tries: a second or so.)
gaps = [x for x in between if x[0] != 'flame' and x[2] > 6]
if gaps:
    print(f'WRONG: the picture went away in between: {gaps}'); sys.exit(1)
after = seen[flames[-1] + 1:]
# Black afterwards is right only when it's the desktop that has the screen (the picture's own log says so, below).
if after and after[0][0] == 'dark' and after[0][2] > 3:
    print(f'black after the picture: {after[0]}'); sys.exit(3)
print('the start-up picture stayed until ' + ('the next thing showed' if after else 'the end'))
PY
r=$?
wait $qemu 2>/dev/null
# This start's logs, off its data partition (read only).
start=$(sfdisk -d "$work/disk.img" | sed -n 's/.*start= *\([0-9]*\).*name="HEARTH-DATA".*/\1/p')
dd if="$work/disk.img" of="$work/data.img" bs=512 skip="$start" status=none
# (what the disk hadn't written into place yet is in its journal)
e2fsck -fy "$work/data.img" >/dev/null 2>&1
for f in splash desktop firehold start-times; do
  n=$f.log; [ $f = start-times ] && n=$f
  debugfs -R "cat /system/log/0/$n" "$work/data.img" 2>/dev/null | sed 's/\x1b\[[0-9;?]*[a-zA-Z]//g' | tail -12 | cut -c1-300 | sed "s/^/$f: /" | tee -a "$work/kept.log"
done
if [ $r = 3 ]; then
  grep -q '^splash: .*the desktop has the screen' "$work/kept.log" || { echo "WRONG: the picture went before the desktop had the screen"; exit 1; }
  echo "the start-up picture stayed until the desktop took the screen; the desktop itself then showed nothing (its part's to check)"; r=0
fi
[ $r = 0 ] && echo "the start-up picture came with the first screen and stayed until the desktop had it"
exit $r

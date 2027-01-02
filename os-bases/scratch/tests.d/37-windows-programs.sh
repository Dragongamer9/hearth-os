#!/usr/bin/env bash
# Real Windows programs on the finished system, a 32 bit one and a 64 bit one as their makers publish them, each opened by a person through the desktop's box
# with our own layer (brackhorn-programs, brackhorn-exe): they do their work on the person's files, and can't reach what they aren't allowed
# (session/windows_programs.py, in a virtual PC).   37-windows-programs.sh OUT
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"
for f in bin/brackhorn-exe usr/lib/brackhorn/brackhorn-programs bin/bwrap; do [ -x "$out/root/$f" ] || { echo "WRONG: $f isn't in this system"; exit 1; }; done
w="$(mktemp -d)"; trap 'rm -rf "${w:?}"' EXIT; mkdir "$w/d"
# 7-Zip's small one (32 bit, LGPL-2.1-or-later) and Zstandard (64 bit, BSD-3-Clause): only fetched for this test, nothing of them is in the system.
get() { curl -fsSL --retry 5 --retry-all-errors -o "$w/$3" "$1" && echo "$2  $w/$3" | sha256sum -c --quiet - || { echo "WRONG: $3 couldn't be fetched, or isn't what was recorded"; exit 1; }; }
get https://github.com/ip7z/7zip/releases/download/24.09/7zr.exe d2c0045523cf053a6b43f9315e9672fc2535f06aeadd4ffa53c729cd8b2b6dfe d/7zr.exe
get https://github.com/facebook/zstd/releases/download/v1.5.6/zstd-v1.5.6-win64.zip 7b4eff6719990e38aca93a4844c2e86a1935090625c4611f7e89675e999c56cc zstd.zip
python3 -c 'import sys, zipfile; z = zipfile.ZipFile(sys.argv[1]); open(sys.argv[2], "wb").write(z.read(next(n for n in z.namelist() if n.endswith("/zstd.exe"))))' "$w/zstd.zip" "$w/d/zstd.exe" || exit 1
cp "$here/session/windows_inside.py" "$w/d/inside.py"
truncate -s 32M windows.two; mkfs.ext4 -q -F -d "$w/d" windows.two || exit 1
DATA_MIB=2048 "$here/disk.sh" "$out" windows.img 'good=a' empty || exit 1
at=$((2048 * 512)); mcopy -n -i "windows.img@@$at" ::/hearth/a/cmdline windows.cmd || exit 1
sed 's/hearth.test=1//; s/$/ hearth.test.shell=ttyS1/' windows.cmd | tr -d '\n' > windows.new && mcopy -o -i "windows.img@@$at" windows.new ::/hearth/a/cmdline || exit 1
cp /usr/share/OVMF/OVMF_VARS_4M.fd windows.vars
timeout 1200 python3 "$here/session/windows_programs.py" windows.img windows.vars windows.two; c=$?
rm -f windows.img windows.vars windows.two windows.cmd windows.new; exit $c

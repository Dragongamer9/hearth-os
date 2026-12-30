#!/usr/bin/env bash
# How long a start takes, step by step, three times over, and how big Hearth is, measured the same way in every run: from an NVMe drive, as an
# installed Hearth starts. (Memory and the processor at rest: 33-session-at-rest.sh.) The numbers are in the run's notes; past
# the limits it fails.   66-how-big-how-fast.sh OUT
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"
MOST_MS="${MOST_MS:-25000}"     # from the kernel's start to the first page, in a virtual PC that draws on its processor
w="${out:?}/how-fast"; mkdir -p "$w"
DATA_MIB=2048 HEARTH_REAL=1 "$here/disk.sh" "$out" "$w/pc.img" 'good=a' empty 'hearth.test.shell=ttyS1 hearth.desktop=before' >/dev/null || { echo "WRONG: the disk couldn't be made"; exit 1; }
# (not the stick: no menu, and its drives aren't locked)
mdel -i "$w/pc.img@@1M" ::/hearth/installer || exit 1
packed=$(($(stat -c %s "$out/system-real.sqfs") >> 20)); cp /usr/share/OVMF/OVMF_VARS_4M.fd "$w/vars"
(cd "$w" && python3 "$here/session/how_fast.py" "$here" "$MOST_MS") || exit 1
# A 32 GB drive's slots hold 4 GiB each, and an update has to fit with room to grow (install.rs, divide).
[ $((packed * 3 / 2)) -le 4096 ] || { echo "WRONG: the system is $packed MB packed: it doesn't fit a 32 GB drive any more"; exit 1; }
echo "::notice title=How big, how fast::the system is $packed MB packed ($(sudo du -sm "$out/root" | cut -f1) MB unpacked); $(cat "$w/said")"
echo "the system is $packed MB packed; $(cat "$w/said")"

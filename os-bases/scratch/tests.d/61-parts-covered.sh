#!/usr/bin/env bash
# Every part known to be in the owner's PCs (devices/parts) has a driver in this kernel.
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
python3 -B "$here/session/test_answers.py" || exit 1     # (the tests' own line into the virtual PC gets a shell that answers, wherever it's cut)
python3 "$here/devices/test_devices.py"
python3 "$here/devices/coverage.py" "$1/modules/lib/modules/$(cat "$1/kernel-version")" "$here/devices/parts"
python3 "$here/devices/microcode.py" "$1/ucode.img"

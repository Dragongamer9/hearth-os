#!/usr/bin/env bash
# A PC with a cooler's little screen beside its real one (the owner's desktop PC): sign-up, sign-in and the installer are never on the
# little one while there's another, whichever is listed first, also when the big one comes late or goes.   74-two-screens.sh OUT
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"
timeout 1200 python3 "$here/session/two_screens.py" "$out" || exit 1
echo "sign-up, sign-in and the installer stay off a cooler's little screen: listed first, with a big one that comes late, and one that's unplugged"

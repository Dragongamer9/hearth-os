#!/bin/sh
# Launch a supplied PhotoCraft binary on the private display, without integration.
# python3 tools/test-nested.py --scale 2 -- sh tools/test-photocraft.sh /path/to/photocraft
set -eu
cd "$(dirname "$0")/.."
case "${XDG_CONFIG_HOME:-}" in /tmp/lumen-test-*/config) ;; *) echo "Use tools/test-nested.py" >&2; exit 1;; esac
test "$#" -eq 1 && test -x "$1"
export LUMEN_PHOTOCRAFT_BIN="$1"
export PHOTOCRAFT_NO_DESKTOP_INTEGRATION=1
unset LUMEN_TEST_EXIT
log="$XDG_STATE_HOME/photocraft-test.log"
LUMEN_LOG='info,smithay=warn' \
    LUMEN_DEV_SPAWN='timeout 6s "$LUMEN_PHOTOCRAFT_BIN"' \
    LUMEN_TEST_SCREENSHOT="$XDG_STATE_HOME/photocraft-test.png" \
    LUMEN_TEST_DELAY=5 \
    timeout 12s "${LUMEN_BUILD_DIR:-target/debug}/lumen" --nested >"$log" 2>&1 && result=0 || result=$?
# The compositor is bounded by timeout; the app's shorter timeout bounds its
# separate process group. This smoke test does not synthesize drawing/panning.
test "$result" -eq 124
grep -q 'window mapped title="PhotoCraft"' "$log"
grep -q 'test screenshot written' "$log"
if grep -Eq 'BAD_SURFACE|non-existent source|ProtocolError|panicked' "$log"; then
    echo "FAIL PhotoCraft backend regression ($log)" >&2
    exit 1
fi
echo "PASS private PhotoCraft launch, screenshot, and EGL/timer diagnostics ($log)"

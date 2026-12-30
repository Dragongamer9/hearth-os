#!/bin/sh
# Run using tools/test-nested.py at 1.25x and 2x output scales.
set -eu
cd "$(dirname "$0")/.."
BUILD_DIR="${LUMEN_BUILD_DIR:-target/debug}"
LOG_DIR=$(mktemp -d /tmp/lumen-x11-windows.XXXXXX)
export LUMEN_TEST_X11_WINDOWS=1
export LUMEN_X11_CLICK_RESULT="$LOG_DIR/click-result"
export LUMEN_DEV_SPAWN="'$BUILD_DIR/examples/x11-window-client'"
LUMEN_LOG='info,smithay=warn' timeout 20s "$BUILD_DIR/lumen" --nested >"$LOG_DIR/test.log" 2>&1
if ! grep -q 'X11 windows regression: completed.*passed=true' "$LOG_DIR/test.log" \
    || grep -Eq 'ProtocolError|panicked' "$LOG_DIR/test.log"; then
    echo "FAIL X11 scaled windows (see $LOG_DIR/test.log)" >&2
    exit 1
fi
echo "PASS scaled X11 movement, popup position, modal close and CSD click (see $LOG_DIR/test.log)"

#!/bin/sh
# Test compositor cursor ownership using a real Files window in nested Lumen.
# Build first: toolbox run -c lumen-dev cargo build --release --workspace
set -eu
cd "$(dirname "$0")/.."
BUILD_DIR="${LUMEN_BUILD_DIR:-target/release}"
LOG_DIR=$(mktemp -d "${TMPDIR:-/tmp}/lumen-cursor-test.XXXXXX")
if ! LUMEN_LOG='info,smithay=warn' LUMEN_TEST_CURSOR=1 \
    LUMEN_DEV_SPAWN="'$BUILD_DIR/lumen-files'" \
    timeout 15s "$BUILD_DIR/lumen" --nested >"$LOG_DIR/cursor.log" 2>&1; then
    echo "FAIL cursor test (see $LOG_DIR/cursor.log)" >&2
    exit 1
fi
if ! grep -q 'cursor regression: completed passed=true' "$LOG_DIR/cursor.log" \
    || grep -Eq 'ProtocolError|panicked' "$LOG_DIR/cursor.log"; then
    echo "FAIL cursor assertions (see $LOG_DIR/cursor.log)" >&2
    exit 1
fi
echo "PASS cursor ownership, stationary window entry and client cursor preservation"
echo "Cursor test log: $LOG_DIR/cursor.log"

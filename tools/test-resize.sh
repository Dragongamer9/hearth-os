#!/bin/sh
# Exercise actual border hit testing and pointer grabs in isolated nested windows.
# Build first: toolbox run -c lumen-dev cargo build --release --workspace
set -eu
cd "$(dirname "$0")/.."
BUILD_DIR="${LUMEN_BUILD_DIR:-target/release}"
LOG_DIR=$(mktemp -d "${TMPDIR:-/tmp}/lumen-resize-test.XXXXXX")
for spec in files:tl files:t files:tr files:r files:br files:b files:bl files:l calculator:l terminal:t; do
    app=${spec%:*}
    edge=${spec#*:}
    log="$LOG_DIR/$app-$edge.log"
    if ! LUMEN_LOG='info,smithay=warn' LUMEN_TEST_RESIZE="$edge" \
        LUMEN_DEV_SPAWN="'$BUILD_DIR/lumen-$app'" \
        timeout 25s "$BUILD_DIR/lumen" --nested >"$log" 2>&1; then
        echo "FAIL $spec (see $log)" >&2
        exit 1
    fi
    if ! grep -q 'resize regression: completed.*passed=true' "$log" \
        || grep -Eq 'ProtocolError|panicked' "$log"; then
        echo "FAIL $spec (see $log)" >&2
        exit 1
    fi
    echo "PASS $spec"
done
echo "Resize logs: $LOG_DIR"

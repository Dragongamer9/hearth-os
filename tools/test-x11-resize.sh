#!/bin/sh
# Build in lumen-dev: cargo build --release -p lumen --bin lumen --example x11-resize-client
# Run: python3 tools/test-nested.py --scale 1.25 -- sh tools/test-x11-resize.sh
set -eu
cd "$(dirname "$0")/.."
BUILD_DIR="${LUMEN_BUILD_DIR:-target/release}"
LOG_DIR=$(mktemp -d "${TMPDIR:-/tmp}/lumen-x11-resize-test.XXXXXX")
for spec in ${LUMEN_X11_CASES:-nosync-slow:tl nosync-slow:br nosync-slow-margins:tl sync-slow:tl sync-slow-noisy:tl sync-broken:tl}; do
    mode=${spec%:*}
    edge=${spec#*:}
    log="$LOG_DIR/$mode-$edge.log"
    if ! LUMEN_LOG='info,smithay=warn' LUMEN_TEST_RESIZE="$edge" LUMEN_X11_FIXTURE="$mode" \
        LUMEN_DEV_SPAWN="'$BUILD_DIR/examples/x11-resize-client'" \
        timeout 30s "$BUILD_DIR/lumen" --nested >"$log" 2>&1; then
        echo "FAIL $spec (see $log)" >&2
        exit 1
    fi
    if ! grep -q 'resize regression: completed.*passed=true' "$log" \
        || grep -Eq 'ProtocolError|panicked' "$log"; then
        echo "FAIL $spec (see $log)" >&2
        exit 1
    fi
    if [ -n "${LUMEN_EXPECT_X11_SCALE:-}" ] \
        && ! grep -Fq "Xwayland scaling applied scale=$LUMEN_EXPECT_X11_SCALE " "$log"; then
        echo "FAIL $spec: Xwayland did not use scale $LUMEN_EXPECT_X11_SCALE (see $log)" >&2
        exit 1
    fi
    count=$(grep -c 'X11 fixture configure=' "$log")
    # A responsive no-sync client should progress throughout the drag at frame
    # cadence, not at the one-second recovery timeout or at pointer frequency.
    case "$mode" in
        nosync*)
            if [ "$count" -lt 10 ] || [ "$count" -gt 300 ]; then
                echo "FAIL $spec: unpaced/stalled resize ($count configures; see $log)" >&2
                exit 1
            fi ;;
        *broken*)
            if [ "$count" -lt 10 ]; then
                echo "FAIL $spec: sync timeout did not recover (see $log)" >&2
                exit 1
            fi ;;
    esac
    echo "PASS $spec ($count size configures for 1000 pointer motions)"
done
echo "X11 resize logs: $LOG_DIR"

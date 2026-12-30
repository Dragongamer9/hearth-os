#!/bin/sh
# Build: toolbox run -c lumen-dev cargo build -p lumen --bin lumen --examples
# Run only through: python3 tools/test-nested.py -- sh tools/test-anim.sh
set -eu
cd "$(dirname "$0")/.."
BUILD_DIR="${LUMEN_BUILD_DIR:-target/debug}"
LOG_DIR=$(mktemp -d "${TMPDIR:-/tmp}/lumen-anim-test.XXXXXX")
for fixture in ${LUMEN_ANIM_CASES:-native native-late x11 x11-margins}; do
    delay=0
    spawn="'$BUILD_DIR/examples/anim-client'"
    case "$fixture" in
        native-late) delay=450 ;;
        x11|x11-margins) spawn="env LUMEN_TEST_RESIZE=1 LUMEN_X11_FIXTURE=nosync-slow '$BUILD_DIR/examples/x11-resize-client'" ;;
    esac
    if [ "$fixture" = x11-margins ]; then
        spawn="env LUMEN_TEST_RESIZE=1 LUMEN_X11_FIXTURE=nosync-slow-margins '$BUILD_DIR/examples/x11-resize-client'"
    fi
    log="$LOG_DIR/$fixture.log"
    if ! LUMEN_LOG='info,smithay=warn' LUMEN_TEST_ANIM=1 LUMEN_ANIM_DELAY_MS="$delay" \
        LUMEN_DEV_SPAWN="$spawn" timeout 40s "$BUILD_DIR/lumen" --nested >"$log" 2>&1; then
        echo "FAIL $fixture (see $log)" >&2
        exit 1
    fi
    if ! grep -q 'animation regression: completed.*passed=true' "$log" \
        || grep -Eq 'ProtocolError|panicked' "$log"; then
        echo "FAIL $fixture (see $log)" >&2
        exit 1
    fi
    echo "PASS $fixture"
done
echo "Animation logs: $LOG_DIR"

#!/bin/sh
# Run real edge moves and releases on an isolated nested compositor.
set -eu
cd "$(dirname "$0")/.."
BUILD_DIR="${LUMEN_BUILD_DIR:-target/release}"
TEST_DIR=$(mktemp -d "${TMPDIR:-/tmp}/lumen-snap-test.XXXXXX")
export XDG_CONFIG_HOME="$TEST_DIR/config" XDG_STATE_HOME="$TEST_DIR/state" XDG_CACHE_HOME="$TEST_DIR/cache"
mkdir -p "$XDG_CONFIG_HOME/lumen" "$XDG_STATE_HOME" "$XDG_CACHE_HOME"
cat > "$XDG_CONFIG_HOME/lumen/config.toml" <<'EOF'
autostart = []
[appearance]
export_app_colors = false
EOF
log="$TEST_DIR/snap.log"
# Kill a mutex deadlock too: SIGTERM alone cannot wake the compositor's loop.
if ! LUMEN_LOG='info,smithay=warn' LUMEN_TEST_SNAP=1 \
    LUMEN_DEV_SPAWN="'${LUMEN_SNAP_APP:-$BUILD_DIR/lumen-terminal}'" \
    timeout --kill-after=2s 20s "$BUILD_DIR/lumen" --nested >"$log" 2>&1; then
    echo "FAIL edge snapping (see $log)" >&2
    exit 1
fi
if ! grep -q 'snap regression: completed.*passed=true' "$log" \
    || grep -Eq 'ProtocolError|panicked' "$log"; then
    echo "FAIL edge snapping (see $log)" >&2
    exit 1
fi
echo "PASS edge snapping (see $log)"

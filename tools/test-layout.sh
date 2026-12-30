#!/bin/sh
# Exercise settings scale changes and last-output recovery in an isolated window.
set -eu
cd "$(dirname "$0")/.."
BUILD_DIR="${LUMEN_BUILD_DIR:-target/release}"
TEST_DIR=$(mktemp -d "${TMPDIR:-/tmp}/lumen-layout-test.XXXXXX")
export XDG_CONFIG_HOME="$TEST_DIR/config" XDG_STATE_HOME="$TEST_DIR/state" XDG_CACHE_HOME="$TEST_DIR/cache"
mkdir -p "$XDG_CONFIG_HOME/lumen" "$XDG_STATE_HOME" "$XDG_CACHE_HOME"
cat > "$XDG_CONFIG_HOME/lumen/config.toml" <<'EOF'
autostart = []
[appearance]
export_app_colors = false
EOF
log="$TEST_DIR/layout.log"
if ! LUMEN_LOG='info,smithay=warn' LUMEN_TEST_LAYOUT=1 \
    LUMEN_DEV_SPAWN="'$BUILD_DIR/lumen-terminal'" \
    timeout 30s "$BUILD_DIR/lumen" --nested >"$log" 2>&1; then
    echo "FAIL layout recovery (see $log)" >&2
    exit 1
fi
if ! grep -q 'layout regression: completed.*passed=true' "$log" \
    || grep -Eq 'ProtocolError|panicked' "$log"; then
    echo "FAIL layout recovery (see $log)" >&2
    exit 1
fi
echo "PASS scale and last-output recovery (see $log)"

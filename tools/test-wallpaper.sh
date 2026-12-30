#!/bin/sh
# Run through: python3 tools/test-nested.py -- sh tools/test-wallpaper.sh
set -eu
cd "$(dirname "$0")/.."
case "${XDG_CONFIG_HOME:-}" in /tmp/lumen-test-*/config) ;; *) echo "Use tools/test-nested.py" >&2; exit 1;; esac
log="$XDG_STATE_HOME/wallpaper-test.log"
LUMEN_LOG='info,smithay=warn' LUMEN_TEST_WALLPAPER=1 LUMEN_DEV_SPAWN='' \
    timeout 30s "${LUMEN_BUILD_DIR:-target/release}/lumen" --nested >"$log" 2>&1
grep -q 'wallpaper regression: completed passed=true' "$log"
echo "PASS photo switching, persisted selection, automatic accent, generated recolour and dark-mode refresh ($log)"

#!/bin/sh
# Build: cargo build -p lumen --bin lumen --example keyboard-client --example x11-keyboard-client
# Run only on a private display: python3 tools/test-nested.py -- sh tools/test-keyboard.sh
set -eu
cd "$(dirname "$0")/.."
case "${XDG_RUNTIME_DIR:-}" in /tmp/lumen-test-*/run) ;; *) echo "Use tools/test-nested.py" >&2; exit 1;; esac
BUILD_DIR="${LUMEN_BUILD_DIR:-target/debug}"
LOG_DIR=$(mktemp -d "${TMPDIR:-/tmp}/lumen-keyboard-test.XXXXXX")
for mode in ${LUMEN_KEYBOARD_CASES:-native inhibited x11}; do
    fixture=keyboard-client
    [ "$mode" != x11 ] || fixture=x11-keyboard-client
    log="$LOG_DIR/$mode.log"
    if ! NO_COLOR=1 LUMEN_LOG='info,smithay=warn' LUMEN_TEST_KEYBOARD="$mode" \
        LUMEN_KEYBOARD_SHOT="$LOG_DIR/$mode-switcher.png" \
        LUMEN_DEV_SPAWN="'$BUILD_DIR/examples/$fixture'" \
        timeout 20s "$BUILD_DIR/lumen" --nested >"$log" 2>&1; then
        echo "FAIL $mode (see $log)" >&2; exit 1
    fi
    if ! grep -q 'keyboard regression: completed.*passed=true' "$log" \
        || grep -Eq 'ProtocolError|panicked' "$log"; then
        echo "FAIL $mode assertions (see $log)" >&2; exit 1
    fi
    python3 - "$mode" "$log" <<'CHECK'
import sys
from pathlib import Path
mode, path = sys.argv[1:]
text = Path(path).read_text()
if mode == "x11":
    assert "grabs keyboard=SUCCESS pointer=SUCCESS" in text
    assert "released capture on focus loss" in text
    for key in (38, 56):  # A, B: X11 keycodes include the XKB offset
        for edge in ("pressed", "released"):
            assert text.count(f"X11 keyboard fixture key={key} {edge} focus=1") == 1
    for edge in ("pressed", "released"):
        assert text.count(f"X11 keyboard fixture key=54 {edge} focus=0") == 1, "C must reach the desktop"
    assert "key=54 pressed focus=1" not in text
    assert text.count("X11 keyboard fixture key=23 pressed") == 1, "only the lock-gate probe forwards Tab"
else:
    for key in (30, 48):
        for edge in ("Pressed", "Released"):
            assert text.count(f"keyboard fixture focus=Some(1) key={key} state=Value({edge})") == 1
    for edge in ("Pressed", "Released"):
        assert text.count(f"keyboard fixture focus=Some(0) key=46 state=Value({edge})") == 1
    assert "focus=Some(1) key=46" not in text
    enters = [line for line in text.splitlines() if "keyboard fixture enter=" in line]
    assert enters and all("held=[]" in line for line in enters), "no intercepted keys may leak into enter"
    tabs = [line for line in text.splitlines() if "key=15 state=Value(Pressed)" in line]
    assert len(tabs) == (2 if mode == "inhibited" else 1), "Alt+Tab must not leak to clients"
    if mode == "inhibited":
        assert "inhibitor=Active" in text
        for edge in ("Pressed", "Released"):
            assert f"focus=Some(1) key=62 state=Value({edge})" in text, "inhibited Alt+F4 belongs to the game"
    assert "pointer=Locked" in text and "pointer=Unlocked" in text
CHECK
    echo "PASS $mode keyboard/focus/fullscreen regression ($log)"
done
echo "Keyboard logs and switcher screenshots: $LOG_DIR"

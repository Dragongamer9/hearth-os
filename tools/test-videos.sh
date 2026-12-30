#!/bin/sh
# Real ffmpeg playback/seek regression on a disposable nested desktop.
# python3 tools/test-nested.py --scale 2 -- sh tools/test-videos.sh
set -eu
cd "$(dirname "$0")/.."
case "${XDG_CONFIG_HOME:-}" in /tmp/lumen-test-*/config) ;; *) echo "Use tools/test-nested.py" >&2; exit 1;; esac
BUILD_DIR="${LUMEN_BUILD_DIR:-target/release}"
export LUMEN_VIDEO_TEST_BIN="$PWD/$BUILD_DIR/lumen-videos"
export LUMEN_VIDEO_TEST_FILE="$XDG_STATE_HOME/playback.mp4"
if [ "${LUMEN_VIDEO_TEST_AUDIO:-0}" = 1 ]; then
    mkdir -p "$XDG_STATE_HOME/bin"
    install -m 755 tools/video-test-sink.py "$XDG_STATE_HOME/bin/pw-cat"
    export PATH="$XDG_STATE_HOME/bin:$PATH"
    ffmpeg -v error -f lavfi -i testsrc2=size=1280x720:rate=60 \
        -f lavfi -i sine=frequency=440:sample_rate=48000 -t 12 \
        -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac "$LUMEN_VIDEO_TEST_FILE"
else
    ffmpeg -v error -f lavfi -i testsrc2=size=1280x720:rate=60 -t 12 -an \
        -c:v libx264 -preset ultrafast -pix_fmt yuv420p "$LUMEN_VIDEO_TEST_FILE"
fi
log="$XDG_STATE_HOME/videos-test.log"
# Silent by default; optional audio uses only the private PCM sink above.
LUMEN_LOG='info,smithay=warn' LUMEN_TEST_VIDEO=1 \
    LUMEN_DEV_SPAWN='timeout 22s "$LUMEN_VIDEO_TEST_BIN" "$LUMEN_VIDEO_TEST_FILE"' \
    LUMEN_TEST_SCREENSHOT="$XDG_STATE_HOME/videos-test.png" LUMEN_TEST_DELAY=5.2 \
    timeout 24s "$BUILD_DIR/lumen" --nested >"$log" 2>&1 && result=0 || result=$?
test "$result" -eq 124
grep -q 'video regression: completed passed=true' "$log"
grep -q 'test screenshot written' "$log"
if [ "${LUMEN_VIDEO_TEST_AUDIO:-0}" = 1 ]; then
    grep -q 'first PCM' "$XDG_STATE_HOME/audio-sink.log"
    # Initial playback, resume, final playing seek, and control stress playback. Paused previews
    # and canceled intermediate seeks must never emit audio.
    test "$(wc -l < "$XDG_STATE_HOME/audio-sink.log")" -eq 4
fi
if grep -Eq 'BAD_SURFACE|ProtocolError|panicked' "$log"; then
    echo "FAIL Videos regression ($log)" >&2
    exit 1
fi
if pgrep -f -- "$LUMEN_VIDEO_TEST_FILE" >/dev/null; then
    echo "FAIL decoder remained after Videos exited ($log)" >&2
    exit 1
fi
echo "PASS Videos playback, paused seek, rapid seeking and statistics ($log)"

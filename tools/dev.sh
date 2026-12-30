#!/bin/sh
# Rebuild Lumen and (re)start it as a window on the current desktop.
# PROFILE=release for timing work; LUMEN_DEV_SPAWN picks the app opened inside.
cd "$(dirname "$0")/.." || exit 1
PROFILE="${PROFILE:-debug}"
FLAG=""
[ "$PROFILE" = release ] && FLAG="--release"
toolbox run -c lumen-dev cargo build --workspace $FLAG || exit 1
pkill -f 'target/(debug|release)/lumen --nested' && sleep 0.5
mkdir -p shots
PATH="$PWD/target/$PROFILE:$PATH" \
LUMEN_DEV_SPAWN="${LUMEN_DEV_SPAWN-target/$PROFILE/lumen-terminal}" LUMEN_LOG="${LUMEN_LOG:-info,lumen=debug}" \
    setsid "target/$PROFILE/lumen" --nested >shots/nested.log 2>&1 </dev/null &
echo "Lumen running (log: shots/nested.log)"

#!/usr/bin/env bash
# The Hearth Store with real items, in the started system (qt/store_day.py): got, opened, updated, taken back, removed; one that stops
# the PC is left off. The items are the live list's, from their real places on the internet.   52-store.sh OUT [store|store-open|store-claude|store-parts|store-bad|store-server|store-home|store-home-apps|store-home-more|store-home-ai ...]
set -uo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"; out="$1"; shift
[ $# -gt 0 ] || set -- store store-open store-claude store-parts store-bad store-server store-home store-home-apps store-home-more store-home-ai
curl -fsSL --retry 3 -o live-catalog.json https://hearthos.fun/store/catalog.json || { echo "WRONG: the live list couldn't be fetched"; exit 1; }
# the list as it was before Dec 22, 2026 (the store branch): an older version of an app to update from
curl -fsSL --retry 3 -o old-catalog.json https://raw.githubusercontent.com/Dragongamer9/hearth-os/95c33de07d1880f1df24d9d6edc65d096b19bfa3/catalog.json || echo "WRONG: no older list"
# Home server's second drive (qt/home_day.py), empty
bad=0
for part in "$@"; do
  more=""; rm -f home-drive.img home-mirror.img
  case "$part" in store-home | store-home-more) truncate -s 8G home-drive.img; more="$PWD/home-drive.img" ;; esac
  [ "$part" != store-home-more ] || { truncate -s 9G home-mirror.img; more="$more $PWD/home-mirror.img"; }
  DAY_MORE="${DAY_MORE:-}${more:+ $more}" bash "$here/tests.d/34-qt-day.sh" "$out" "$part" || bad=1
  rm -f home-drive.img home-mirror.img
done
exit $bad

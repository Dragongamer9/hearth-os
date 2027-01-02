#!/usr/bin/env bash
# The name people read, on the pages whose words got longer and in apps as the Store sends them (qt/words_day.py), in a virtual PC.
#   38-words-seen.sh OUT COPIES     COPIES: a folder with hearth-store-app.tar.gz, hearth-tools.tar.gz and mantel.tar.gz, made without brand.py
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"
[ -n "${2:-}" ] && ls "$2"/*.tar.gz >/dev/null || { echo "WRONG: no copies to try"; exit 1; }
o="$(mktemp -d)"; mkdir -p "$o/usr/share/test-copies"; cp "$2"/*.tar.gz "$o/usr/share/test-copies/"
chmod -R u=rwX,go=rX "$o"     # (its folders are laid over the system's own: closed to others, nothing but root could start)
(cd "$o" && find usr | cpio -o -H newc --quiet -R 0:0 | gzip -1) > "$PWD/words-over.gz"; rm -rf "$o"
DAY_OVER="$PWD/words-over.gz" PC_SIZE=1920x1080 bash "$here/tests.d/34-qt-day.sh" "$out" words; c=$?
rm -f words-over.gz; exit $c

#!/usr/bin/env bash
# Nothing a person reads says Hearth, but for a short list with its reasons (test_words.py), in the sources and in the built system; and an app is built
# again when a word brand.py puts in it changed.   37-words.sh OUT
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"
python3 -B "$here/apps/test_app_keys.py" || exit 1
python3 -B "$here/test_kept_words.py" || exit 1
sudo python3 -B "$here/test_words.py" "$out/root"

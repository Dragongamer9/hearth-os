#!/usr/bin/env bash
# What this system promises the Store's updates (apps/system.json: its glibc, its libraries): an update marked for it goes by that
# (tools/store-runs-on.py). Something taken out on purpose: a new "base" number there and in also-for.json's "runs".   53-store-promises.sh OUT
set -uo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
said="$(python3 "$here/../../tools/store-runs-on.py" system "$1/root")" || { echo "WRONG: the system doesn't keep what it promises updates: $said"; exit 1; }
echo "what updates count on is there"

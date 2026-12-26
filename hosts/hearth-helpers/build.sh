#!/bin/sh
# Builds hearth-helpers as one file that needs no libraries from the system, so the same copy runs on every Hearth OS
# (Debian, an older one, Hearth from scratch). Only in CI.
#   build.sh OUT             the real one, copied to OUT
#   build.sh OUT --crash     CI's own, which breaks when HEARTH_HELPERS_CRASH says so (test/test_switch.py)
set -e
out=$(realpath -m "$1")
cd "$(dirname "$0")"
t=$(rustc -vV | sed -n 's/^host: //p')
export RUSTFLAGS="-C target-feature=+crt-static"
if [ "${2:-}" = --crash ]; then
  cargo build --target "$t" --features test-hooks
  cp "target/$t/debug/hearth-helpers" "$out"
else
  cargo build --target "$t" --release
  cp "target/$t/release/hearth-helpers" "$out"
fi

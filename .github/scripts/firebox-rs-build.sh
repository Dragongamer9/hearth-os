#!/bin/bash
# Firebox in Rust (hosts/firebox-rs, docs/FIREBOX-RUST.md), built and unit-tested on Hearth OS's own base (Debian
# trixie). Used by firebox-rs.yml only: nothing ships it.
#   firebox-rs-build.sh <repo root> <out folder>     → <out>/firebox-rs, and <out>/build/ (errors.txt, tests.txt, Cargo.lock)
# /cache (when it's there) keeps cargo's downloads and what's compiled between runs.
set -uo pipefail
src="$1"; out="$2"
. "$src/.github/scripts/part-build-tools.sh"
part_tools libudev-dev libseat-dev libinput-dev libgbm-dev libdrm-dev libegl-dev libgles-dev libegl1-mesa-dev \
  libpixman-1-dev libxkbcommon-dev git python3 fonts-inter fonts-dejavu-core xkb-data binutils
export CARGO_TARGET_DIR=/tmp/w/target
[ -d /cache ] && { mkdir -p /cache/cargo /cache/target; export CARGO_TARGET_DIR=/cache/target; ln -sfn /cache/cargo/registry "$CARGO_HOME/registry"; mkdir -p /cache/cargo/registry; }
work=$(mktemp -d); cp -rL "$src/hosts/firebox-rs/." "$work/"; cd "$work" || exit 1
mkdir -p "$out/build"; export CARGO_TERM_COLOR=never
# a Cargo.lock in the crate is kept to; without one, the one made here is handed out to be put in
locked=(); [ -f Cargo.lock ] && locked=(--locked)
cargo build --release "${locked[@]}" --message-format=json > /tmp/build.json 2> /tmp/build.err; rc=$?
cp Cargo.lock "$out/build/" 2>/dev/null
python3 -I - "$out/build" <<'PY'
import json, sys
errors, warnings = [], []
for line in open('/tmp/build.json', errors='replace'):
    try:
        m = json.loads(line)
    except ValueError:
        continue
    if m.get('reason') != 'compiler-message' or 'firebox' not in m.get('target', {}).get('name', ''):
        continue
    (errors if m['message'].get('level', '').startswith('error') else warnings).append(m['message'].get('rendered') or '')
open(sys.argv[1] + '/errors.txt', 'w').write('\n'.join(errors))
open(sys.argv[1] + '/warnings.txt', 'w').write('\n'.join(warnings))
print('::notice title=build::%d errors, %d warnings' % (len(errors), len(warnings)))
for e in errors[:8]:
    print('::error title=build::' + e[:1500].replace('%', '%25').replace('\n', '%0A'))
PY
tail -c 3000 /tmp/build.err >> "$out/build/errors.txt"
[ $rc = 0 ] || { echo "::error title=build::cargo ended with $rc: $(tail -c 700 /tmp/build.err | tr '\n' '|')"; exit $rc; }
cargo test --release "${locked[@]}" > "$out/build/tests.txt" 2>&1; rc=$?
[ $rc = 0 ] || grep -E '^test .* FAILED|panicked at|^error|^ +--> ' "$out/build/tests.txt" | head -9 | while read -r l; do echo "::error title=cargo test::$l"; done
echo "::notice title=cargo test::$(grep -E '^test result' "$out/build/tests.txt" | tr '\n' ' ')"
[ $rc = 0 ] || exit $rc
install -m755 "$CARGO_TARGET_DIR/release/firebox-rs" "$out/firebox-rs" && strip "$out/firebox-rs"
echo "::notice title=Firebox in Rust::built, $(du -h "$out/firebox-rs" | cut -f1), Smithay $(grep -A1 'name = "smithay"' Cargo.lock | tail -1 | cut -d'"' -f2)"

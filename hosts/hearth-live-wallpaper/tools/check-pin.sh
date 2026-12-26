#!/bin/bash
# Proves that the frame-rust source that gets built is exactly the pinned commit, and that nothing else can slip in:
#   check-pin.sh          Cargo.toml, Cargo.lock and FRAME-RUST.pin all name the one commit; every other library in
#                         Cargo.lock comes from crates.io with its checksum (cargo refuses a download that differs)
#   check-pin.sh source   the source cargo unpacked is that commit, with no file changed, and has its license
# Run from anywhere; the build uses "cargo --locked", so Cargo.lock is what's built.
set -u
cd "$(dirname "$0")/.." || exit 1
pin=$(cat FRAME-RUST.pin) bad=0
say() { echo "::error title=Pinned source::$1"; bad=1; }
[[ $pin =~ ^[0-9a-f]{40}$ ]] || say "FRAME-RUST.pin isn't a commit"
if [ "${1:-}" = source ]; then
  n=0
  for d in "${CARGO_HOME:-$HOME/.cargo}"/git/checkouts/frame-rust-*/*/; do
    [ -d "$d" ] || continue
    n=$((n + 1))
    [ "$(git -C "$d" rev-parse HEAD)" = "$pin" ] || say "$d is at $(git -C "$d" rev-parse HEAD), not $pin"
    # (.cargo-ok is cargo's own mark that it finished unpacking)
    changed=$(git -C "$d" status --porcelain --untracked-files=all | grep -v ' \.cargo-ok$')
    [ -z "$changed" ] || say "files changed in $d: $changed"
    git -C "$d" fsck --no-dangling --connectivity-only >/dev/null 2>&1 || say "$d is damaged"
    cmp -s "$d/LICENSE" LICENSE || say "frame-rust's license isn't the one kept here"
  done
  [ "$n" -gt 0 ] || say "cargo hasn't unpacked frame-rust"
  [ $bad = 0 ] && echo "::notice title=Pinned source::built from frame-rust $pin, unchanged"
  exit $bad
fi
revs=$(grep -oE 'rev = "[^"]*"' Cargo.toml | sort -u)
[ "$revs" = "rev = \"$pin\"" ] || say "Cargo.toml asks for $revs"
[ "$(grep -c 'git = ' Cargo.toml)" = "$(grep -c "git = \"https://github.com/aliumutidiz/frame-rust\", rev = \"$pin\"" Cargo.toml)" ] || say "Cargo.toml takes something else from git"
[ -f Cargo.lock ] || { say "there's no Cargo.lock"; exit 1; }
others=$(grep '^source = ' Cargo.lock | sort -u | grep -vxF -e "source = \"git+https://github.com/aliumutidiz/frame-rust?rev=$pin#$pin\"" -e 'source = "registry+https://github.com/rust-lang/crates.io-index"')
[ -z "$others" ] || say "Cargo.lock takes from elsewhere: $others"
grep -q "#$pin\"" Cargo.lock || say "Cargo.lock doesn't have frame-rust $pin"
[ "$(grep -c '^source = "registry' Cargo.lock)" = "$(grep -cE '^checksum = "[0-9a-f]{64}"' Cargo.lock)" ] || say "a library in Cargo.lock has no checksum"
[ $bad = 0 ] && echo "pinned: frame-rust $pin, $(grep -c '^checksum' Cargo.lock) libraries with checksums"
exit $bad

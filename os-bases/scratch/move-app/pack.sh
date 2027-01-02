#!/usr/bin/env bash
# The app for a PC with Hearth OS: the window, hearth-move (static), what Brackhorn has, and how it gets into the app list.   pack.sh ROOT OUT.tar.gz
# ROOT: the system the update puts on a PC (what comes along is told from it).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; out="$(realpath -m "$2")"; t="$(mktemp -d)"; trap 'rm -rf "${t:?}"' EXIT; d="$t/brackhorn-update"; mkdir "$d"
cargo build --release --manifest-path "$here/Cargo.toml" --target-dir "$here/target"
cargo build --release --manifest-path "$here/../init/Cargo.toml" --target x86_64-unknown-linux-musl --target-dir "$here/target-move" --bin hearth-move
install -m755 "$here/target/release/brackhorn-update" "$here/target-move/x86_64-unknown-linux-musl/release/hearth-move" "$here/install" "$d/"; cp "$here/../install/app/assets/emblem.png" "$d/brackhorn-update.png"
python3 "$here/has.py" "$1" "$d/has.json"
! ldd "$d/hearth-move" 2>/dev/null | grep -q '=>' || { echo "hearth-move isn't static"; exit 1; }
tar -C "$t" --owner=0 --group=0 --sort=name -czf "$out" brackhorn-update; ls -la "$out"; tar -tzvf "$out"

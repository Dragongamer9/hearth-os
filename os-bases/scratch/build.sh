#!/usr/bin/env bash
# Builds the from-scratch Hearth base's programs: hearth-init and uutils (Rust, static), packed into the start-up
# image Asterinas boots. The kernel (Asterinas, Rust) is built by kernel.sh. Runs on GitHub (scratch-base.yml).
#   build.sh OUT_DIR
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
out="$(realpath -m "${1:-$here/out}")"
mkdir -p "$out"
UUTILS="${UUTILS:-}"   # empty: the newest on crates.io (written down in the build notes)

echo "::group::hearth-init (Rust)"
cargo build --release --manifest-path "$here/init/Cargo.toml" --target x86_64-unknown-linux-musl --target-dir "$out/target"
echo "::endgroup::"

echo "::group::uutils coreutils (Rust)"
if [ ! -x "$out/uutils/bin/coreutils" ]; then
  ver=()
  [ -n "$UUTILS" ] && ver=(--version "$UUTILS")
  cargo install coreutils "${ver[@]}" --locked --root "$out/uutils" --target x86_64-unknown-linux-musl
fi
"$out/uutils/bin/coreutils" --version | head -1 | tee "$out/uutils-version"
echo "::endgroup::"

echo "::group::Start-up image"
root="$out/root"
rm -rf "$root"
mkdir -p "$root"/{bin,dev,proc,sys,run,tmp,root,etc}
cp "$out/target/x86_64-unknown-linux-musl/release/hearth-init" "$root/init"
cp "$out/uutils/bin/coreutils" "$root/bin/coreutils"
# One program, many names.
for cmd in $("$out/uutils/bin/coreutils" --list); do
  [ "$cmd" = "[" ] && continue
  ln -sf coreutils "$root/bin/$cmd"
done
printf 'NAME="Hearth"\nID=hearth\nPRETTY_NAME="Hearth (from scratch on Asterinas, test)"\n' > "$root/etc/os-release"
# Directories before what's in them (Asterinas reads the image in order).
(cd "$root" && find . | sort | cpio -o -H newc --quiet | gzip -9) > "$out/initramfs.cpio.gz"
ls -la "$out/initramfs.cpio.gz"
echo "::endgroup::"

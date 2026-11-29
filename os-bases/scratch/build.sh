#!/usr/bin/env bash
# Builds the from-scratch Hearth base's first step: the kernel from kernel.org's source, hearth-init and uutils
# (Rust, static), packed into a start-up image. Runs on GitHub (scratch-base.yml), not on a computer here.
#   build.sh OUT_DIR
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
out="$(realpath -m "${1:-$here/out}")"
mkdir -p "$out"
KERNEL="${KERNEL:-6.18.44}"
UUTILS="${UUTILS:-}"   # empty: the newest on crates.io (written down in the build notes)
jobs="$(nproc)"

echo "::group::Kernel $KERNEL"
if [ ! -f "$out/bzImage" ] || [ "$(cat "$out/kernel-version" 2>/dev/null)" != "$KERNEL" ]; then
  major="${KERNEL%%.*}"
  cd "$out"
  curl -fsSLO "https://cdn.kernel.org/pub/linux/kernel/v${major}.x/linux-${KERNEL}.tar.xz"
  curl -fsSLO "https://cdn.kernel.org/pub/linux/kernel/v${major}.x/sha256sums.asc"
  # The download must match kernel.org's published checksum.
  grep " linux-${KERNEL}.tar.xz\$" sha256sums.asc | sha256sum -c -
  tar xf "linux-${KERNEL}.tar.xz"
  cd "linux-${KERNEL}"
  make -s x86_64_defconfig
  make -s kvm_guest.config
  scripts/config --enable DEVTMPFS --enable DEVTMPFS_MOUNT --enable BLK_DEV_INITRD --enable RD_GZIP \
                 --enable SERIAL_8250 --enable SERIAL_8250_CONSOLE --enable TMPFS
  make -s olddefconfig
  make -s -j"$jobs" bzImage
  cp arch/x86/boot/bzImage "$out/bzImage"
  echo "$KERNEL" > "$out/kernel-version"
  cd "$out" && rm -rf "linux-${KERNEL}" "linux-${KERNEL}.tar.xz" sha256sums.asc
fi
echo "::endgroup::"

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
printf 'NAME="Hearth"\nID=hearth\nPRETTY_NAME="Hearth (from scratch, test)"\n' > "$root/etc/os-release"
(cd "$root" && find . | cpio -o -H newc --quiet | gzip -9) > "$out/initramfs.cpio.gz"
ls -la "$out/bzImage" "$out/initramfs.cpio.gz"
echo "::endgroup::"

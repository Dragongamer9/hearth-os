#!/usr/bin/env bash
# What the build machine needs to build the libraries (the same as scratch-base.yml's Tools, without the virtual PC's).
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
sudo apt-get update -qq
sudo apt-get install -y -qq build-essential bc bison flex libelf-dev libssl-dev cpio musl-tools meson ninja-build gettext xsltproc texinfo m4 libwayland-bin libwayland-dev python3-mako python3-yaml librsvg2-bin glslang-tools python3-ply python3-packaging python3-pycparser python3-pip clang-18 libclang-18-dev gawk libgmp-dev libmpfr-dev libmpc-dev gperf libglib2.0-dev-bin libexpat1-dev libllvm18 libclang-cpp18 libclc-18 libllvmspirvlib-18-dev >/dev/null
sudo pip install --break-system-packages -q 'meson>=1.8'; hash -r; meson --version
for l in "$here"/apt.d/*.list; do [ -f "$l" ] && sudo apt-get install -y -qq $(grep -v '^#' "$l") >/dev/null; done
rustup target add x86_64-unknown-linux-musl >/dev/null 2>&1 || true
curl -fsSL https://gitlab.freedesktop.org/wayland/wayland/-/releases/1.24.0/downloads/wayland-1.24.0.tar.xz -o /tmp/wl.tar.xz
echo "82892487a01ad67b334eca83b54317a7c86a03a89cfadacfef5211f11a5d0536  /tmp/wl.tar.xz" | sha256sum -c -
tar -C /tmp -xf /tmp/wl.tar.xz && cd /tmp/wayland-1.24.0
meson setup build -Dlibraries=false -Dscanner=true -Ddocumentation=false -Dtests=false -Ddtd_validation=false --prefix=/usr >/dev/null
sudo ninja -C build install >/dev/null && wayland-scanner --version
echo "LIBCLANG_PATH=/usr/lib/llvm-18/lib" >> "$GITHUB_ENV"
[ -d "$GITHUB_WORKSPACE/out/rust-tools/bin" ] && echo "$GITHUB_WORKSPACE/out/rust-tools/bin" >> "$GITHUB_PATH"
[ -d "$GITHUB_WORKSPACE/out/mesa-clc/bin" ] && echo "$GITHUB_WORKSPACE/out/mesa-clc/bin" >> "$GITHUB_PATH"
exit 0

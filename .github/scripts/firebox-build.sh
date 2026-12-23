#!/bin/bash
# Firebox (hosts/firebox: Hearth's compositor based on labwc, with SceneFX): built in Debian trixie (Hearth OS's own
# base) with its own wayland, wayland-protocols, pixman, xkbcommon, wlroots 0.20 and SceneFX 0.5 linked in (trixie's are
# too old). Used by firebox.yml (CI's pictures) and quick-update.yml (the Session part, which carries it).
#   firebox-build.sh <repo root> <out folder>     → <out>/firebox (stripped)
set -euo pipefail
src="$1"; out="$2"
# FIREBOX_SANITIZE=1: with AddressSanitizer built in, for tests that look for use of freed memory (firebox-motion-test.py)
buildtype=release; san=()
[ "${FIREBOX_SANITIZE:-0}" = 1 ] && { buildtype=debugoptimized; san=(-Db_sanitize=address -Db_lundef=false -Dc_link_args=-static-libasan); }
apt-get update -qq >/dev/null
apt-get install -y -qq --no-install-recommends git ca-certificates build-essential meson ninja-build pkg-config \
  cmake python3 libffi-dev libexpat1-dev libxml2-dev libdrm-dev libgbm-dev libegl-dev libgles-dev \
  libegl1-mesa-dev libpixman-1-dev libxkbcommon-dev libinput-dev libudev-dev libseat-dev libdisplay-info-dev \
  libliftoff-dev hwdata libxcb1-dev libxcb-composite0-dev libxcb-render0-dev libxcb-res0-dev libxcb-xfixes0-dev \
  libxcb-icccm4-dev libxcb-ewmh-dev libxcb-errors-dev xwayland libglib2.0-dev libcairo2-dev libpango1.0-dev \
  libpng-dev librsvg2-dev bison xkb-data binutils >/dev/null
work=$(mktemp -d)
cp -a "$src/hosts/firebox/." "$work/"
cd "$work"
meson setup build --buildtype=$buildtype "${san[@]}" --prefix=/usr --default-library=static --wrap-mode=default \
  --force-fallback-for=wayland-server,wayland-client,wayland-scanner,wayland-egl,wayland-cursor,wayland-protocols,pixman-1,wlroots-0.20,scenefx-0.5 \
  -Dman-pages=disabled -Dnls=disabled -Dwlroots:examples=false -Dwlroots:renderers=gles2 \
  -Dwlroots:backends=drm,libinput -Dwayland:documentation=false -Dwayland:tests=false \
  -Dwayland:dtd_validation=false -Dwayland-protocols:tests=false -Dscenefx:examples=false \
  -Dlibxkbcommon:enable-tools=false -Dlibxkbcommon:enable-docs=false -Dlibxkbcommon:enable-wayland=false \
  -Dlibxkbcommon:enable-x11=false -Dlibxkbcommon:enable-bash-completion=false \
  -Dpixman:tests=disabled -Dpixman:demos=disabled -Dpixman:gtk=disabled -Dpixman:libpng=disabled > /tmp/firebox-setup.log 2>&1 \
  || { echo "::error title=Firebox setup::$(grep -iE '^(meson.build|subprojects/|src/|protocols/).*ERROR|^ERROR|Dependency .* found: NO|Program .* found: NO' /tmp/firebox-setup.log | tail -8 | tr '\n' ' ' | cut -c1-900)"; exit 1; }
ninja -k 0 -C build > /tmp/firebox-build.log 2>&1 \
  || { grep -E 'error:|undefined reference|multiple definition|ld returned' /tmp/firebox-build.log | grep -v '^cc \|^c++ ' | sort | uniq -c | sort -rn | head -25 | while read -r l; do echo "::error title=Firebox build::$l"; done; exit 1; }
./build/firebox --version
mkdir -p "$out"
install -m755 build/firebox "$out/firebox"
[ ${#san[@]} -gt 0 ] || strip "$out/firebox"
echo "::notice title=Firebox::built $("$out/firebox" --version 2>&1 | head -1); $(du -h "$out/firebox" | cut -f1)"

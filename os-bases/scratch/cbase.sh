#!/usr/bin/env bash
# Builds the C groundwork (recipes/list) from source into a sysroot: musl first (our C library, and its musl-gcc),
# then each library with it, static. A download must match its recorded sha256; one not recorded yet ("first") has
# its sha256 printed so it can be written into the list. Runs on GitHub.
#   cbase.sh OUT_DIR
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
out="$(realpath -m "$1")"
sys="$out/sysroot"
src="$out/src"
mkdir -p "$sys" "$src"
jobs="$(nproc)"
export PKG_CONFIG_SYSROOT_DIR="$sys" PKG_CONFIG_LIBDIR="$sys/usr/lib/pkgconfig:$sys/usr/share/pkgconfig"

fetch() { # url sha256 -> unpacked folder
  local url="$1" want="$2" file="$src/$(basename "$1")"
  [ -f "$file" ] || curl -fsSL -o "$file" "$url"
  local got; got="$(sha256sum "$file" | cut -d' ' -f1)"
  if [ "$want" = first ]; then
    echo "::notice title=Not checked yet::$(basename "$url") sha256 $got (write it into recipes/list)" >&2
  elif [ "$want" != "$got" ]; then
    echo "::error::$(basename "$url") isn't what was recorded (sha256 $got, recorded $want): not built" >&2; exit 1
  fi
  local dir="$src/$(basename "$url" | sed -E 's/\.tar\.(gz|xz|bz2)$//')"
  rm -rf "$dir" "$src/unpack"; mkdir -p "$src/unpack"; tar xf "$file" -C "$src/unpack"
  mv "$src/unpack"/* "$dir"; rmdir "$src/unpack"
  echo "$dir"
}

# musl-gcc, once musl is built (kept from an earlier build too).
[ -x "$sys/usr/bin/musl-gcc" ] && export CC="$sys/usr/bin/musl-gcc"

while read -r name version url sha build args; do
  case "$name" in ''|'#'*) continue ;; esac
  stamp="$sys/.built-$name-$version"
  [ -f "$stamp" ] && { echo "$name $version: kept from before"; continue; }
  echo "::group::$name $version"
  if [ "$build" = kernel ]; then
    file="$src/$(basename "$url")"; [ -f "$file" ] || curl -fsSL -o "$file" "$url"
    curl -fsSL "$(dirname "$url")/sha256sums.asc" | grep " $(basename "$url")\$" | (cd "$src" && sha256sum -c -)
    rm -rf "$src/linux-$version"; tar xf "$file" -C "$src"
    make -s -C "$src/linux-$version" headers_install INSTALL_HDR_PATH="$sys/usr" ARCH=x86_64
    rm -rf "$src/linux-$version"
  else
    dir="$(fetch "$url" "$sha")" || exit 1
    dir="$(echo "$dir" | tail -1)"
    cd "$dir"
    case "$build" in
      musl)
        # Where it lives on Hearth (/lib, /usr/lib), put into the sysroot; and our own musl-gcc: it builds against
        # the sysroot, and what it makes looks for musl at /lib/ld-musl-x86_64.so.1, where Hearth has it.
        ./configure --prefix=/usr --syslibdir=/lib >/dev/null
        make -s -j"$jobs" && make -s install DESTDIR="$sys"
        sh tools/musl-gcc.specs.sh "$sys/usr/include" "$sys/usr/lib" /lib/ld-musl-x86_64.so.1 > "$sys/usr/lib/musl-gcc.specs"
        mkdir -p "$sys/usr/bin"
        printf '#!/bin/sh\nexec "${REALGCC:-gcc}" "$@" -specs "%s"\n' "$sys/usr/lib/musl-gcc.specs" > "$sys/usr/bin/musl-gcc"
        chmod +x "$sys/usr/bin/musl-gcc"
        # Rust's programs that use C libraries unwind with LLVM's libunwind (the copy Rust ships for musl).
        cp "$(rustc --print sysroot)/lib/rustlib/x86_64-unknown-linux-musl/lib/self-contained/libunwind.a" "$sys/usr/lib/" ;;
      make)
        make -s -j"$jobs" CC="$CC" PREFIX=/usr && make -s install DESTDIR="$sys" PREFIX=/usr ;;
      autotools)
        ./configure --prefix=/usr --enable-static --enable-shared CC="$CC" >/dev/null
        make -s -j"$jobs" && make -s install DESTDIR="$sys" ;;
      meson)
        # shellcheck disable=SC2086
        if ! CC="$CC" meson setup build --prefix=/usr --libdir=lib --default-library=both --buildtype=release $args > meson-setup.log 2>&1; then
          echo "error: $name's meson setup failed:"; tail -25 meson-setup.log; tail -25 build/meson-logs/meson-log.txt 2>/dev/null; exit 1
        fi
        if ! ninja -C build > ninja.log 2>&1; then
          echo "error: $name didn't build:"; grep -B2 -A8 -E 'error|Error' ninja.log | head -60; exit 1
        fi
        DESTDIR="$sys" ninja -C build install >/dev/null
        # libinput only builds itself as a shared library: its static one is made from the same compiled parts,
        # for Hearth's static programs.
        if [ "$name" = libinput ] && [ ! -f "$sys/usr/lib/libinput.a" ]; then
          # (meson's own static libraries are thin: they only point at their compiled parts, so those are taken.)
          ar rcs "$sys/usr/lib/libinput.a" $(find build -path '*libinput.so.p/*.o') $(find build -path '*.a.p/*.o')
          echo "made libinput.a ($(ar t "$sys/usr/lib/libinput.a" | wc -l) parts)"
        fi ;;
    esac
    cd "$here"
  fi
  [ "$name" = musl ] && export CC="$sys/usr/bin/musl-gcc"
  touch "$stamp"
  echo "::endgroup::"
done < "$here/recipes/list"
echo "built: $(ls "$sys"/.built-* | sed 's/.*\.built-//' | tr '\n' ' ')"

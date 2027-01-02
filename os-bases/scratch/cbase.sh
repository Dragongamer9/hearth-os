#!/usr/bin/env bash
# Builds the C groundwork (recipes/list) from source with Hearth's toolchain (toolchain.sh: GCC, glibc) into its sysroot, shared
# and static. Built as a cross build: what's made is for Hearth, and nothing made is run on the build machine. A
# download must match its recorded sha256; one not recorded yet ("first") has its sha256 printed. Runs on GitHub.
#   cbase.sh OUT_DIR
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
out="$(realpath -m "$1")"
tc="$out/toolchain"
# Hearth's sysroot: the toolchain's (glibc, libgcc_s, libstdc++) copied once, then everything built into it. Kept apart
# from the toolchain so a change here never rebuilds the compiler.
sys="$out/sysroot"
if [ ! -f "$sys/.from-toolchain" ]; then
  rm -rf "$sys"; mkdir -p "$sys"
  cp -a "$tc/sysroot/." "$sys/"
  touch "$sys/.from-toolchain"
fi
# The compilers, pointed at it.
mkdir -p "$out/bin"
for t in gcc g++; do
  printf '#!/bin/sh\nexec "%s/bin/x86_64-hearth-linux-gnu-%s" --sysroot="%s" "$@"\n' "$tc" "$t" "$sys" > "$out/bin/hearth-$t"
  chmod +x "$out/bin/hearth-$t"
done
# Where the compiler looks for headers, for the log.
echo "::group::the compiler's header folders"; "$out/bin/hearth-gcc" -v -E -x c /dev/null -o /dev/null 2>&1 | sed -n '/search starts here/,/End of search/p'; echo "::endgroup::"
src="$out/src"
mkdir -p "$src"
jobs="$(nproc)"
T=x86_64-hearth-linux-gnu
export PATH="$tc/bin:$PATH"
export PKG_CONFIG_SYSROOT_DIR="$sys" PKG_CONFIG_LIBDIR="$sys/usr/lib/pkgconfig:$sys/usr/share/pkgconfig"
cross="$out/meson-cross.ini"
cat > "$cross" <<INI
[binaries]
c = '$out/bin/hearth-gcc'
cpp = '$out/bin/hearth-g++'
ar = '$T-ar'
strip = '$T-strip'
pkg-config = 'pkg-config'
# Mesa's Rust parts (Nvidia's NVK): the build machine's rustc, making code for Hearth (linked by
# Hearth's own GCC).
rust = ['rustc', '--target', 'x86_64-unknown-linux-gnu', '-C', 'linker=$out/bin/hearth-gcc']

[properties]
sys_root = '$sys'
pkg_config_libdir = '$sys/usr/lib/pkgconfig:$sys/usr/share/pkgconfig'
# bindgen reads Hearth's headers, not the build machine's.
bindgen_clang_arguments = ['--target=x86_64-linux-gnu', '--sysroot=$sys', '-isystem', '$sys/usr/include']

[built-in options]
c_args = ['-I$sys/usr/include']
cpp_args = ['-I$sys/usr/include']
c_link_args = ['-L$sys/usr/lib']
cpp_link_args = ['-L$sys/usr/lib']

[host_machine]
system = 'linux'
cpu_family = 'x86_64'
cpu = 'x86_64'
endian = 'little'
INI
# The same for CMake projects (the Vulkan loader).
cmtc="$out/cmake-cross.cmake"
cat > "$cmtc" <<CMAKE
set(CMAKE_SYSTEM_NAME Linux)
set(CMAKE_SYSTEM_PROCESSOR x86_64)
set(CMAKE_C_COMPILER $out/bin/hearth-gcc)
set(CMAKE_CXX_COMPILER $out/bin/hearth-g++)
set(CMAKE_ASM_COMPILER $out/bin/hearth-gcc)
set(CMAKE_SYSROOT $sys)
set(CMAKE_FIND_ROOT_PATH $sys)
set(CMAKE_FIND_ROOT_PATH_MODE_PROGRAM NEVER)
set(CMAKE_FIND_ROOT_PATH_MODE_LIBRARY ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_INCLUDE ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_PACKAGE ONLY)
CMAKE

fetch() { # url sha256 -> unpacked folder
  # Named by where it comes from too: two projects' releases can share a file name (v1.4.304.tar.gz).
  local url="$1" want="$2" file="$src/$(printf '%s' "$1" | sha1sum | cut -c1-8)-$(basename "$1")"
  [ -f "$file" ] || curl -fsSL -o "$file" "$url"
  local got; got="$(sha256sum "$file" | cut -d' ' -f1)"
  if [ "$want" = first ]; then
    echo "::notice title=Not checked yet::$(basename "$url") sha256 $got (write it into recipes/list)" >&2
  elif [ "$want" != "$got" ] && ! python3 "$here/sources/sources.py" take "$file" "$url" "$want" >&2; then
    echo "::error::$(basename "$url") isn't what was recorded (sha256 $got, recorded $want): not built" >&2; exit 1
  fi
  local dir="$src/$(basename "$url" | sed -E 's/\.tar\.(gz|xz|bz2)$//')"
  rm -rf "$dir" "$src/unpack"; mkdir -p "$src/unpack"; tar xf "$file" -C "$src/unpack"
  mv "$src/unpack"/* "$dir"; rmdir "$src/unpack"
  echo "$dir"
}

while read -r name version url sha build args; do
  case "$name" in ''|'#'*) continue ;; esac
  # Kept from an earlier run only when its recipe line and how it's built are the same. How: recipes/built-by.sh, this script as it was when
  # they were built. A change here that builds something differently has to go there too (then everything is built anew: hours); one that only
  # fetches or says things differently doesn't.
  stamp="$sys/.built-$name-$version-$(printf '%s\n' "$name $version $url $sha $build $args" | cat - "$here/recipes/built-by.sh" $(ls "$here/recipes/patches/$name.sh" "$here/recipes/build.d/$build.sh" 2>/dev/null) | sha1sum | cut -c1-10)"
  [ -f "$stamp" ] && { echo "$name $version: kept from before"; continue; }
  echo "::group::$name $version"
  if [ "$build" = kernel ]; then
    file="$src/$(basename "$url")"; [ -f "$file" ] || curl -fsSL -o "$file" "$url"
    curl -fsSL "$(dirname "$url")/sha256sums.asc" | grep " $(basename "$url")\$" | (cd "$src" && sha256sum -c -)
    rm -rf "$src/linux-$version"; tar xf "$file" -C "$src"
    # Into <sysroot>/usr/include, where the compiler looks with --sysroot (glibc's are there too).
    make -s -C "$src/linux-$version" headers_install INSTALL_HDR_PATH="$sys/usr" ARCH=x86_64
    test -f "$sys/usr/include/linux/input.h"
    rm -rf "$src/linux-$version"
  else
    dir="$(fetch "$url" "$sha")" || exit 1
    dir="$(echo "$dir" | tail -1)"
    cd "$dir"
    # A recipe's own fixes, when it has any.
    # shellcheck disable=SC1090
    [ -f "$here/recipes/patches/$name.sh" ] && . "$here/recipes/patches/$name.sh"
    case "$build" in
      make)
        make -s -j"$jobs" CC="$out/bin/hearth-gcc" AR="$T-ar" PREFIX=/usr && make -s install DESTDIR="$sys" PREFIX=/usr ;;
      configure) # zlib's own configure script (not autotools)
        CC="$out/bin/hearth-gcc" AR="$T-ar" RANLIB="$T-ranlib" CHOST=$T ./configure --prefix=/usr >/dev/null
        make -s -j"$jobs" && make -s install DESTDIR="$sys" ;;
      autotools)
        # shellcheck disable=SC2086
        CC="$out/bin/hearth-gcc" CXX="$out/bin/hearth-g++" ./configure --host=$T --prefix=/usr --enable-static --enable-shared $args >/dev/null
        make -s -j"$jobs" && make -s install DESTDIR="$sys" ;;
      meson)
        # shellcheck disable=SC2086
        # Meson looks up Hearth's libraries from the cross file and the build machine's own tools (wayland-scanner)
        # from the machine, so the folder settings above are left out for it.
        if ! env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR meson setup build --cross-file "$cross" --prefix=/usr --libdir=lib --default-library=both --buildtype=release $args > meson-setup.log 2>&1; then
          echo "error: $name's meson setup failed:"; tail -25 meson-setup.log; tail -25 build/meson-logs/meson-log.txt 2>/dev/null; exit 1
        fi
        if ! env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR ninja -C build > ninja.log 2>&1; then
          echo "error: $name didn't build:"; grep -E -A8 'error:|FAILED:' ninja.log | grep -vE '^/.*hearth-g(cc|\+\+) ' | head -60; exit 1
        fi
        DESTDIR="$sys" ninja -C build install >/dev/null ;;
      cmake)
        # shellcheck disable=SC2086
        if ! cmake -S . -B build -G Ninja -DCMAKE_TOOLCHAIN_FILE="$cmtc" -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr -DCMAKE_INSTALL_LIBDIR=lib $args > cmake-setup.log 2>&1; then
          echo "error: $name's cmake setup failed:"; tail -30 cmake-setup.log; exit 1
        fi
        if ! ninja -C build > ninja.log 2>&1; then
          echo "error: $name didn't build:"; grep -E -A8 'error:|FAILED:' ninja.log | head -60; exit 1
        fi
        DESTDIR="$sys" ninja -C build install >/dev/null ;;
      *) # a recipe with its own way of building: recipes/build.d/<name>.sh, run in the unpacked source
        # shellcheck disable=SC1090
        . "$here/recipes/build.d/$build.sh" ;;
    esac
    cd "$here"
  fi
  touch "$stamp"
  echo "::endgroup::"
done < <(cat "$here/recipes/list"; for l in "$here"/recipes/list.d/*.list; do [ -f "$l" ] && cat "$l"; done)
echo "built: $(ls "$sys"/.built-* | sed 's/.*\.built-//' | tr '\n' ' ')"

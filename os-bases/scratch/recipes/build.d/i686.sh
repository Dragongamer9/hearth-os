# A library built again for 32-bit programs (gcc32.sh's compiler), into /usr/lib32. The recipe's first word after "i686"
# says how: meson, x11 (autotools), configure (zlib's own) or cmake; the rest are its options. Run by cbase.sh in the
# unpacked source, in a shell of its own, so nothing set here reaches the 64-bit recipes.
(
kind="${args%% *}"; opts=""; [ "$kind" = "$args" ] || opts="${args#* }"
R="$sys/.i686"; T32=i686-hearth-linux-gnu; S32="$R/sysroot"; w="$out/bin32"
[ -x "$R/toolchain/bin/$T32-gcc" ] || { echo "error: $name: there's no 32-bit compiler (gcc-32)"; exit 1; }
mkdir -p "$w"
for t in gcc g++; do printf '#!/bin/sh\nexec "%s/toolchain/bin/%s-%s" --sysroot="%s" "$@"\n' "$R" "$T32" "$t" "$S32" > "$w/$t"; chmod +x "$w/$t"; done
export PATH="$R/toolchain/bin:$PATH"
pc="$S32/usr/lib32/pkgconfig:$S32/usr/share/pkgconfig"
cat > "$w/meson.ini" <<INI
[binaries]
c = '$w/gcc'
cpp = '$w/g++'
ar = '$T32-ar'
strip = '$T32-strip'
pkg-config = 'pkg-config'
rust = ['rustc', '--target', 'i686-unknown-linux-gnu', '-C', 'linker=$w/gcc']

[properties]
sys_root = '$S32'
pkg_config_libdir = '$pc'
bindgen_clang_arguments = ['--target=i686-linux-gnu', '--sysroot=$S32', '-isystem', '$S32/usr/include']

[built-in options]
c_args = ['-I$S32/usr/include']
cpp_args = ['-I$S32/usr/include']
c_link_args = ['-L$S32/usr/lib32']
cpp_link_args = ['-L$S32/usr/lib32']

[host_machine]
system = 'linux'
cpu_family = 'x86'
cpu = 'i686'
endian = 'little'
INI
cat > "$w/cmake.cmake" <<CMAKE
set(CMAKE_SYSTEM_NAME Linux)
set(CMAKE_SYSTEM_PROCESSOR i686)
set(CMAKE_C_COMPILER $w/gcc)
set(CMAKE_CXX_COMPILER $w/g++)
set(CMAKE_ASM_COMPILER $w/gcc)
set(CMAKE_SYSROOT $S32)
set(CMAKE_FIND_ROOT_PATH $S32)
set(CMAKE_FIND_ROOT_PATH_MODE_PROGRAM NEVER)
set(CMAKE_FIND_ROOT_PATH_MODE_LIBRARY ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_INCLUDE ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_PACKAGE ONLY)
CMAKE
rm -f "$S32"/usr/lib32/*.la
run32() { # words, log, command...
  local words="$1" l="$2"; shift 2
  if ! "$@" > "$l" 2>&1; then echo "error: $name (32-bit) $words:"; grep -E -A8 'error:|ERROR:|FAILED:|\*\*\*' "$l" | grep -vE '^/.*bin32/g(cc|\+\+) ' | head -60; tail -15 "$l"; [ -f build/meson-logs/meson-log.txt ] && tail -20 build/meson-logs/meson-log.txt; exit 1; fi
}
case "$kind" in
  meson)
    # Mesa's Rust parts (Nvidia's NVK) need Rust's own library for 32-bit.
    if grep -q "'rust'" meson.build 2>/dev/null; then rustup target add i686-unknown-linux-gnu >/dev/null 2>&1; fi
    # shellcheck disable=SC2086
    run32 "setup failed" setup.log env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR meson setup build --cross-file "$w/meson.ini" --prefix=/usr --libdir=lib32 --default-library=shared --buildtype=release $opts
    run32 "didn't build" ninja.log env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR ninja -C build
    run32 "didn't install" install.log env DESTDIR="$S32" ninja -C build install ;;
  x11|configure)
    export PKG_CONFIG_SYSROOT_DIR="$S32" PKG_CONFIG_LIBDIR="$pc"
    mk=()
    if [ "${name%-32}" = libxcb ]; then
      py="$(find "$sys/usr" -type d -name xcbgen | head -1)"
      mk=(XCBPROTO_XCBINCLUDEDIR="$sys/usr/share/xcb" XCBPROTO_XCBPYTHONDIR="$(dirname "$py")")
    fi
    if [ "$kind" = configure ]; then
      run32 "configure failed" configure.log env CC="$w/gcc" AR="$T32-ar" RANLIB="$T32-ranlib" CHOST=$T32 ./configure --prefix=/usr --libdir=/usr/lib32
    else
      # shellcheck disable=SC2086
      run32 "configure failed" configure.log env CC="$w/gcc" CXX="$w/g++" ./configure --host=$T32 --prefix=/usr --libdir=/usr/lib32 --sysconfdir=/etc --localstatedir=/var --disable-static --enable-shared $opts
    fi
    run32 "didn't build" make.log make -j"$jobs" "${mk[@]}"
    run32 "didn't install" install.log make install DESTDIR="$S32" "${mk[@]}" ;;
  cmake)
    export PKG_CONFIG_SYSROOT_DIR="$S32" PKG_CONFIG_LIBDIR="$pc"
    # shellcheck disable=SC2086
    run32 "setup failed" setup.log cmake -S . -B build -G Ninja -DCMAKE_TOOLCHAIN_FILE="$w/cmake.cmake" -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr -DCMAKE_INSTALL_LIBDIR=lib32 $opts
    run32 "didn't build" ninja.log ninja -C build
    run32 "didn't install" install.log env DESTDIR="$S32" ninja -C build install ;;
  *) echo "error: $name: \"$kind\" isn't a way to build for 32-bit"; exit 1 ;;
esac
rm -f "$S32"/usr/lib32/*.la
) || exit 1

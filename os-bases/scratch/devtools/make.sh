#!/usr/bin/env bash
# Developer tools, for the Store: Brackhorn's own compiler (toolchain.sh's GCC and binutils, the ones the system itself is made with), make,
# CMake, Ninja and pkg-config, and the headers of what's in the system. In one folder that works wherever it's put.
#   make.sh OUT TO      OUT: a finished build (ci-system.sh); TO: gets the folder "developer-tools" and SIZES
# What's made with them runs on the system's own libraries: the sysroot here is the one the system was put together from.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; out="$(realpath "$1")"; to="$(realpath -m "$2")"; T=x86_64-hearth-linux-gnu
d="$to/developer-tools"; rm -rf "$d"; mkdir -p "$d/bin" "$d/licenses" "$to/get"
get() { curl -fsSL --retry 3 -o "$to/get/$3" "$1"; echo "$2  $to/get/$3" | sha256sum -c - >/dev/null || { echo "error: $3 is $(sha256sum < "$to/get/$3" | cut -c1-64), not what it was"; exit 1; }; }

# ---- the compiler
cp -a "$out/toolchain" "$d/gcc"; rm -rf "$d/gcc/sysroot" "$d/gcc/share" "$d/gcc/.built"* "$d/gcc/lib/gcc/$T"/*/install-tools "$d/gcc/libexec/gcc/$T"/*/install-tools
find "$d/gcc" -name '*.la' -delete
find "$d/gcc" -type f -perm /100 -exec sh -c 'for f; do head -c4 "$f" | grep -q ELF && strip --strip-unneeded "$f" 2>/dev/null; done; :' _ {} +

# What the compiler's own programs need and the system hasn't got (GCC's number libraries) is beside them, found from where they lie.
mkdir -p "$d/gcc/own"
find "$d/gcc/bin" "$d/gcc/$T/bin" "$d/gcc/libexec" "$d/gcc/lib/bfd-plugins" -type f 2>/dev/null | while read -r f; do
  head -c4 "$f" | grep -q ELF || continue
  ldd "$f" 2>/dev/null | awk '$3 ~ /^\//{print $1, $3}' | while read -r n at; do
    sudo test -e "$out/root/usr/lib/$n" || sudo test -e "$out/root/lib64/$n" || [ -e "$d/gcc/own/$n" ] || { cp -L "$at" "$d/gcc/own/$n"; echo "beside the compiler: $n"; }
  done
  patchelf --set-rpath "\$ORIGIN/$(realpath --relative-to="$(dirname "$f")" "$d/gcc/own")" "$f"
done
for f in "$d"/gcc/own/*; do patchelf --set-rpath '$ORIGIN' "$f"; done

# ---- headers and libraries to link with. Programs of the system and what they read aren't needed here.
s="$d/sysroot"; mkdir -p "$s/usr"
rsync -a "$out/sysroot/usr/include" "$s/usr/"
mkdir -p "$s/usr/lib" "$s/usr/share"
( cd "$out/sysroot/usr/lib"
  # the libraries with a header or a .pc of their own: every lib*.so a linker is asked for, what it leads to, and what those need
  find . -maxdepth 1 \( -name 'lib*.so' -o -name 'lib*.so.*' -o -name 'ld-linux*' \) ! -name 'libLLVM*' ! -name 'libclang*' ! -name 'libnvidia*' ! -name 'libwebkit*' ! -name 'libjavascriptcore*' -print0 | rsync -a --from0 --files-from=- ./ "$s/usr/lib/"
  find . -maxdepth 1 \( -name '*crt*.o' -o -name 'libc_nonshared.a' -o -name 'libc.a' -o -name 'libm.a' -o -name 'libm-*.a' -o -name 'libmvec.a' -o -name 'libpthread.a' -o -name 'libdl.a' -o -name 'librt.a' -o -name 'libutil.a' -o -name 'libresolv.a' -o -name 'libssp_nonshared.a' -o -name 'libstdc++*.a' -o -name 'libsupc++.a' \) -print0 | rsync -a --from0 --files-from=- ./ "$s/usr/lib/" )
for p in lib/pkgconfig share/pkgconfig lib/cmake share/wayland-protocols share/wayland share/vulkan share/xcb share/gir-1.0; do [ -d "$out/sysroot/usr/$p" ] && { mkdir -p "$s/usr/$(dirname "$p")"; rsync -a "$out/sysroot/usr/$p" "$s/usr/$(dirname "$p")/"; }; done
for p in "$out"/sysroot/usr/lib/*/include; do p="${p#"$out/sysroot/usr/"}"; mkdir -p "$s/usr/$(dirname "$p")"; rsync -a "$out/sysroot/usr/$p" "$s/usr/$(dirname "$p")/"; done      # (D-Bus and GLib have a header there)
for l in lib lib64; do [ -L "$out/sysroot/$l" ] && cp -a "$out/sysroot/$l" "$s/" || { [ -d "$out/sysroot/$l" ] && rsync -a "$out/sysroot/$l" "$s/"; } || true; done
find "$s" -name '*.la' -delete
find "$s/usr/lib" -maxdepth 1 -type f -name '*.so*' -exec sh -c 'for f; do head -c4 "$f" | grep -q ELF && "$0" --strip-unneeded "$f" 2>/dev/null; done; :' "$d/gcc/bin/$T-strip" {} +
chmod -R u+rwX "$d"
# links with a place from the top lead inside instead, and ones that lead nowhere go
( cd "$s"; find . -type l -lname '/*' | while read -r l; do t="$(readlink "$l")"; ln -sfn "$(realpath -m --relative-to="$(dirname "$l")" ".$t")" "$l"; done; find . -xtype l -delete )
# a .pc says where it is by where it lies, so it's right wherever this folder is, and a person's own .pc files aren't touched
find "$s/usr" -name '*.pc' -type f | while read -r f; do python3 - "$f" <<'P'
import re, sys
p = sys.argv[1]; t = open(p, encoding='utf-8', errors='surrogateescape').read()
up = '${pcfiledir}/../..'
t = re.sub(r'(?m)^(\w+)=/usr$', r'\1=' + up, t)
t = re.sub(r'(?<![\w}.])/usr(?=/(?:include|lib|share|bin)\b)', up, t)
open(p, 'w', encoding='utf-8', errors='surrogateescape').write(t)
P
done

# ---- make and pkg-config, made with that compiler; CMake and Ninja as their makers publish them
cc="$d/gcc/bin/$T-gcc --sysroot=$s"
get https://ftpmirror.gnu.org/make/make-4.4.1.tar.gz dd16fb1d67bfab79a72f5e8390735c49e3e8e70b4945a15ab1f81ddb78658fb3 make.tar.gz
get https://distfiles.ariadne.space/pkgconf/pkgconf-2.3.0.tar.xz 3a9080ac51d03615e7c1910a0a2a8df08424892b5f13b0628a204d3fcce0ea8b pkgconf.tar.xz
get https://github.com/Kitware/CMake/releases/download/v3.31.6/cmake-3.31.6-linux-x86_64.tar.gz "$(curl -fsSL https://github.com/Kitware/CMake/releases/download/v3.31.6/cmake-3.31.6-SHA-256.txt | awk '/linux-x86_64.tar.gz/{print $1}')" cmake.tar.gz
get https://github.com/ninja-build/ninja/archive/refs/tags/v1.12.1.tar.gz 821bdff48a3f683bc4bb3b6f0b5fe7b2d647cf65d52aeb63328c91a6c6df285a ninja.tar.gz
mkdir -p "$d/tools"; cd "$to/get"; for f in make pkgconf ninja; do tar xf $f.tar.*; done
quiet() { "$@" > "$to/step.log" 2>&1 || { echo "error: $* (in $PWD)"; tail -30 "$to/step.log"; exit 1; }; }      # (a line each: one that fails ends it)
cd "$to/get/make-4.4.1"; quiet env CC="$cc" ./configure --host=$T --build=x86_64-pc-linux-gnu --disable-nls --without-guile --prefix=/usr; quiet make -j"$(nproc)"; cp make "$d/tools/make"; cp COPYING "$d/licenses/make"
cd "$to/get/pkgconf-2.3.0"; quiet env CC="$cc" ./configure --host=$T --build=x86_64-pc-linux-gnu --disable-shared --enable-static --prefix=/usr --with-system-libdir=/usr/lib --with-system-includedir=/usr/include; quiet make -j"$(nproc)"; cp pkgconf "$d/tools/pkgconf"; cp COPYING "$d/licenses/pkgconf"
cd "$to/get/ninja-1.12.1"; quiet env CXX="$d/gcc/bin/$T-g++ --sysroot=$s" AR="$d/gcc/bin/$T-ar" python3 configure.py --bootstrap --platform=linux; cp ninja "$d/tools/ninja"; cp COPYING "$d/licenses/ninja"
cd "$to/get"; mkdir -p cm; tar xf cmake.tar.gz -C cm --strip-components=1; rm -rf cm/doc cm/man cm/bin/cmake-gui cm/bin/ccmake cm/share/applications cm/share/icons cm/share/mime
cp -a cm "$d/cmake"; curl -fsSL https://raw.githubusercontent.com/Kitware/CMake/v3.31.6/Copyright.txt -o "$d/licenses/cmake"
cd "$here"
strip "$d"/tools/* 2>/dev/null || true
for n in gcc binutils glibc; do [ -d "$out/sysroot/usr/share/licenses/$n" ] && cp -r "$out/sysroot/usr/share/licenses/$n" "$d/licenses/$n"; done
for n in "$out"/sysroot/usr/share/licenses/*; do [ -e "$d/licenses/$(basename "$n")" ] || cp -rL "$n" "$d/licenses/" 2>/dev/null || true; done
curl -fsSL https://www.gnu.org/licenses/gpl-3.0.txt -o "$d/licenses/GPL-3.0"; curl -fsSL https://raw.githubusercontent.com/gcc-mirror/gcc/releases/gcc-13/COPYING.RUNTIME -o "$d/licenses/GCC-RUNTIME-EXCEPTION"
cp "$here/SOURCES" "$d/licenses/SOURCES"

# ---- what's called: one script with many names. Where this folder is now it finds itself, by the name that stays through updates.
cat > "$d/bin/.tool" <<'S'
#!/bin/sh
at=/run/hearth/extras/at/developer-tools
me="$(readlink -f "$0")"; own="${me%/bin/.tool}"
[ "$(readlink -f "$at" 2>/dev/null)" = "$own" ] || at="$own"
n="${0##*/}"; t=x86_64-hearth-linux-gnu; g="$at/gcc/bin/$t"
case "$n" in
  cc | gcc) exec "$g-gcc" --sysroot="$at/sysroot" "$@" ;;
  c++ | g++) exec "$g-g++" --sysroot="$at/sysroot" "$@" ;;
  cpp) exec "$g-cpp" --sysroot="$at/sysroot" "$@" ;;
  ld | ld.bfd) exec "$g-ld" --sysroot="$at/sysroot" "$@" ;;
  make | gmake) exec "$at/tools/make" "$@" ;;
  ninja) exec "$at/tools/ninja" "$@" ;;
  pkg-config | pkgconf)
    export PKG_CONFIG_LIBDIR="${PKG_CONFIG_LIBDIR:-$at/sysroot/usr/lib/pkgconfig:$at/sysroot/usr/share/pkgconfig:/usr/local/lib/pkgconfig}"
    exec "$at/tools/pkgconf" "$@" ;;
  cmake | ctest | cpack)
    export CMAKE_PREFIX_PATH="${CMAKE_PREFIX_PATH:+$CMAKE_PREFIX_PATH:}$at/sysroot/usr"
    exec "$at/cmake/bin/$n" "$@" ;;
  *) exec "$g-$n" "$@" ;;
esac
S
chmod 755 "$d/bin/.tool"
for n in $(cat "$here/commands"); do ln -s .tool "$d/bin/$n"; done
{ du -m -d4 "$d" | sort -rn | sed -n 1,24p; find "$d" -type f -size +12M -printf "%k KB %P\n" | sort -rn | sed -n 1,24p; } | sed "s#$d#.#" > "$to/SIZES"; cat "$to/SIZES"

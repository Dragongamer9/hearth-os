# The compiler, C library and C++ library for 32-bit (i686) programs: Steam's own program and many older games. A second
# set of its own (binutils, GCC, glibc, the same versions as toolchain.sh's), so the 64-bit toolchain is never built again
# for it. Run by cbase.sh in GCC's unpacked source. Kept inside the sysroot ($sys/.i686), so it's kept and thrown away with
# what was built by it. In Hearth its libraries are /usr/lib32, which is where its glibc looks for them by itself.
R="$sys/.i686"; T32=i686-hearth-linux-gnu; P32="$R/toolchain"; S32="$R/sysroot"; log32="$out/gcc32.log"
gccsrc="$PWD"
binutils_src="$(fetch https://sourceware.org/pub/binutils/releases/binutils-2.44.tar.xz ce2017e059d63e67ddb9240e9d4ec49c2893605035cd60e92ad53177f4377237 | tail -1)"
glibc_src="$(fetch https://sourceware.org/pub/glibc/releases/glibc-2.39.tar.xz f77bd47cf8170c57365ae7bf86696c118adb3b120d3259c64c502d3dc1e2d926 | tail -1)"
[ -d "$binutils_src" ] && [ -d "$glibc_src" ] || exit 1
# (the libraries built by an older one go with it)
rm -f "$sys"/.built-*-32-*
rm -rf "$R" "$out/w32"; mkdir -p "$out/w32" "$S32/usr/lib32" "$S32/usr/include"; : > "$log32"
ln -s usr/lib32 "$S32/lib"; ln -s usr/lib32 "$S32/lib32"; ln -s lib32 "$S32/usr/lib"
step32() { # words, command...
  local words="$1"; shift
  echo "== 32-bit: $words" | tee -a "$log32"
  if ! "$@" >> "$log32" 2>&1; then
    echo "error: the 32-bit toolchain stopped at: $words"
    grep -n -E 'error:|Error [0-9]|\*\*\*|No such file|cannot find' "$log32" | grep -v -E 'Werror|-error|checking' | tail -25; tail -15 "$log32"; exit 1
  fi
}
OLDPATH32="$PATH"; export PATH="$P32/bin:$PATH"
# The kernel's headers: the same for 32-bit and 64-bit programs on a PC, already in Hearth's sysroot (kernel-headers).
for d in linux asm asm-generic drm misc mtd rdma scsi sound video xen; do
  if [ -d "$sys/usr/include/$d" ]; then cp -a "$sys/usr/include/$d" "$S32/usr/include/"; fi
done
mkdir "$out/w32/binutils"; cd "$out/w32/binutils"
step32 "binutils: configure" "$binutils_src/configure" --prefix="$P32" --target=$T32 --with-sysroot="$S32" --disable-nls --disable-werror --disable-multilib --disable-gprofng --enable-deterministic-archives CFLAGS="-O2 -g0" CXXFLAGS="-O2 -g0"
step32 "binutils: build" make -j"$jobs"
step32 "binutils: install" make install
mkdir "$out/w32/gcc"; cd "$out/w32/gcc"
# (told which glibc it gets, since that comes after it: the stack guard is then kept where glibc keeps it, %gs:0x14)
step32 "GCC: configure" "$gccsrc/configure" --prefix="$P32" --target=$T32 --with-sysroot="$S32" --with-arch=i686 --with-glibc-version=2.39 --enable-languages=c,c++ --disable-multilib --disable-nls --disable-libsanitizer --disable-bootstrap CFLAGS="-O2 -g0" CXXFLAGS="-O2 -g0"
step32 "GCC: the compiler itself" make -j"$jobs" all-gcc
step32 "GCC: install the compiler" make install-gcc
mkdir "$out/w32/glibc"; cd "$out/w32/glibc"
step32 "glibc: configure" env BUILD_CC=gcc CC="$T32-gcc" CXX="$T32-g++" AR="$T32-ar" RANLIB="$T32-ranlib" CFLAGS="-O2 -g0" \
  "$glibc_src/configure" --prefix=/usr --host=$T32 --build="$("$glibc_src/scripts/config.guess")" \
  --with-headers="$S32/usr/include" --enable-kernel=5.15 --disable-werror --disable-nscd \
  --libdir=/usr/lib32 --libexecdir=/usr/lib32 libc_cv_slibdir=/usr/lib32 libc_cv_rtlddir=/usr/lib32 libc_cv_complocaledir=/usr/lib/locale
step32 "glibc: its headers" make install-bootstrap-headers=yes install-headers DESTDIR="$S32"
step32 "glibc: the start files" make -j"$jobs" csu/subdir_lib
install csu/crt1.o csu/crti.o csu/crtn.o "$S32/usr/lib32/"
"$T32-gcc" -nostdlib -nostartfiles -shared -x c /dev/null -o "$S32/usr/lib32/libc.so"
mkdir -p "$S32/usr/include/gnu"; touch "$S32/usr/include/gnu/stubs.h"
cd "$out/w32/gcc"
step32 "GCC: its support library (libgcc)" make -j"$jobs" all-target-libgcc
step32 "GCC: install libgcc" make install-target-libgcc
cd "$out/w32/glibc"
step32 "glibc: build" make -j"$jobs"
step32 "glibc: install" make install DESTDIR="$S32"
cd "$out/w32/gcc"
step32 "GCC: the rest (libstdc++)" make -j"$jobs"
step32 "GCC: install" make install
# GCC's own limits.h, made again now that the C library's headers are there (as in toolchain.sh).
gi="$(dirname "$("$P32/bin/$T32-gcc" -print-libgcc-file-name)")"
for d in include include-fixed; do
  if [ "$d" = include ] || [ -f "$gi/$d/limits.h" ]; then cat "$gccsrc/gcc/limitx.h" "$gccsrc/gcc/glimits.h" "$gccsrc/gcc/limity.h" > "$gi/$d/limits.h"; fi
done
for d in "$P32/$T32/lib" "$P32/$T32/lib32"; do
  if [ -d "$d" ]; then find "$d" -maxdepth 1 -name '*.so*' ! -name '*.py' -exec cp -a {} "$S32/usr/lib32/" \;; fi
done
find "$P32/bin" "$P32/libexec" -type f -perm -u+x -exec strip --strip-unneeded {} + 2>/dev/null || true
export PATH="$OLDPATH32"
cd "$gccsrc"; rm -rf "$out/w32"
# It works: a C and a C++ program that ask for the 32-bit loader where every 32-bit Linux program does.
printf '#include <limits.h>\n#include <stdio.h>\nchar p[PATH_MAX];\nint main(void){puts("hello");return 0;}\n' > "$out/t32.c"
printf '#include <iostream>\nint main(){std::cout<<"hello\\n";return 0;}\n' > "$out/t32.cc"
"$P32/bin/$T32-gcc" --sysroot="$S32" "$out/t32.c" -o "$out/t32-c"
"$P32/bin/$T32-g++" --sysroot="$S32" "$out/t32.cc" -o "$out/t32-cc"
printf "#include <string.h>\nint f(const char*s){char b[64];strcpy(b,s);return b[0];}\n" > "$out/t32-g.c"; "$P32/bin/$T32-gcc" --sysroot="$S32" -O2 -fstack-protector-all -S "$out/t32-g.c" -o "$out/t32-g.s"; grep -q "%gs:20" "$out/t32-g.s" || { echo "error: the 32-bit compiler keeps the stack guard somewhere else than glibc"; exit 1; }
readelf -h "$out/t32-c" | grep -q 'ELF32'; readelf -l "$out/t32-c" | grep -q '/lib/ld-linux.so.2'
test -e "$S32/usr/lib32/ld-linux.so.2"; test -e "$S32/usr/lib32/libstdc++.so.6"; test -e "$S32/usr/lib32/libgcc_s.so.1"
rm -f "$out"/t32*
echo "::notice title=32-bit toolchain::GCC, glibc and libstdc++ for i686 built, $(du -sh "$R" | cut -f1)"

#!/usr/bin/env bash
# Builds Hearth's own compiler and C library from source: binutils, GCC (C and C++) and glibc, for
# x86_64-hearth-linux-gnu. glibc (from Dec 7, 2026; musl before; the owner: "go glibc") because Steam, Proton, games
# and Nvidia's own driver are made for it. Its sysroot is the start of Hearth's system: glibc, libgcc_s, libstdc++.
# Every download is checked against GNU's signature (their published keyring), wherever it was fetched from. glibc is the build machine's own
# version (Ubuntu 24.04: 2.39) on purpose: what's built for Hearth can then also be run on the build machine when a
# build needs to (Meson's and Cargo's checks), without a wrapper. About 45 minutes on GitHub's free machines, kept.
#   toolchain.sh OUT_DIR
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
out="$(realpath -m "$1")"
T=x86_64-hearth-linux-gnu
GCC_VER=13.3.0
BINUTILS_VER=2.44
GLIBC_VER=2.39
KERNEL="$(awk '$1=="version"{print $2}' "$here/kernel.config")"
P="$out/toolchain"; S="$P/sysroot"
# glibc keeps the stack guard in each thread's own storage (fs:0x28) and has __stack_chk_fail. This GCC was configured before
# there was a glibc to ask, so it looked for a __stack_chk_guard that isn't there (found by the qt part, Dec 23, 2026):
# anything with -fstack-protector failed to link. Said in GCC's own settings file, so the compiler isn't built again.
stack_guard() {
  local dir; dir="$(dirname "$("$P/bin/$T-gcc" -print-libgcc-file-name)")"
  rm -f "$dir/specs"
  "$P/bin/$T-gcc" -dumpspecs | awk '
    want=="cc1" { print $0 " -mstack-protector-guard=tls -mstack-protector-guard-reg=fs -mstack-protector-guard-offset=40"; want=""; next }
    want=="ssp" { print "%{fstack-protector:}"; want=""; next }
    /^\*cc1:$/ { want="cc1" } /^\*link_ssp:$/ { want="ssp" } { print }' > "$dir/specs.new" && mv "$dir/specs.new" "$dir/specs"
  printf '#include <string.h>\nint main(int n, char **v){char b[64]; strcpy(b, v[0]); return b[0]==n;}\n' > "$out/tc-guard.c"
  "$P/bin/$T-gcc" --sysroot="$S" -O2 -fstack-protector-strong -shared -fPIC -Wl,--no-undefined "$out/tc-guard.c" -o "$out/tc-guard.so"
  "$P/bin/$T-gcc" --sysroot="$S" -O2 -fstack-protector-all "$out/tc-guard.c" -o "$out/tc-guard"
  cp "$out/tc-guard.c" "$out/tc-guard.cc"; "$P/bin/$T-g++" --sysroot="$S" -O2 -fstack-protector-strong "$out/tc-guard.cc" -o "$out/tc-guard"
  "$P/bin/$T-objdump" -d "$out/tc-guard" | grep -q '%fs:0x28' || { echo "error: the stack guard isn't glibc's"; return 1; }
  rm -f "$out"/tc-guard*
}
if [ -x "$P/bin/$T-gcc" ] && [ -e "$S/usr/lib/libc.so.6" ] && [ -e "$S/usr/lib/libstdc++.so.6" ]; then
  stack_guard
  echo "toolchain kept from before: $("$P/bin/$T-gcc" --version | head -1), glibc $GLIBC_VER"
  exit 0
fi
work="$out/tc-work"; log="$out/toolchain.log"
rm -rf "$work" "$P"; mkdir -p "$work" "$S/usr/lib" "$S/usr/include"; : > "$log"
# One folder for libraries, the way Hearth's system has it: /lib and /lib64 are /usr/lib.
ln -s usr/lib "$S/lib"; ln -s usr/lib "$S/lib64"; ln -s lib "$S/usr/lib64"
jobs="$(nproc)"
export PATH="$P/bin:$PATH"
# On a failure: the step, the lines that say why (a parallel build's last lines are often another part's), the end.
step() { # words, command...
  local words="$1"; shift
  echo "== $words" | tee -a "$log"
  if ! "$@" >>"$log" 2>&1; then
    echo "error: the toolchain stopped at: $words"
    grep -n -E 'error:|Error [0-9]|\*\*\*|No such file|not found|cannot find' "$log" | grep -v -E 'Werror|-error|checking' | tail -25
    echo ...; tail -15 "$log"
    exit 1
  fi
}
cd "$work"
# GNU's own server (ftp.gnu.org) couldn't be reached from GitHub on Dec 7, and its mirror picker handed out
# mirrors that failed: each file is tried from the project's own home (sourceware.org), kernel.org's GNU mirror,
# then GNU's server. Wherever it came from, it must carry GNU's signature.
dl() { # file-name, url... -> the first that downloads
  local file="$1" u; shift
  for u in "$@"; do
    curl -fsSL --connect-timeout 20 --retry 2 --retry-delay 5 -o "$file" "$u" 2>>"$log" && return 0
    echo "  $u didn't download" >>"$log"
  done
  echo "error: $file couldn't be downloaded from any of: $*"; exit 1
}
get() { # file-name, url... : downloaded, then checked against GNU's signature
  local file="$1" u sigs=(); shift
  dl "$file" "$@"
  for u in "$@"; do sigs+=("$u.sig"); done
  dl "$file.sig" "${sigs[@]}"
  if ! gpgv --keyring "$work/gnu-keyring.gpg" "$file.sig" "$file" >>"$log" 2>&1; then
    echo "error: $file isn't signed by a key in GNU's keyring: not built"; tail -5 "$log"; exit 1
  fi
  echo "$file: signed by GNU, sha256 $(sha256sum "$file" | cut -d' ' -f1)"
}
K=https://mirrors.kernel.org/gnu; G=https://ftp.gnu.org/gnu; SW=https://sourceware.org/pub
dl gnu-keyring.gpg "$K/gnu-keyring.gpg" "$G/gnu-keyring.gpg" https://ftpmirror.gnu.org/gnu-keyring.gpg
get "binutils-$BINUTILS_VER.tar.xz" "$SW/binutils/releases/binutils-$BINUTILS_VER.tar.xz" "$K/binutils/binutils-$BINUTILS_VER.tar.xz" "$G/binutils/binutils-$BINUTILS_VER.tar.xz"
get "gcc-$GCC_VER.tar.xz" "https://gcc.gnu.org/pub/gcc/releases/gcc-$GCC_VER/gcc-$GCC_VER.tar.xz" "$K/gcc/gcc-$GCC_VER/gcc-$GCC_VER.tar.xz" "$G/gcc/gcc-$GCC_VER/gcc-$GCC_VER.tar.xz"
get "glibc-$GLIBC_VER.tar.xz" "$SW/glibc/releases/glibc-$GLIBC_VER.tar.xz" "$K/glibc/glibc-$GLIBC_VER.tar.xz" "$G/glibc/glibc-$GLIBC_VER.tar.xz"
for f in binutils-$BINUTILS_VER gcc-$GCC_VER glibc-$GLIBC_VER; do tar xf "$f.tar.xz"; done
# The kernel's headers (what glibc is built on), from the same kernel Hearth runs, checked against kernel.org's list.
kurl="https://cdn.kernel.org/pub/linux/kernel/v${KERNEL%%.*}.x"
curl -fsSL --retry 5 --retry-all-errors -O "$kurl/linux-$KERNEL.tar.xz"
curl -fsSL --retry 5 --retry-all-errors "$kurl/sha256sums.asc" | grep " linux-$KERNEL.tar.xz\$" | sha256sum -c - >>"$log"
tar xf "linux-$KERNEL.tar.xz"
step "the kernel's headers" make -s -C "linux-$KERNEL" headers_install INSTALL_HDR_PATH="$S/usr" ARCH=x86_64
rm -rf "linux-$KERNEL" "linux-$KERNEL.tar.xz"

mkdir b-binutils && cd b-binutils
step "binutils: configure" ../binutils-$BINUTILS_VER/configure --prefix="$P" --target=$T --with-sysroot="$S" --disable-nls --disable-werror --disable-multilib --disable-gprofng --enable-deterministic-archives CFLAGS="-O2 -g0" CXXFLAGS="-O2 -g0"
step "binutils: build" make -j"$jobs"
step "binutils: install" make install
cd "$work"; rm -rf b-binutils

mkdir b-gcc && cd b-gcc
step "GCC: configure" ../gcc-$GCC_VER/configure --prefix="$P" --target=$T --with-sysroot="$S" --enable-languages=c,c++ --disable-multilib --disable-nls --disable-libsanitizer --disable-bootstrap CFLAGS="-O2 -g0" CXXFLAGS="-O2 -g0"
step "GCC: the compiler itself" make -j"$jobs" all-gcc
step "GCC: install the compiler" make install-gcc
cd "$work"

mkdir b-glibc && cd b-glibc
step "glibc: configure" env BUILD_CC=gcc CC="$T-gcc" CXX="$T-g++" AR="$T-ar" RANLIB="$T-ranlib" CFLAGS="-O2 -g0" \
  ../glibc-$GLIBC_VER/configure --prefix=/usr --host=$T --build="$(../glibc-$GLIBC_VER/scripts/config.guess)" \
  --with-headers="$S/usr/include" --enable-kernel=5.15 --disable-werror --disable-nscd \
  --libdir=/usr/lib --libexecdir=/usr/lib libc_cv_slibdir=/usr/lib libc_cv_rtlddir=/usr/lib
step "glibc: its headers" make install-bootstrap-headers=yes install-headers DESTDIR="$S"
step "glibc: the start files" make -j"$jobs" csu/subdir_lib
install csu/crt1.o csu/crti.o csu/crtn.o "$S/usr/lib/"
# A stand-in libc for building GCC's own support library; the real one replaces it below.
"$T-gcc" -nostdlib -nostartfiles -shared -x c /dev/null -o "$S/usr/lib/libc.so"
mkdir -p "$S/usr/include/gnu" && touch "$S/usr/include/gnu/stubs.h"
cd "$work/b-gcc"
step "GCC: its support library (libgcc)" make -j"$jobs" all-target-libgcc
step "GCC: install libgcc" make install-target-libgcc
cd "$work/b-glibc"
step "glibc: build" make -j"$jobs"
step "glibc: install" make install DESTDIR="$S"
cd "$work/b-gcc"
step "GCC: the rest (libstdc++)" make -j"$jobs"
step "GCC: install" make install
# GCC's own limits.h was made before glibc's headers were in the sysroot (all-gcc comes first), so it never reaches
# glibc's (no PATH_MAX: libudev-zero failed on Dec 7). Made again now, as GCC makes it with the C library in place.
gi="$(dirname "$("$P/bin/$T-gcc" -print-libgcc-file-name)")"
for d in include include-fixed; do
  [ "$d" = include ] || [ -f "$gi/$d/limits.h" ] || continue
  cat ../gcc-$GCC_VER/gcc/limitx.h ../gcc-$GCC_VER/gcc/glimits.h ../gcc-$GCC_VER/gcc/limity.h > "$gi/$d/limits.h"
done
# GCC's shared libraries (libgcc_s, libstdc++, libatomic...) into the system's library folder.
for d in "$P/$T/lib64" "$P/$T/lib"; do
  [ -d "$d" ] && find "$d" -maxdepth 1 -name '*.so*' ! -name '*.py' -exec cp -a {} "$S/usr/lib/" \;
done
cd "$out"; rm -rf "$work"
# It works: a C and a C++ program, made for Hearth, that ask for Hearth's own loader.
printf '#include <stdio.h>\nint main(void){puts("hello");return 0;}\n' > "$out/tc-hello.c"
printf '#include <iostream>\nint main(){std::cout<<"hello\\n";return 0;}\n' > "$out/tc-hello.cc"
"$P/bin/$T-gcc" --sysroot="$S" "$out/tc-hello.c" -o "$out/tc-hello-c"
"$P/bin/$T-g++" --sysroot="$S" "$out/tc-hello.cc" -o "$out/tc-hello-cc"
# limits.h reaches glibc's (PATH_MAX, as programs written for POSIX expect).
printf '#include <limits.h>\nchar p[PATH_MAX];\nint main(void){return 0;}\n' > "$out/tc-limits.c"
"$P/bin/$T-gcc" --sysroot="$S" -std=c99 -D_XOPEN_SOURCE=700 -c "$out/tc-limits.c" -o "$out/tc-limits.o"
readelf -l "$out/tc-hello-c" | grep -q '/lib64/ld-linux-x86-64.so.2'
test -e "$S/lib64/ld-linux-x86-64.so.2" && test -e "$S/usr/lib/libstdc++.so.6" && test -e "$S/usr/lib/libgcc_s.so.1"
rm -f "$out"/tc-hello*
stack_guard
echo "$("$P/bin/$T-gcc" --version | head -1), binutils $BINUTILS_VER, glibc $GLIBC_VER"

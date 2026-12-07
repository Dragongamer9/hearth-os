#!/usr/bin/env bash
# Builds Hearth's own compiler from source: GCC (C and C++) and binutils for x86_64-linux-musl, with musl as the C
# library, using musl-cross-make (pinned; every download checked against its recorded hash). Its sysroot is the start
# of Hearth's system: musl, libgcc_s, libstdc++. About 45 minutes on GitHub's free machines, then kept.
#   toolchain.sh OUT_DIR
set -euo pipefail
out="$(realpath -m "$1")"
MCM_COMMIT=5e8042e63de29f8473fc3b0b831a587ba284e1a8
if [ -x "$out/toolchain/bin/x86_64-linux-musl-gcc" ]; then
  echo "toolchain kept from before: $("$out/toolchain/bin/x86_64-linux-musl-gcc" --version | head -1)"
  exit 0
fi
work="$out/mcm"
rm -rf "$work"
git clone -q https://github.com/richfelker/musl-cross-make "$work"
git -C "$work" checkout -q "$MCM_COMMIT"
cat > "$work/config.mak" <<MAK
TARGET = x86_64-linux-musl
OUTPUT = $out/toolchain
GCC_VER = 9.4.0
BINUTILS_VER = 2.44
MUSL_VER = 1.2.6
# Kernel headers come from our own kernel's source (cbase.sh), not here.
LINUX_VER =
# GNU's own server: the mirror picker (ftpmirror.gnu.org) handed out mirrors whose downloads failed three times
# running (Dec 7). Every download is still checked against its recorded hash.
GNU_SITE = https://ftp.gnu.org/gnu
COMMON_CONFIG += --disable-nls CFLAGS="-O2 -g0" CXXFLAGS="-O2 -g0"
GCC_CONFIG += --enable-languages=c,c++ --disable-multilib --disable-libsanitizer
MAK
# On a failure, the lines that say why (a parallel build's last lines are often another part's), then the end.
why() { grep -n -E 'error:|Error [0-9]|\*\*\*|No such file|not found|failed' "$out/toolchain.log" | grep -v -E 'Werror|-error' | head -30; echo ...; tail -20 "$out/toolchain.log"; }
# Downloads time out now and then (musl.libc.org): fetch the sources first, three tries.
for try in 1 2 3; do make -C "$work" extract_all >"$out/toolchain.log" 2>&1 && break; echo "downloads: try $try didn't finish"; sleep 30; done
make -C "$work" -j"$(nproc)" >"$out/toolchain.log" 2>&1 || { why; exit 1; }
make -C "$work" install >>"$out/toolchain.log" 2>&1 || { tail -40 "$out/toolchain.log"; exit 1; }
rm -rf "$work"
"$out/toolchain/bin/x86_64-linux-musl-gcc" --version | head -1

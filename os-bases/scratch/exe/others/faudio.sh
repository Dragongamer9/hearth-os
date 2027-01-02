#!/bin/bash
# faudio.sh FOLDER [SOURCE.tar.gz]   builds FAudio.dll and, for 32 bit programs, FAudio32.dll (XAudio2's mixing, zlib license, https://github.com/FNA-XNA/FAudio) from its source, unchanged, into FOLDER,
# with its license beside it. Needs mingw-w64 and cmake. In the system it belongs in /usr/share/brackhorn/windows.
set -euo pipefail
out=$(mkdir -p "$1" && cd "$1" && pwd); v=27.01; sum=5f3e597d6df6738da06d1bf4b3166a5ee085608e9c9bb4b6e8a9bea3f82cdfa9
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
if [ -n "${2:-}" ]; then cp "$2" "$t/f.tgz"; else curl -fsSL --retry 3 -o "$t/f.tgz" "https://github.com/FNA-XNA/FAudio/archive/refs/tags/$v.tar.gz"; fi; echo "$sum  $t/f.tgz" | sha256sum -c --quiet
tar -C "$t" -xzf "$t/f.tgz"
# (its own Windows side, so it plays through WASAPI; without the WMA decoding, which needs Windows' Media Foundation)
for w in x86_64: i686:32; do
  g=${w%:*}-w64-mingw32; n=FAudio${w#*:}.dll
  cmake -S "$t/FAudio-$v" -B "$t/b$n" -DCMAKE_SYSTEM_NAME=Windows -DCMAKE_C_COMPILER=$g-gcc -DPLATFORM_WIN32=ON -DWMA_DECODING=OFF -DFAUDIO_INSTALL=OFF -DCMAKE_BUILD_TYPE=Release >/dev/null
  cmake --build "$t/b$n" -j"$(nproc)" >/dev/null; $g-strip -o "$out/$n" "$t/b$n/FAudio.dll"
done
cp "$t/FAudio-$v/LICENSE" "$out/FAudio-LICENSE.txt"

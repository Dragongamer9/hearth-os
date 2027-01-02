#!/bin/bash
# linux.sh FOLDER   the same game made for Linux from the same source (Chocolate Doom 3.1.0) with the same SDL its makers ship for Windows (2.30.5, zlib
# license), and DXVK's own build for Linux (2.5.3): to compare with. Nothing of them is kept in the repo.
set -e; cd "$1"; G=https://github.com
get() { [ -s "$1" ] || curl -fsSL --retry 3 -m 120 -o "$1" "$3"; echo "$2  $1" | sha256sum -c --quiet; }
get doom-src.tgz f2c64843dcec312032b180c3b2f34b4cb26c4dcdaa7375a1601a3b1df11ef84d $G/chocolate-doom/chocolate-doom/archive/refs/tags/chocolate-doom-3.1.0.tar.gz
get sdl.tgz f374f3fa29c37dfcc20822d4a7d7dc57e58924d1a5f2ad511bfab4c8193de63b $G/libsdl-org/SDL/releases/download/release-2.30.5/SDL2-2.30.5.tar.gz
get dxvk-linux.tgz 84db7eb8b05b96e05af034a563b8212c82609e3f7d23cb90ce128795b56b80ec $G/doitsujin/dxvk/releases/download/v2.5.3/dxvk-native-2.5.3-steamrt-sniper.tar.gz
mkdir -p native; tar xzf sdl.tgz; tar xzf doom-src.tgz; tar xzf dxvk-linux.tgz -C native
[ -e sdl/lib/libSDL2-2.0.so.0 ] || { cmake -S SDL2-2.30.5 -B sdl-build -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX="$1/sdl" -DCMAKE_INSTALL_LIBDIR=lib -DSDL_STATIC=OFF -DSDL_X11=OFF -DSDL_PIPEWIRE=OFF -DSDL_TEST=OFF; cmake --build sdl-build -j4; cmake --install sdl-build; }
cmake -S chocolate-doom-chocolate-doom-3.1.0 -B doom-build -DCMAKE_BUILD_TYPE=Release -DCMAKE_PREFIX_PATH="$1/sdl"; cmake --build doom-build -j4 --target chocolate-doom
g++ -O2 -w -o pictures-linux "$2/pictures.cpp" -I native/usr/include/dxvk -I sdl/include -L "$(dirname "$(find native -name 'libdxvk_d3d9.so' | grep -v 32 | head -1)")" -ldxvk_d3d9 -L sdl/lib -lSDL2

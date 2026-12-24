# libvpx: VP8 and VP9 (its own configure).
CROSS="$T-" CC="$out/bin/hearth-gcc" CXX="$out/bin/hearth-g++" LD="$out/bin/hearth-g++" ./configure --target=x86_64-linux-gcc --prefix=/usr --enable-shared --disable-static \
  --enable-pic --enable-vp9-highbitdepth --disable-examples --disable-tools --disable-docs --disable-unit-tests --disable-install-srcs > configure.log 2>&1 || { echo "error: libvpx's configure failed:"; tail -n 30 configure.log; tail -n 30 config.log 2>/dev/null; exit 1; }
make -j"$jobs" > make.log 2>&1 || { echo "error: libvpx didn't build:"; grep -E -A8 'error' make.log | head -40; exit 1; }
make install DESTDIR="$sys" > /dev/null

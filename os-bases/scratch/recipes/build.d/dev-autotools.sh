# Autotools, shared only, without the .la files libtool leaves (they point at the build machine's /usr/lib).
find "$sys/usr/lib" -maxdepth 1 -name '*.la' -delete
# shellcheck disable=SC2086
if ! CC="$out/bin/hearth-gcc" CXX="$out/bin/hearth-g++" ./configure --host=$T --prefix=/usr --libdir=/usr/lib --disable-static --enable-shared $args > configure.log 2>&1; then
  echo "error: $name's configure failed:"; tail -30 configure.log; exit 1
fi
make -s -j"$jobs" > make.log 2>&1 || { echo "error: $name didn't build:"; grep -B2 -A8 -iE 'error' make.log | head -60; exit 1; }
make -s install DESTDIR="$sys" >/dev/null
find "$sys/usr/lib" -maxdepth 1 -name '*.la' -delete

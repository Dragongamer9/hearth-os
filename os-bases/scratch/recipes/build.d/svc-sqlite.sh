# SQLite's configure isn't autotools any more (and refuses switches it doesn't know).
if ! CC="$out/bin/hearth-gcc" AR="$T-ar" CFLAGS="-O2 -DSQLITE_ENABLE_COLUMN_METADATA=1 -DSQLITE_ENABLE_UNLOCK_NOTIFY=1 -DSQLITE_SECURE_DELETE=1" ./configure --host="$T" --prefix=/usr --disable-static --enable-shared --disable-readline --soname=legacy --fts5 --rtree > configure.log 2>&1; then
  echo "error: sqlite's configure failed:"; tail -30 configure.log; exit 1; fi
make -j"$jobs" > make.log 2>&1 || { echo "error: sqlite didn't build:"; grep -E -A8 'rror:|Error [0-9]' make.log | head -40; exit 1; }
make install DESTDIR="$sys" > install.log 2>&1 || { echo "error: sqlite didn't install:"; tail -20 install.log; exit 1; }
rm -f "$sys/usr/lib/libsqlite3.la"

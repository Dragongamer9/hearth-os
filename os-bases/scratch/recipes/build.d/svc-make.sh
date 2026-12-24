make -j"$jobs" CC="$out/bin/hearth-gcc" AR="$T-ar" PREFIX=/usr LIBDIR=lib > make.log 2>&1 || { echo "error: $name didn't build:"; tail -30 make.log; exit 1; }
make install DESTDIR="$sys" PREFIX=/usr LIBDIR=lib CC="$out/bin/hearth-gcc" AR="$T-ar" > install.log 2>&1 || { echo "error: $name didn't install:"; tail -20 install.log; exit 1; }

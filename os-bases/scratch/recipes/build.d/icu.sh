# ICU (sorting, dates and text the way each language does them). Its build runs tools of its own, so it's built once for this
# machine first (thrown away after), then for Hearth.
mkdir build-host && (cd build-host && env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR ../source/configure --disable-tests --disable-samples --disable-extras >/dev/null && make -s -j"$jobs" >/dev/null) </dev/null
mkdir build && cd build
CC="$out/bin/hearth-gcc" CXX="$out/bin/hearth-g++" AR="$T-ar" RANLIB="$T-ranlib" CXXFLAGS="-O2" CFLAGS="-O2" ../source/configure --host=$T --prefix=/usr --with-cross-build="$PWD/../build-host" \
  --disable-tests --disable-samples --disable-extras --disable-static --enable-shared >/dev/null </dev/null
make -s -j"$jobs" >/dev/null </dev/null && make -s install DESTDIR="$sys" >/dev/null </dev/null

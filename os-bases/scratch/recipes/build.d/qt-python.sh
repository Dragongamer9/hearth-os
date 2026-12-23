# Python: once for this machine (cross-building Python needs a Python of the same version; $out/host/python), then for Hearth.
# Hearth's glibc is this machine's version, so $out/bin/hearth-python3 can run Hearth's own Python here: the modules below ask it
# how they should be built.
pyhost="$out/host/python"
if [ "$("$pyhost/bin/python3" --version 2>/dev/null)" != "Python $version" ]; then
  rm -rf "$pyhost"; mkdir build-host
  (cd build-host && env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR ../configure --prefix="$pyhost" --without-ensurepip --disable-test-modules >/dev/null \
    && env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR make -s -j"$jobs" >/dev/null 2>&1 && make -s install >/dev/null 2>&1) </dev/null || { echo "error: Python for this machine didn't build"; exit 1; }
  rm -rf build-host
fi
mkdir build && cd build
if ! CC="$out/bin/hearth-gcc" CXX="$out/bin/hearth-g++" AR="$T-ar" READELF="$T-readelf" ../configure --host=x86_64-hearth-linux-gnu --build=x86_64-pc-linux-gnu --prefix=/usr --enable-shared --without-ensurepip \
<<<<<<< HEAD
  --disable-test-modules --without-static-libpython --with-system-expat --with-build-python="$pyhost/bin/python3" ac_cv_file__dev_ptmx=yes ac_cv_file__dev_ptc=no ac_cv_buggy_getaddrinfo=no > setup.log 2>&1 </dev/null; then
=======
  --disable-test-modules --without-static-libpython --with-system-expat --with-build-python="$pyhost/bin/python3" ac_cv_file__dev_ptmx=yes ac_cv_file__dev_ptc=no > setup.log 2>&1 </dev/null; then
>>>>>>> origin/hearth/scratch-games
  echo "error: Python's setup failed:"; tail -25 setup.log; exit 1
fi
make -j"$jobs" > make.log 2>&1 </dev/null || { echo "error: Python didn't build:"; grep -E -A8 'error:|Error ' make.log | head -50; exit 1; }
sed -n '/The necessary bits/,/^$/p;/Following modules built successfully/,/^$/p;/not found/p' make.log | head -30
make install DESTDIR="$sys" > install.log 2>&1 </dev/null || { echo "error: Python didn't install:"; tail -20 install.log; exit 1; }
cd ..
rl="$out/host/runlib"
cat > "$out/bin/hearth-python3" <<SH
#!/bin/sh
# Hearth's own Python, run on this build machine: its libraries, but this machine's glibc (the same version).
mkdir -p "$rl"; for l in libpython3 libffi libz libbz2 liblzma libssl libcrypto libexpat libsqlite3; do for f in "$sys"/usr/lib/\$l*.so*; do [ -e "\$f" ] && ln -sf "\$f" "$rl/"; done; done
LD_LIBRARY_PATH="$rl" exec "$sys/usr/bin/python3" "\$@"
SH
chmod +x "$out/bin/hearth-python3"
"$out/bin/hearth-python3" -c 'import sys, ssl, sqlite3, ctypes, lzma, bz2, zlib, hashlib; print("Hearth has Python", sys.version.split()[0], "with", ssl.OPENSSL_VERSION, "and SQLite", sqlite3.sqlite_version)' </dev/null

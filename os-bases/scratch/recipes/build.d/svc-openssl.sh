# OpenSSL: its own Configure. Certificates and settings are in /etc/ssl. Kernel TLS on (big downloads cost less).
if ! CC="$out/bin/hearth-gcc" AR="$T-ar" RANLIB="$T-ranlib" ./Configure linux-x86_64 --prefix=/usr --openssldir=/etc/ssl --libdir=lib shared enable-ktls no-tests no-docs > configure.log 2>&1; then
  echo "error: openssl's Configure failed:"; tail -30 configure.log; exit 1; fi
make -j"$jobs" > make.log 2>&1 || { echo "error: openssl didn't build:"; grep -E -A8 'error:|Error [0-9]' make.log | head -40; exit 1; }
make install_sw install_ssldirs DESTDIR="$sys" > install.log 2>&1 || { echo "error: openssl didn't install:"; tail -20 install.log; exit 1; }
rm -f "$sys/usr/lib/libssl.a" "$sys/usr/lib/libcrypto.a"

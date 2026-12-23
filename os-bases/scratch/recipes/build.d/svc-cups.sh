# CUPS: only its own socket (no port on the network), no web pages, started when somebody asks (hearth-sys wait-for hands it the
# socket the way CUPS calls "upstart"). Network printers are found by hearth-find, not by a program that runs all the time.
if ! CC="$out/bin/hearth-gcc" CXX="$out/bin/hearth-g++" AR="$T-ar" RANLIB="$T-ranlib" ./configure --host="$T" --prefix=/usr --sysconfdir=/etc --localstatedir=/var --libdir=/usr/lib \
  --with-dnssd=no --with-tls=openssl --disable-gssapi --enable-libusb --with-ondemand=upstart --with-systemd=no --without-rcdir --with-xinetd=no --disable-webif --disable-browsing --disable-default-shared \
  --with-cups-user=lp --with-cups-group=lp --with-system-groups="wheel root" --with-rundir=/run/cups --with-logdir=/var/log/cups --with-domainsocket=/run/cups/cups.sock \
  --with-languages=none --with-docdir=/usr/share/doc/cups --with-menudir=no --with-icondir=no --with-access-log-level=none > configure.log 2>&1; then
  echo "error: cups' configure failed:"; tail -30 configure.log; exit 1; fi
grep -E '^#define (HAVE_ONDEMAND|HAVE_UPSTART|HAVE_OPENSSL|HAVE_LIBUSB|HAVE_LIBPAM)' config.h | tr '\n' ' '
grep -q '^#define HAVE_UPSTART' config.h && grep -q '^#define HAVE_OPENSSL' config.h || { echo "error: cups was set up without starting on demand, or without TLS"; exit 1; }
make -j"$jobs" > make.log 2>&1 || { echo "error: cups didn't build:"; grep -E -A8 'error:|Error [0-9]' make.log | head -40; exit 1; }
make install BUILDROOT="$sys" DSTROOT="$sys" > install.log 2>&1 || { echo "error: cups didn't install:"; tail -20 install.log; exit 1; }
sed -i "s#^prefix=.*#prefix=/usr#" "$sys/usr/lib/pkgconfig/cups.pc" 2>/dev/null || true

# eudev in place of libudev-zero (../list): a real udev, with its rules and its list of known devices. libudev-zero's files go
# first: the same library name, so what's linked to it already uses this one.
rm -f "$sys"/usr/lib/libudev.* "$sys"/usr/include/libudev.h "$sys"/usr/lib/pkgconfig/libudev.pc "$sys"/usr/lib/*.la
if ! CC="$out/bin/hearth-gcc" ./configure --host=$T --prefix=/usr --exec-prefix=/usr --bindir=/usr/bin --sbindir=/usr/bin --libdir=/usr/lib --sysconfdir=/etc \
    --with-rootprefix=/usr --with-rootlibdir=/usr/lib --with-rootlibexecdir=/usr/lib/udev --with-rootrundir=/run \
    --disable-static --enable-shared --disable-manpages --disable-selinux --enable-kmod --enable-blkid --enable-hwdb --enable-programs > configure.log 2>&1; then
  echo "error: $name's configure failed:"; tail -30 configure.log; exit 1
fi
make -j"$jobs" > make.log 2>&1 || { echo "error: $name didn't build:"; grep -E -A8 'error:|Error [0-9]|undefined reference' make.log | head -60; exit 1; }
make install DESTDIR="$sys" > install.log 2>&1 || { echo "error: $name didn't install:"; tail -20 install.log; exit 1; }
rm -f "$sys"/usr/lib/*.la
ls "$sys"/usr/bin/udevadm "$sys"/usr/lib/libudev.so.1 "$sys"/usr/lib/udev/rules.d >/dev/null || { echo "error: $name: udevadm, libudev or the rules weren't made"; exit 1; }
find "$sys/usr" -name udevd -type f | grep -q . || { echo "error: $name: udevd wasn't made"; exit 1; }

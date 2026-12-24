# ext4's programs and libraries; libblkid and libuuid are util-linux's (20-services).
rm -f "$sys"/usr/lib/*.la
CC="$out/bin/hearth-gcc" ./configure --host="$T" --prefix=/usr --sysconfdir=/etc --sbindir=/usr/bin --enable-elf-shlibs --disable-libblkid --disable-libuuid --disable-uuidd --disable-fsck \
  --disable-nls --disable-e2initrd-helper --with-udev-rules-dir=no --with-crond-dir=no --with-systemd-unit-dir=no > configure.log 2>&1 || { echo "error: e2fsprogs's configure failed:"; tail -30 configure.log; exit 1; }
make -j"$jobs" > make.log 2>&1 || { echo "error: e2fsprogs didn't build:"; grep -E -A8 'error' make.log | head -40; exit 1; }
make install install-libs DESTDIR="$sys" > install.log 2>&1 || { echo "error: e2fsprogs didn't install:"; tail -20 install.log; exit 1; }
rm -f "$sys"/usr/lib/lib{ext2fs,e2p,ss,com_err}.a

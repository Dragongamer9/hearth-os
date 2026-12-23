# lspci and the list of what every PCI part is called (pci.ids).
make -s CC="$out/bin/hearth-gcc" AR="$T-ar" RANLIB="$T-ranlib" CROSS_COMPILE= HOST=x86_64-linux PREFIX=/usr SBINDIR=/usr/bin SHAREDIR=/usr/share LIBDIR=/usr/lib SHARED=yes DNS=no HWDB=no LIBKMOD=no ZLIB=no STRIP= \
  install install-lib DESTDIR="$sys" </dev/null >/dev/null
test -f "$sys/usr/share/pci.ids"

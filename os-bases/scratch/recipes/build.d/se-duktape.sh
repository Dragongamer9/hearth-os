# duktape: its own Makefile, a shared library.
mk=(CC="$out/bin/hearth-gcc" LIBDIR=/lib)
make -f Makefile.sharedlibrary "${mk[@]}" INSTALL_PREFIX=/usr > make.log 2>&1 || { echo "error: $name didn't build:"; tail -20 make.log; exit 1; }
make -f Makefile.sharedlibrary install "${mk[@]}" INSTALL_PREFIX=/usr DESTDIR="$sys" > install.log 2>&1 || { echo "error: $name didn't install:"; tail -20 install.log; exit 1; }
test -e "$sys/usr/lib/libduktape.so" && test -e "$sys/usr/lib/pkgconfig/duktape.pc" || { echo "error: $name: libduktape.so or duktape.pc isn't there"; tail -20 install.log; exit 1; }

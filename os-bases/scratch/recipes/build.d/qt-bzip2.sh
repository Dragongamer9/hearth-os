# bzip2 has no configure script: its shared library and programs, the way distributions make them.
make -s -f Makefile-libbz2_so CC="$out/bin/hearth-gcc" CFLAGS="-O2 -fPIC -D_FILE_OFFSET_BITS=64" </dev/null
make -s CC="$out/bin/hearth-gcc" AR="$T-ar" RANLIB="$T-ranlib" CFLAGS="-O2 -D_FILE_OFFSET_BITS=64" libbz2.a bzip2 bzip2recover </dev/null
install -m755 bzip2-shared "$sys/usr/bin/bzip2"; ln -sf bzip2 "$sys/usr/bin/bunzip2"; ln -sf bzip2 "$sys/usr/bin/bzcat"
install -m644 bzlib.h "$sys/usr/include/"; install -m755 libbz2.so.1.0.8 "$sys/usr/lib/"
ln -sf libbz2.so.1.0.8 "$sys/usr/lib/libbz2.so.1.0"; ln -sf libbz2.so.1.0.8 "$sys/usr/lib/libbz2.so.1"; ln -sf libbz2.so.1.0.8 "$sys/usr/lib/libbz2.so"
printf 'prefix=/usr\nlibdir=/usr/lib\nincludedir=/usr/include\nName: bzip2\nDescription: bzip2\nVersion: 1.0.8\nLibs: -L${libdir} -lbz2\nCflags: -I${includedir}\n' > "$sys/usr/lib/pkgconfig/bzip2.pc"

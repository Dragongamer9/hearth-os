# NSPR, what NSS stands on. Built as if for this machine: Hearth's glibc is the build machine's version, so its own little helper
# programs run here.
cd nspr
CC="$out/bin/hearth-gcc" CXX="$out/bin/hearth-g++" ./configure --prefix=/usr --libdir=/usr/lib --with-mozilla --with-pthreads --enable-64bit > configure.log 2>&1 || { echo "error: $name's configure failed:"; tail -25 configure.log; exit 1; }
make -s -j"$jobs" > make.log 2>&1 && make -s install DESTDIR="$sys" >> make.log 2>&1 || { echo "error: $name didn't build:"; tail -40 make.log; exit 1; }
rm -f "$sys"/usr/lib/lib{nspr4,plc4,plds4}.a "$sys"/usr/bin/{compile-et.pl,prerr.properties}
test -e "$sys/usr/lib/libnspr4.so" || { echo "error: $name: no libnspr4.so"; exit 1; }

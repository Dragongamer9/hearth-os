# libcap: single privileges for programs (Flatpak, bubblewrap, PipeWire). Its own make files.
make -j"$jobs" CROSS_COMPILE="$T-" CC="$out/bin/hearth-gcc" BUILD_CC=gcc AR="$T-ar" RANLIB="$T-ranlib" OBJCOPY="$T-objcopy" lib=lib prefix=/usr SBINDIR=/usr/bin GOLANG=no PAM_CAP=no > make.log 2>&1 || { echo "error: libcap didn't build:"; tail -30 make.log; exit 1; }
make install CROSS_COMPILE="$T-" CC="$out/bin/hearth-gcc" BUILD_CC=gcc lib=lib prefix=/usr SBINDIR=/usr/bin GOLANG=no PAM_CAP=no RAISE_SETFCAP=no DESTDIR="$sys" > install.log 2>&1 || { echo "error: libcap didn't install:"; tail -20 install.log; exit 1; }
rm -f "$sys"/usr/lib/lib{cap,psx}.a

# FUSE 2's library only (libfuse.so.2): the older AppImages open it. fusermount is FUSE 3's (parts.d/50-apps.sh).
rm -f "$sys"/usr/lib/*.la
# closefrom has been in glibc since 2.34, with another shape: FUSE 2's own copy is only in ulockmgr, which isn't built.
CC="$out/bin/hearth-gcc" ./configure --host="$T" --prefix=/usr --disable-static --enable-shared --enable-lib --disable-util --disable-example --disable-mtab > configure.log 2>&1 || { echo "error: fuse2's configure failed:"; tail -30 configure.log; exit 1; }
make -j"$jobs" -C lib libfuse.la > make.log 2>&1 || { echo "error: fuse2 didn't build:"; grep -E -A8 'error' make.log | head -40; exit 1; }
cp -a lib/.libs/libfuse.so.2* "$sys/usr/lib/"

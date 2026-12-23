# libcap: its own Makefiles. BUILD_CC is the build machine's (it makes a small table while building).
for d in libcap progs; do
  tgt=all; [ "$d" = progs ] && tgt="setcap getcap getpcaps"
  # shellcheck disable=SC2086
  make -s -C $d $tgt CC="$out/bin/hearth-gcc" BUILD_CC=gcc AR="$T-ar" RANLIB="$T-ranlib" OBJCOPY="$T-objcopy" prefix=/usr lib=lib GOLANG=no PAM_CAP=no USE_GPERF=no DYNAMIC=yes LIBCAPLINKFLAGS=
done
make -s -C libcap install DESTDIR="$sys" CC="$out/bin/hearth-gcc" BUILD_CC=gcc AR="$T-ar" RANLIB="$T-ranlib" OBJCOPY="$T-objcopy" prefix=/usr lib=lib GOLANG=no PAM_CAP=no USE_GPERF=no RAISE_SETFCAP=no
install -m755 progs/setcap progs/getcap progs/getpcaps "$sys/usr/bin/"
test -e "$sys/usr/lib/libcap.so"

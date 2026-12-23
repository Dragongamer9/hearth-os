# ncurses, wide characters only (libncursesw), answering to the old names too; its terminal descriptions are made with
# the build machine's tic.
if ! CC="$out/bin/hearth-gcc" CXX="$out/bin/hearth-g++" BUILD_CC=gcc ./configure --host="$T" --build=x86_64-pc-linux-gnu --prefix=/usr --with-shared --without-normal --without-debug --without-ada \
  --without-manpages --without-tests --without-cxx-binding --enable-widec --enable-pc-files --with-pkg-config-libdir=/usr/lib/pkgconfig --with-default-terminfo-dir=/usr/share/terminfo \
  --with-terminfo-dirs=/etc/terminfo:/usr/share/terminfo --disable-stripping --with-tic-path=/usr/bin/tic --with-infocmp-path=/usr/bin/infocmp > configure.log 2>&1; then
  echo "error: ncurses' configure failed:"; tail -30 configure.log; exit 1; fi
make -j"$jobs" > make.log 2>&1 || { echo "error: ncurses didn't build:"; grep -E -A8 'error:|Error [0-9]' make.log | head -40; exit 1; }
make install DESTDIR="$sys" > install.log 2>&1 || { echo "error: ncurses didn't install:"; tail -20 install.log; exit 1; }
for l in ncurses form panel menu; do
  printf 'INPUT(-l%sw)\n' "$l" > "$sys/usr/lib/lib$l.so"; ln -sf "${l}w.pc" "$sys/usr/lib/pkgconfig/$l.pc"
done
printf 'INPUT(-lncursesw)\n' > "$sys/usr/lib/libcurses.so"
printf 'INPUT(-lncursesw)\n' > "$sys/usr/lib/libtinfo.so"
[ -e "$sys/usr/include/curses.h" ] || { for h in "$sys"/usr/include/ncursesw/*.h; do ln -sf "ncursesw/$(basename "$h")" "$sys/usr/include/$(basename "$h")"; done; }

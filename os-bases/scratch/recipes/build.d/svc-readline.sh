# readline, linked to ncurses itself (so a program that uses it needn't know).
if ! CC="$out/bin/hearth-gcc" bash_cv_termcap_lib=libncursesw ./configure --host="$T" --prefix=/usr --disable-static --enable-shared --with-curses --disable-install-examples > configure.log 2>&1; then
  echo "error: readline's configure failed:"; tail -30 configure.log; exit 1; fi
make -j"$jobs" SHLIB_LIBS=-lncursesw > make.log 2>&1 || { echo "error: readline didn't build:"; grep -E -A8 'error:|Error [0-9]' make.log | head -40; exit 1; }
make install SHLIB_LIBS=-lncursesw DESTDIR="$sys" > install.log 2>&1 || { echo "error: readline didn't install:"; tail -20 install.log; exit 1; }
sed -i 's/^Requires.private:.*/Requires.private: ncursesw/' "$sys/usr/lib/pkgconfig/readline.pc"

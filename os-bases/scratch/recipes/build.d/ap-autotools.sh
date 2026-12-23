# An autotools project the way 50-apps wants it (run by cbase.sh in the unpacked source): shared libraries only, no
# libtool notes left behind (a .la names /usr/lib on the build machine, which breaks the next one), and what went wrong said.
rm -f "$sys"/usr/lib/*.la
# shellcheck disable=SC2086
if ! CC="$out/bin/hearth-gcc" CXX="$out/bin/hearth-g++" ./configure --host="$T" --prefix=/usr --sysconfdir=/etc --localstatedir=/var --libexecdir=/usr/libexec \
  --disable-static --enable-shared $args > configure.log 2>&1; then echo "error: $name's configure failed:"; tail -30 configure.log; exit 1; fi
if ! make -j"$jobs" > make.log 2>&1; then echo "error: $name didn't build:"; grep -E -A8 'error:|Error [0-9]|undefined reference' make.log | head -60; exit 1; fi
make install DESTDIR="$sys" > install.log 2>&1 || { echo "error: $name didn't install:"; tail -20 install.log; exit 1; }
rm -f "$sys"/usr/lib/*.la

# An autotools project of 59-more-programs: shared libraries only, its license kept, and what went wrong said. $args: its own switches.
. "$here/recipes/keep-license.sh"
rm -f "$sys"/usr/lib/*.la
# shellcheck disable=SC2086
if ! CC="$out/bin/hearth-gcc" CXX="$out/bin/hearth-g++" CC_FOR_BUILD=gcc ./configure --host="$T" --prefix=/usr --sysconfdir=/etc --localstatedir=/var --libexecdir=/usr/libexec \
  --disable-static --enable-shared $args > configure.log 2>&1; then echo "error: $name's configure failed:"; tail -30 configure.log; exit 1; fi
if ! make -j"$jobs" > make.log 2>&1; then echo "error: $name didn't build:"; grep -E -A8 'error:|Error [0-9]|undefined reference|cannot find' make.log | head -60; exit 1; fi
make install DESTDIR="$sys" > install.log 2>&1 || { echo "error: $name didn't install:"; tail -20 install.log; exit 1; }
rm -f "$sys"/usr/lib/*.la

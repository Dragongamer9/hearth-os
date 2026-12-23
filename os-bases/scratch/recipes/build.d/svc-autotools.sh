# An autotools project the way 20-services wants it (run by cbase.sh in the unpacked source): shared libraries only, no
# libtool notes left behind (a .la names /usr/lib on the build machine), and what went wrong said. $args: its own switches.
rm -f "$sys"/usr/lib/*.la
if [ ! -x configure ]; then
  if ! { [ -x autogen.sh ] && NOCONFIGURE=1 ./autogen.sh || autoreconf -fi; } > autogen.log 2>&1; then echo "error: $name's autogen failed:"; tail -20 autogen.log; exit 1; fi
fi
# shellcheck disable=SC2086
if ! CC="$out/bin/hearth-gcc" CXX="$out/bin/hearth-g++" CC_FOR_BUILD=gcc ./configure --host="$T" --prefix=/usr --sysconfdir=/etc --localstatedir=/var --libexecdir=/usr/libexec \
  --disable-static --enable-shared $args > configure.log 2>&1; then echo "error: $name's configure failed:"; tail -30 configure.log; exit 1; fi
if ! make -j"$jobs" > make.log 2>&1; then echo "error: $name didn't build:"; grep -E -A8 'error:|Error [0-9]|undefined reference|cannot find' make.log | head -60; exit 1; fi
make install DESTDIR="$sys" > install.log 2>&1 || { echo "error: $name didn't install:"; tail -20 install.log; exit 1; }
# BlueZ's pretend Bluetooth cards (btvirt) aren't installed by it: kept apart, for the build machine's check only.
if [ -x emulator/btvirt ]; then mkdir -p "$sys/usr/lib/hearth-test"; "$T-strip" -o "$sys/usr/lib/hearth-test/btvirt" emulator/btvirt; fi
rm -f "$sys"/usr/lib/*.la

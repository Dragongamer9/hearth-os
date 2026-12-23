# X11's own libraries (and other autotools ones that find each other through pkg-config): shared only, and without
# libtool's .la files, which name the build machine's /usr/lib. Run by cbase.sh in the unpacked source.
rm -f "$sys"/usr/lib/*.la
x11_make=()
if [ "$name" = libxcb ]; then
  # xcb-proto's descriptions and its Python part, from Hearth's own folder (configure asks pkg-config for them, which
  # answers with a path on the build machine).
  x11_py="$(find "$sys/usr" -type d -name xcbgen | head -1)"
  [ -n "$x11_py" ] || { echo "error: xcb-proto's xcbgen isn't in $sys/usr"; exit 1; }
  x11_make=(XCBPROTO_XCBINCLUDEDIR="$sys/usr/share/xcb" XCBPROTO_XCBPYTHONDIR="$(dirname "$x11_py")")
fi
# shellcheck disable=SC2086
if ! CC="$out/bin/hearth-gcc" CXX="$out/bin/hearth-g++" ./configure --host=$T --prefix=/usr --sysconfdir=/etc --localstatedir=/var \
    --disable-static --enable-shared $args > configure.log 2>&1; then
  echo "error: $name's configure failed:"; tail -25 configure.log; exit 1
fi
if ! make -j"$jobs" "${x11_make[@]}" > make.log 2>&1; then
  echo "error: $name didn't build:"; grep -E -B2 -A8 'error:|\*\*\*' make.log | head -60; exit 1
fi
make install DESTDIR="$sys" "${x11_make[@]}" > install.log 2>&1 || { echo "error: $name didn't install:"; tail -20 install.log; exit 1; }
rm -f "$sys"/usr/lib/*.la

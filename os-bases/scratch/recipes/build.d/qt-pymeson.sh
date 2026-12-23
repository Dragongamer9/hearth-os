# A Python module built with Meson, told to use Hearth's Python (qt-python.sh).
if ! env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR meson setup build --cross-file "$cross" --prefix=/usr --libdir=lib --buildtype=release -Dpython="$out/bin/hearth-python3" \
  -Dc_args="-I$sys/usr/include/python3.13 -I$sys/usr/include" $args > setup.log 2>&1 </dev/null; then
  echo "error: $name's setup failed:"; tail -25 setup.log; tail -30 build/meson-logs/meson-log.txt; exit 1
fi
ninja -C build > ninja.log 2>&1 </dev/null || { echo "error: $name didn't build:"; grep -E -A8 'error:|FAILED:' ninja.log | head -50; exit 1; }
DESTDIR="$sys" ninja -C build install > install.log 2>&1 </dev/null || { echo "error: $name didn't install:"; tail -20 install.log; exit 1; }
grep -E 'Installing .*\.so' install.log | head -3

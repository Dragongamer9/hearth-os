# Meson, for a project that runs what it has just built while it builds (libfprint lists its readers for udev): with Hearth's own
# loader and libraries, which work on the build machine (the same version of the C library).
printf '#!/bin/sh\nexec "%s/usr/lib/ld-linux-x86-64.so.2" --library-path "%s/usr/lib" "$@"\n' "$sys" "$sys" > "$out/bin/hearth-run"; chmod +x "$out/bin/hearth-run"
printf "[binaries]\nexe_wrapper = '%s/bin/hearth-run'\n[properties]\nneeds_exe_wrapper = true\n" "$out" > "$out/meson-run.ini"
# shellcheck disable=SC2086
if ! env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR meson setup build --cross-file "$cross" --cross-file "$out/meson-run.ini" --prefix=/usr --libdir=lib --buildtype=release $args > meson-setup.log 2>&1 </dev/null; then
  echo "error: $name's meson setup failed:"; tail -8 meson-setup.log; tail -25 build/meson-logs/meson-log.txt 2>/dev/null; exit 1
fi
env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR ninja -C build > ninja.log 2>&1 </dev/null || { echo "error: $name didn't build:"; grep -E -A8 'error:|FAILED:' ninja.log | cut -c1-400 | head -60; exit 1; }
DESTDIR="$sys" ninja -C build install > install.log 2>&1 </dev/null || { echo "error: $name didn't install:"; tail -20 install.log; exit 1; }

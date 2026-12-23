# GLib's descriptions for Python (GLib, GObject, Gio .typelib). Making them runs GLib, so GLib is built here for this machine (with its
# g-ir-scanner) and only these data files are kept: the same source, version and processor as Hearth's GLib, so the same layout.
env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR meson setup build --prefix=/usr --libdir=lib --buildtype=release -Dintrospection=enabled -Dtests=false -Dnls=disabled -Dselinux=disabled -Dlibmount=disabled \
  -Dman-pages=disabled -Dsysprof=disabled -Ddocumentation=false > setup.log 2>&1 </dev/null || { echo "error: GLib's setup for this machine failed:"; tail -25 setup.log; exit 1; }
env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR ninja -C build > ninja.log 2>&1 </dev/null || { echo "error: GLib for this machine didn't build:"; grep -E -A8 'error|FAILED:' ninja.log | head -50; exit 1; }
mkdir -p "$sys/usr/lib/girepository-1.0"
find build -name '*.typelib' -exec cp {} "$sys/usr/lib/girepository-1.0/" \;
ls "$sys/usr/lib/girepository-1.0"; test -f "$sys/usr/lib/girepository-1.0/Gio-2.0.typelib"

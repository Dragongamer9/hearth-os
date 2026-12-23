# librsvg (SVG pictures for Firebox and GTK programs): C on top, Rust inside, so cargo is told Hearth's compiler. 2.58 is the last
# series that builds without cargo-c.
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$out/bin/hearth-gcc" PKG_CONFIG_ALLOW_CROSS=1
if ! CC="$out/bin/hearth-gcc" ./configure --host=$T --prefix=/usr --disable-static --enable-shared --disable-introspection --disable-vala --disable-gtk-doc \
  --enable-pixbuf-loader gdk_pixbuf_moduledir=/usr/lib/gdk-pixbuf-2.0/2.10.0/loaders gdk_pixbuf_binarydir=/usr/lib/gdk-pixbuf-2.0/2.10.0 GDK_PIXBUF_QUERYLOADERS=/bin/true RUST_TARGET=x86_64-unknown-linux-gnu $args > setup.log 2>&1 </dev/null; then
  echo "error: librsvg's setup failed:"; tail -25 setup.log; exit 1
fi
if ! make -j"$jobs" > make.log 2>&1 </dev/null; then echo "error: librsvg didn't build:"; grep -E -A8 'error|undefined' make.log | head -60; tail -10 make.log; exit 1; fi
make -s install DESTDIR="$sys" > install.log 2>&1 </dev/null || { echo "error: librsvg didn't install:"; tail -20 install.log; exit 1; }
unset CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER PKG_CONFIG_ALLOW_CROSS

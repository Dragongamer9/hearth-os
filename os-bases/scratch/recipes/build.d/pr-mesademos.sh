# Two of Mesa's demos: which OpenGL a program gets, in a Wayland window (eglinfo) and an X11 one (glxinfo). The rest isn't kept.
# (Their license is in each file, not one of its own.)
mkdir -p "$sys/usr/share/licenses/$name"; for f in src/egl/opengl/eglinfo.c src/xdemos/glxinfo.c; do sed -n '1,/\*\//p' $f; done > "$sys/usr/share/licenses/$name/LICENSE"; grep -qi 'permission is hereby granted' "$sys/usr/share/licenses/$name/LICENSE" || { echo "error: $name's license isn't where it was"; exit 1; }
if ! env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR meson setup build --cross-file "$cross" --prefix=/usr --libdir=lib --buildtype=release -Dgles1=disabled -Dgles2=disabled -Dglut=disabled -Dosmesa=disabled -Dlibdrm=disabled -Dvulkan=disabled -Dwayland=enabled -Dx11=enabled > meson-setup.log 2>&1 </dev/null; then
  echo "error: $name's meson setup failed:"; tail -5 meson-setup.log; tail -25 build/meson-logs/meson-log.txt; exit 1; fi
env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR ninja -C build src/egl/opengl/eglinfo src/xdemos/glxinfo > ninja.log 2>&1 </dev/null || { echo "error: $name didn't build:"; grep -E -A8 'error:|FAILED:|unknown target' ninja.log | cut -c1-400 | head -40; exit 1; }
install -Dm755 build/src/egl/opengl/eglinfo "$sys/usr/bin/eglinfo"; install -Dm755 build/src/xdemos/glxinfo "$sys/usr/bin/glxinfo"

# WebKitGTK 4.1 (GTK 3, libsoup 3), what Tauri's windows are: only what Hearth's apps use. Hours on a build machine, so
# scratch-apps.yml builds it in a job of its own with ccache, and BUILT brings it to every other run.
launch=(); command -v ccache >/dev/null && launch=(-DCMAKE_C_COMPILER_LAUNCHER=ccache -DCMAKE_CXX_COMPILER_LAUNCHER=ccache)
if ! env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR PKG_CONFIG_LIBDIR="$PKG_CONFIG_LIBDIR" PKG_CONFIG_SYSROOT_DIR="$PKG_CONFIG_SYSROOT_DIR" \
  cmake -S . -B build -G Ninja -DCMAKE_TOOLCHAIN_FILE="$cmtc" "${launch[@]}" -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr -DCMAKE_INSTALL_LIBDIR=lib -DCMAKE_INSTALL_LIBEXECDIR=libexec \
  -DCMAKE_C_FLAGS_RELEASE="-O2 -DNDEBUG" -DCMAKE_CXX_FLAGS_RELEASE="-O2 -DNDEBUG" -DCMAKE_SKIP_RPATH=ON -DPORT=GTK -DUSE_GTK4=OFF -DENABLE_X11_TARGET=ON -DENABLE_WAYLAND_TARGET=ON \
  -DENABLE_INTROSPECTION=OFF -DENABLE_DOCUMENTATION=OFF -DENABLE_BUBBLEWRAP_SANDBOX=OFF -DENABLE_JOURNALD_LOG=OFF -DENABLE_GAMEPAD=OFF -DENABLE_SPELLCHECK=OFF -DENABLE_MINIBROWSER=OFF \
  -DENABLE_WEBDRIVER=OFF -DENABLE_SPEECH_SYNTHESIS=OFF -DENABLE_PDFJS=ON -DUSE_LIBHYPHEN=OFF -DUSE_WOFF2=OFF -DUSE_AVIF=OFF -DUSE_JPEGXL=OFF -DUSE_LCMS=OFF -DUSE_LIBBACKTRACE=OFF \
  -DUSE_LIBSECRET=OFF -DUSE_SYSTEM_SYSPROF_CAPTURE=OFF -DUSE_GSTREAMER_TRANSCODER=ON -DUSE_LIBDRM=ON -DUSE_GBM=ON -DUSE_SYSTEM_UNIFDEF=OFF > cmake-setup.log 2>&1; then
  echo "error: WebKitGTK's cmake setup failed:"; grep -B2 -A12 -iE 'CMake Error|not found|missing' cmake-setup.log | head -80; exit 1
fi
timeout "${WEBKIT_TIME:-300m}" ninja -C build > ninja.log 2>&1 || { echo "error: WebKitGTK didn't build (or ran out of time: $(tail -1 ninja.log | cut -c1-200)):"; grep -E -A12 'error:|FAILED:|ld returned' ninja.log | cut -c1-600 | head -80; exit 1; }
DESTDIR="$sys" ninja -C build install > /dev/null
"$T-strip" --strip-unneeded "$sys"/usr/lib/libwebkit2gtk-4.1.so.*.*.* "$sys"/usr/lib/libjavascriptcoregtk-4.1.so.*.*.* 2>/dev/null || true

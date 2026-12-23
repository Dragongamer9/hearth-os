# A Qt module (qtbase first), run in its unpacked source by cbase.sh. Built twice: once for this build machine
# ($out/host/qt: moc, rcc, qsb, qmlcachegen and the other tools a build for Hearth runs; nothing of it goes into Hearth), then for
# Hearth into $sys. The recipe line's arguments are for Hearth's own build. Changing this file builds all of Qt again.
qthost="$out/host/qt"
qtsay() { # what, log: why it stopped
  echo "error: $1:"; { grep -E -A10 'error:|CMake Error|FAILED:|undefined reference' "$2" | grep -vE '^/.*(hearth-g|/c\+\+|/cc )' || true; } | head -70; tail -15 "$2"; exit 1
}
if [ ! -f "$qthost/.built-$name-$version" ]; then
  case "$name" in
    qtbase) hostargs="-DCMAKE_INSTALL_PREFIX=$qthost -DFEATURE_widgets=OFF -DFEATURE_sql=OFF -DFEATURE_printsupport=OFF -DFEATURE_testlib=OFF -DFEATURE_xcb=OFF -DFEATURE_xlib=OFF -DFEATURE_icu=OFF -DFEATURE_glib=OFF -DFEATURE_fontconfig=OFF -DFEATURE_openssl=OFF -DFEATURE_vulkan=OFF -DFEATURE_eglfs=OFF -DFEATURE_linuxfb=OFF -DFEATURE_vnc=OFF -DFEATURE_zstd=OFF -DFEATURE_dbus_linked=OFF -DFEATURE_system_zlib=OFF -DFEATURE_system_pcre2=OFF -DFEATURE_system_png=OFF -DFEATURE_system_jpeg=OFF -DFEATURE_system_freetype=OFF -DFEATURE_system_harfbuzz=OFF -DINPUT_opengl=no" ;;
    qtdeclarative) hostargs="-DCMAKE_PREFIX_PATH=$qthost -DFEATURE_quickcontrols2_material=OFF -DFEATURE_quickcontrols2_universal=OFF -DFEATURE_quickcontrols2_imagine=OFF -DFEATURE_quickcontrols2_fusion=OFF -DFEATURE_quickcontrols2_fluentwinui3=OFF" ;;
    *) hostargs="-DCMAKE_PREFIX_PATH=$qthost" ;;
  esac
  echo "$name for this machine (its tools)"
  # shellcheck disable=SC2086
  env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR cmake -S . -B build-host -G Ninja -DCMAKE_BUILD_TYPE=Release -DQT_BUILD_EXAMPLES=OFF -DQT_BUILD_TESTS=OFF $hostargs > host-setup.log 2>&1 </dev/null || qtsay "$name's setup for this machine failed" host-setup.log
  env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR ninja -C build-host > host.log 2>&1 </dev/null || qtsay "$name didn't build for this machine" host.log
  ninja -C build-host install > host-install.log 2>&1 </dev/null || qtsay "$name didn't install for this machine" host-install.log
  rm -rf build-host; touch "$qthost/.built-$name-$version"
fi
echo "$name for Hearth"
# Hearth's GCC doesn't know that glibc keeps the stack guard in thread storage; without these, -fstack-protector doesn't link.
ssp="-mstack-protector-guard=tls -mstack-protector-guard-reg=fs -mstack-protector-guard-offset=40"
# Where Qt goes: libraries in /usr/lib, everything else of it (tools, plug-ins, QML modules) under /usr/lib/qt6.
[ "$name" = qtbase ] && args="-DINSTALL_LIBDIR=lib -DINSTALL_BINDIR=lib/qt6/bin -DINSTALL_LIBEXECDIR=lib/qt6/libexec -DINSTALL_ARCHDATADIR=lib/qt6 -DINSTALL_DATADIR=share/qt6 -DINSTALL_INCLUDEDIR=include/qt6 $args"
# shellcheck disable=SC2086
cmake -S . -B build -G Ninja -DCMAKE_TOOLCHAIN_FILE="$cmtc" -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr -DQT_BUILD_INTERNALS_NO_FORCE_SET_INSTALL_PREFIX=ON \
  -DQT_HOST_PATH="$qthost" -DCMAKE_PREFIX_PATH="$sys/usr" -DQT_BUILD_EXAMPLES=OFF -DQT_BUILD_TESTS=OFF -DCMAKE_C_FLAGS="$ssp" -DCMAKE_CXX_FLAGS="$ssp" $args > setup.log 2>&1 </dev/null || qtsay "$name's setup for Hearth failed" setup.log
sed -n '/^Configure summary/,/^Where/p' setup.log | head -150
ninja -C build > ninja.log 2>&1 </dev/null || qtsay "$name didn't build for Hearth" ninja.log
DESTDIR="$sys" ninja -C build install > install.log 2>&1 </dev/null || qtsay "$name didn't install" install.log
rm -rf build

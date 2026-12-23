# Quickshell, with Hearth OS on Debian's options (os-bases/peppermint/builder.sh). No X11: Mantel is a Wayland desktop.
# Hearth's GCC doesn't know that glibc keeps the stack guard in thread storage; without these, -fstack-protector doesn't link.
ssp="-mstack-protector-guard=tls -mstack-protector-guard-reg=fs -mstack-protector-guard-offset=40"
if ! cmake -S . -B build -G Ninja -DCMAKE_TOOLCHAIN_FILE="$cmtc" -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr -DCMAKE_INSTALL_LIBDIR=lib -DCMAKE_PREFIX_PATH="$sys/usr" -DQT_HOST_PATH="$out/host/qt" \
  -DDISTRIBUTOR="Hearth from scratch" -DCRASH_HANDLER=OFF -DHYPRLAND=OFF -DI3=OFF -DX11=OFF -DINSTALL_QML_PREFIX=lib/qt6/qml -DCMAKE_C_FLAGS="$ssp" -DCMAKE_CXX_FLAGS="$ssp" $args > setup.log 2>&1 </dev/null; then
  echo "error: Quickshell's setup failed:"; grep -A12 'CMake Error' setup.log | head -40; tail -10 setup.log; exit 1
fi
ninja -C build > ninja.log 2>&1 </dev/null || { echo "error: Quickshell didn't build:"; grep -E -A10 'error:|FAILED:|undefined reference' ninja.log | grep -v '^/.*hearth-g' | head -60; exit 1; }
DESTDIR="$sys" ninja -C build install > install.log 2>&1 </dev/null || { echo "error: Quickshell didn't install:"; tail -20 install.log; exit 1; }
ln -sf quickshell "$sys/usr/bin/qs"
"$T-readelf" -d "$sys/usr/bin/quickshell" | sed -n 's/.*Shared library: \[\(.*\)\]/\1/p' | tr '\n' ' '

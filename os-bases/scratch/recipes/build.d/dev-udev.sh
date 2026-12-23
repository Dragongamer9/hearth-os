# (Built with the compiler that knows glibc's stack guard: no libssp.)
# systemd's udev and nothing else of systemd (LGPL-2.1-or-later, parts GPL-2.0-or-later; its credits kept): udevadm (which is also udevd),
# libudev, the helpers, the rules and the hardware database, picked out of its build the way Linux From Scratch does.
# Left out on purpose: loading drivers (hearth-devices does it: 80-drivers.rules) and anything that asks systemd itself.
rm -f "$sys"/usr/lib/libudev.a "$sys"/usr/lib/libudev.so* "$sys"/usr/lib/pkgconfig/libudev.pc "$sys"/usr/include/libudev.h
sed -i '/systemd-sysctl/s/^/#/' rules.d/99-systemd.rules.in
sed -i 's/GROUP="sgx", //' rules.d/50-udev-default.rules.in
# libmount and libcrypt are for other parts of systemd.
sed -i "s/libcrypt = cc.find_library('crypt')/libcrypt = cc.find_library('crypt', required : false)/" meson.build
if ! env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR meson setup build --cross-file "$cross" --prefix=/usr --libdir=lib --sbindir=bin --buildtype=release --auto-features=disabled \
    -Dmode=release -Dacl=enabled -Dblkid=enabled -Dkmod=disabled -Dhwdb=true -Dlink-udev-shared=false -Dlogind=false -Dvconsole=false -Dman=disabled -Dtests=false -Dgshadow=false -Dldconfig=false \
    -Ddev-kvm-mode=0660 -Dgroup-render-mode=0660 -Ddefault-user-shell=/bin/sh -Dsysvinit-path= -Dsysvrcnd-path= $args > meson-setup.log 2>&1; then
  echo "error: udev's meson setup failed:"; tail -30 meson-setup.log; exit 1
fi
helpers="ata_id cdrom_id dmi_memory_id fido_id iocost mtd_probe scsi_id v4l_id"
want=""; for h in $helpers; do ninja -C build -t query "$h" >/dev/null 2>&1 && want="$want $h"; done
data="$(ninja -C build -t targets all | sed 's/: .*//' | grep -E '^(rules\.d/[^/]*\.rules|hwdb\.d/[^/]*\.hwdb|src/libudev/libudev\.pc|src/udev/udev\.pc)$' || true)"
libudev="$(ninja -C build -t targets all | sed 's/: .*//' | grep -E '^libudev\.so\.[0-9.]+$' | sort | tail -1)"
# shellcheck disable=SC2086
if ! env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR ninja -C build udevadm systemd-hwdb "$libudev" $want $data > ninja.log 2>&1; then
  echo "error: udev didn't build:"; grep -E -A8 'error:|FAILED:' ninja.log | head -60; exit 1
fi
install -d "$sys"/usr/bin "$sys"/usr/lib/udev/{rules.d,hwdb.d,network} "$sys"/usr/lib/pkgconfig "$sys"/usr/share/pkgconfig "$sys"/usr/include "$sys"/etc/udev/{rules.d,hwdb.d}
install -m755 build/udevadm build/systemd-hwdb "$sys/usr/bin/"
ln -sfn udevadm "$sys/usr/bin/udevd"
install -m755 "build/$libudev" "$sys/usr/lib/"
ln -sfn "$libudev" "$sys/usr/lib/libudev.so.1"; ln -sfn libudev.so.1 "$sys/usr/lib/libudev.so"
install -m644 src/libudev/libudev.h "$sys/usr/include/"
install -m644 build/src/libudev/libudev.pc "$sys/usr/lib/pkgconfig/"
install -m644 build/src/udev/udev.pc "$sys/usr/share/pkgconfig/"
install -m644 src/udev/udev.conf "$sys/etc/udev/"
for f in rules.d/*.rules build/rules.d/*.rules; do [ -f "$f" ] && install -m644 "$f" "$sys/usr/lib/udev/rules.d/"; done
rm -f "$sys"/usr/lib/udev/rules.d/{80-drivers,90-vconsole,90-iocost,99-systemd}.rules
for f in hwdb.d/*.hwdb build/hwdb.d/*.hwdb; do [ -f "$f" ] && install -m644 "$f" "$sys/usr/lib/udev/hwdb.d/"; done
for h in $want; do [ -f "build/$h" ] && install -m755 "build/$h" "$sys/usr/lib/udev/"; done
install -m644 network/99-default.link "$sys/usr/lib/udev/network/" 2>/dev/null || true
echo "::notice title=udev::$(ls "$sys/usr/lib/udev/rules.d" | wc -l) rules, $(ls "$sys/usr/lib/udev/hwdb.d" | wc -l) hardware lists, helpers:$want, needs $($T-readelf -d build/udevadm | sed -n 's/.*library: \[\(.*\)\]/\1/p' | tr '\n' ' ')"

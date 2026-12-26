# Only the programs (e2fsck, mke2fs, resize2fs, tune2fs, e4defrag), with e2fsprogs' own small libraries inside them: its libuuid and
# libblkid aren't put in the sysroot, where another recipe's would clash.
# The download is also checked against kernel.org's own published list.
want="$(curl -fsSL "$(dirname "$url")/sha256sums.asc" | awk -v f="$(basename "$url")" '$2==f{print $1}')"
got="$(sha256sum "$src"/*-"$(basename "$url")" | cut -d' ' -f1)"
[ -n "$want" ] && [ "$want" = "$got" ] || { echo "error: e2fsprogs isn't what kernel.org lists ($got, listed: $want)"; exit 1; }
CC="$out/bin/hearth-gcc" BUILD_CC=gcc ./configure --host=$T --prefix=/usr --sbindir=/usr/bin --disable-nls --disable-elf-shlibs --enable-libuuid --enable-libblkid \
  --disable-uuidd --disable-fsck --disable-imager --disable-debugfs --disable-e2initrd-helper --without-crond-dir --without-systemd-unit-dir --without-udev-rules-dir >/dev/null
make -s -j"$jobs" libs >/dev/null && make -s -j"$jobs" -C e2fsck >/dev/null && make -s -j"$jobs" -C misc mke2fs tune2fs e4defrag mke2fs.conf >/dev/null && make -s -j"$jobs" -C resize resize2fs >/dev/null
for p in e2fsck/e2fsck misc/mke2fs misc/tune2fs misc/e4defrag resize/resize2fs; do "$T-strip" "$p" && install -Dm755 "$p" "$sys/usr/libexec/hearth-disk/$(basename $p)"; done
install -Dm644 misc/mke2fs.conf "$sys/usr/libexec/hearth-disk/mke2fs.conf"

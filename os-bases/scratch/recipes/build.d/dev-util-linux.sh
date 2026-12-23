# util-linux: the disks' libraries (libblkid, libmount, libuuid, libfdisk, libsmartcols) and tools (mount, lsblk, blkid, sfdisk,
# fstrim, swapon, rfkill, hwclock...). Signing in (login, su) is the session's, with PAM.
find "$sys/usr/lib" -maxdepth 1 -name '*.la' -delete
# (RESOLVE_NO_SYMLINKS is in linux/openat2.h, which hook_idmap.c forgets to read; the same value.)
if ! CC="$out/bin/hearth-gcc" CXX="$out/bin/hearth-g++" CPPFLAGS="-DRESOLVE_NO_SYMLINKS=0x04" scanf_cv_type_modifier=ms ./configure --host=$T --prefix=/usr --bindir=/usr/bin --sbindir=/usr/bin --libdir=/usr/lib \
    --runstatedir=/run --localstatedir=/var --sysconfdir=/etc --disable-static --enable-shared --disable-nls --without-python --disable-pylibmount --without-ncurses --without-ncursesw --without-tinfo \
    --without-readline --without-systemd --without-systemdsystemunitdir --without-udev --without-cap-ng --without-selinux --without-audit --without-econf --without-cryptsetup --without-libmagic --without-user \
    --disable-login --disable-su --disable-runuser --disable-chfn-chsh --disable-sulogin --disable-setpriv --disable-nologin --disable-newgrp --disable-vipw --disable-liblastlog2 --disable-pam-lastlog2 --disable-lsfd \
    --disable-makeinstall-chown --disable-makeinstall-setuid --disable-asciidoc --disable-poman --disable-bash-completion --disable-minix --disable-cramfs --disable-bfs > configure.log 2>&1; then
  echo "error: $name's configure failed:"; tail -30 configure.log; exit 1
fi
make -s -j"$jobs" > make.log 2>&1 || { echo "error: $name didn't build:"; grep -B2 -A8 -E 'error|Error' make.log | head -60; exit 1; }
make -s install DESTDIR="$sys" >/dev/null 2>&1
find "$sys/usr/lib" -maxdepth 1 -name '*.la' -delete
test -e "$sys/usr/lib/libblkid.so" && test -e "$sys/usr/lib/libmount.so" && test -x "$sys/usr/bin/sfdisk"

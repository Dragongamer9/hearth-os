# shadow: useradd, usermod, passwd, chpasswd and the rest, which Hearth's Settings call to change accounts; through PAM.
rm -f "$sys"/usr/lib/*.la
if ! CC="$out/bin/hearth-gcc" ./configure --host=$T --prefix=/usr --bindir=/usr/bin --sbindir=/usr/bin --sysconfdir=/etc --disable-static --enable-shared --disable-nls --disable-man \
    --with-libpam --with-yescrypt --with-bcrypt --with-group-name-max-length=32 --without-selinux --without-audit --without-libbsd --without-nscd --without-sssd --without-su --without-acl --without-attr \
    --without-btrfs --without-tcb --disable-logind --disable-account-tools-setuid --enable-subordinate-ids > configure.log 2>&1; then
  echo "error: $name's configure failed:"; tail -30 configure.log; exit 1
fi
make -j"$jobs" > make.log 2>&1 || { echo "error: $name didn't build:"; grep -E -A8 'error:|Error [0-9]|undefined reference' make.log | head -60; exit 1; }
make install DESTDIR="$sys" > install.log 2>&1 || { echo "error: $name didn't install:"; tail -20 install.log; exit 1; }
rm -f "$sys"/usr/lib/*.la
test -x "$sys/usr/sbin/useradd" && test -x "$sys/usr/sbin/chpasswd" || { echo "error: $name: useradd or chpasswd wasn't made"; exit 1; }

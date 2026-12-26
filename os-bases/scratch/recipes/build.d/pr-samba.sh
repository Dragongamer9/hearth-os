# Samba, file sharing only: sharing this PC's folders and opening another's (libsmbclient). No domain server, no printers, no
# Python. Hearth's glibc is the build machine's version, so the small programs it makes for itself run here, and it isn't told
# it's a cross build. Its own libraries stay in a folder of their own.
if ! CC="$out/bin/hearth-gcc" CXX="$out/bin/hearth-g++" AR="$T-ar" RANLIB="$T-ranlib" PYTHONHASHSEED=1 WAF_MAKE=1 ./configure --enable-fhs --prefix=/usr --sysconfdir=/etc --localstatedir=/var --libexecdir=/usr/libexec \
    --libdir=/usr/lib --with-modulesdir=/usr/lib/samba --with-privatelibdir=/usr/lib/samba --with-configdir=/etc/samba --with-statedir=/var/lib/samba --with-privatedir=/var/lib/samba/private \
    --with-lockdir=/run/samba --with-piddir=/run/samba --with-sockets-dir=/run/samba --with-cachedir=/var/cache/samba --with-logfilebase=/var/log/samba \
    --disable-python --without-ad-dc --without-ads --without-ldap --without-winbind --without-pam --without-libarchive --without-systemd --without-ldb-lmdb --without-gettext \
    --without-quotas --without-utmp --without-automount --without-fam --without-dmapi --without-regedit --without-winexe --without-gpgme --without-lttng \
    --disable-avahi --disable-cups --disable-iprint --disable-glusterfs --disable-cephfs --disable-spotlight --disable-wsp --disable-rpath-install --with-acl-support --with-json \
    --bundled-libraries=ALL --with-static-modules='!auth_winbind,!vfs_snapper' > configure.log 2>&1 </dev/null; then
  echo "error: $name's configure failed:"; tail -8 configure.log; tail -40 bin/config.log | cut -c1-300; exit 1
fi
if ! make -j"$jobs" > make.log 2>&1 </dev/null; then echo "error: $name didn't build:"; grep -E -B1 -A8 'error:|Error [0-9]|undefined reference|not found|Traceback' make.log | cut -c1-400 | head -70; tail -20 make.log | cut -c1-400; exit 1; fi
make install DESTDIR="$sys" > install.log 2>&1 </dev/null || { echo "error: $name didn't install:"; tail -20 install.log; exit 1; }
test -x "$sys/usr/sbin/smbd" && test -e "$sys/usr/lib/libsmbclient.so" && ls "$sys/usr/lib/samba" | tr '\n' ' '

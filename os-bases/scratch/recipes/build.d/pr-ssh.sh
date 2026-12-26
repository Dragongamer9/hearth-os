# (its look at OpenSSL would compare Hearth's headers with this machine's library)
# OpenSSH's own side only: signing in to other computers, their files, keys. No server is built, so nobody can sign in to this PC with it.
. "$here/recipes/keep-license.sh"
if ! CC="$out/bin/hearth-gcc" AR="$T-ar" ./configure --host="$T" --prefix=/usr --sysconfdir=/etc/ssh --libexecdir=/usr/libexec/ssh --with-privsep-path=/run/sshd --disable-strip --without-pam --without-openssl-header-check --with-default-path=/usr/local/bin:/usr/bin:/bin \
  > configure.log 2>&1; then echo "error: $name's configure failed:"; tail -30 configure.log; exit 1; fi
p="ssh scp sftp ssh-add ssh-agent ssh-keygen ssh-keyscan"
# shellcheck disable=SC2086
if ! make -j"$jobs" $p > make.log 2>&1; then echo "error: $name didn't build:"; grep -E -A8 'error:|Error [0-9]|undefined reference|cannot find' make.log | head -60; exit 1; fi
# shellcheck disable=SC2086
install -Dm755 -t "$sys/usr/bin" $p; install -m755 contrib/ssh-copy-id "$sys/usr/bin/ssh-copy-id"; install -Dm644 ssh_config "$sys/etc/ssh/ssh_config"

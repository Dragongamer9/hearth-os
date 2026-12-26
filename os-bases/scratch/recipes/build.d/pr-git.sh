# git, without what's written in Perl, Python and Tcl (git gui, git svn, sending patches by mail).
gitmake() {
  make -j"$jobs" CC="$out/bin/hearth-gcc" AR="$T-ar" HOST_CPU=x86_64 prefix=/usr gitexecdir=/usr/libexec/git-core sysconfdir=/etc SHELL_PATH=/bin/sh NO_PERL=1 NO_PYTHON=1 NO_TCLTK=1 NO_GETTEXT=1 \
    NO_INSTALL_HARDLINKS=1 INSTALL_SYMLINKS=1 USE_LIBPCRE2=1 CURL_CONFIG=true CURL_CFLAGS= CURL_LDFLAGS=-lcurl NO_REGEX= CFLAGS="-O2" "$@" </dev/null
}
gitmake all > make.log 2>&1 || { echo "error: $name didn't build:"; grep -E -A8 'error:|Error [0-9]|undefined reference|cannot find' make.log | head -60; exit 1; }
gitmake install DESTDIR="$sys" > install.log 2>&1 || { echo "error: $name didn't install:"; tail -20 install.log; exit 1; }
test -x "$sys/usr/bin/git" && test -x "$sys/usr/libexec/git-core/git-remote-http"
# Not kept: the big one for whole forests of projects, a server, and sending mail.
rm -f "$sys/usr/bin/scalar" "$sys/usr/bin/git-shell" "$sys/usr/bin/git-cvsserver" "$sys"/usr/libexec/git-core/git-{http-push,http-fetch,imap-send,daemon,http-backend,sh-i18n--envsubst,shell}

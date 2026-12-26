# git: what a person and Hearth's apps use of it (no Perl, no Tcl windows, no Python; one program, the rest are links to it).
g=(prefix=/usr gitexecdir=/usr/libexec/git-core sysconfdir=/etc CC="$out/bin/hearth-gcc" AR="$T-ar" CFLAGS="-O2" NO_PERL=1 NO_PYTHON=1 NO_TCLTK=1 NO_GETTEXT=1 NO_INSTALL_HARDLINKS=1 INSTALL_SYMLINKS=1
  CURL_CONFIG=true CURL_CFLAGS= CURL_LDFLAGS=-lcurl HAVE_SYSINFO=1)
make -s -j"$jobs" "${g[@]}" all > make.log 2>&1 && make -s "${g[@]}" DESTDIR="$sys" install >> make.log 2>&1 || { echo "error: $name didn't build:"; grep -B1 -A6 -E 'error|Error [0-9]' make.log | head -40; tail -8 make.log; exit 1; }
test -x "$sys/usr/bin/git" && test -x "$sys/usr/libexec/git-core/git-remote-https" || { echo "error: $name: no git, or it can't use https"; exit 1; }

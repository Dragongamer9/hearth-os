# NTFS's tools only (making, naming, checking): the kernel's own ntfs3 opens the drives. Its library goes inside each.
autoreconf -fi > autogen.log 2>&1 || { echo "error: ntfsprogs' autoreconf failed:"; tail -20 autogen.log; exit 1; }
if ! CC="$out/bin/hearth-gcc" ./configure --host="$T" --prefix=/usr --disable-shared --enable-static --disable-ntfs-3g --disable-plugins --disable-crypto --disable-ldconfig --without-hd --without-uuid > configure.log 2>&1; then
  echo "error: ntfsprogs' configure failed:"; tail -30 configure.log; exit 1; fi
make -j"$jobs" > make.log 2>&1 || { echo "error: ntfsprogs didn't build:"; grep -E -A8 'error:|Error [0-9]' make.log | head -40; exit 1; }
for p in mkntfs ntfslabel ntfsfix; do install -Dm755 "ntfsprogs/$p" "$sys/usr/sbin/$p"; done

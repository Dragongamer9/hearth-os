# Btrfs's tools: making, naming and checking. Converting from ext and the Python side are left out.
./autogen.sh > autogen.log 2>&1 || { echo "error: btrfs-progs' autogen failed:"; tail -20 autogen.log; exit 1; }
if ! CC="$out/bin/hearth-gcc" AR="$T-ar" RANLIB="$T-ranlib" ./configure --host="$T" --prefix=/usr --disable-documentation --disable-convert --disable-python --disable-zstd --disable-lzo --disable-libudev --disable-static --with-crypto=builtin > configure.log 2>&1; then
  echo "error: btrfs-progs' configure failed:"; tail -30 configure.log; exit 1; fi
make -j"$jobs" btrfs mkfs.btrfs > make.log 2>&1 || { echo "error: btrfs-progs didn't build:"; grep -E -A8 'error:|Error [0-9]' make.log | head -40; exit 1; }
install -Dm755 btrfs "$sys/usr/sbin/btrfs"; install -Dm755 mkfs.btrfs "$sys/usr/sbin/mkfs.btrfs"

make -j"$jobs" CC="$out/bin/hearth-gcc" PKG_CONFIG=pkg-config > make.log 2>&1 || { echo "error: iw didn't build:"; tail -30 make.log; exit 1; }
install -Dm755 iw "$sys/usr/sbin/iw"

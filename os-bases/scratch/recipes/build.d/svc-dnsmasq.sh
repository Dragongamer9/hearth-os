# dnsmasq: only for a hotspot (NetworkManager starts it to give the other devices addresses).
make -j"$jobs" CC="$out/bin/hearth-gcc" PREFIX=/usr COPTS="-DNO_TFTP -DNO_AUTH" > make.log 2>&1 || { echo "error: dnsmasq didn't build:"; tail -30 make.log; exit 1; }
install -Dm755 src/dnsmasq "$sys/usr/sbin/dnsmasq"

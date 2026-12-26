# xl2tpd: the program that speaks L2TP, its connection itself in the kernel. Only it: not its two helpers (one wants libpcap).
. "$here/recipes/keep-license.sh"
make -j"$jobs" xl2tpd CC="$out/bin/hearth-gcc" > make.log 2>&1 || { echo "error: xl2tpd didn't build:"; tail -30 make.log; exit 1; }
install -Dm755 xl2tpd "$sys/usr/sbin/xl2tpd"

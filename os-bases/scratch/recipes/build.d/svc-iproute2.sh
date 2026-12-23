# ip and ss (iproute2's own configure looks for libraries with pkg-config; traffic control and the rest are left out).
./configure --prefix=/usr > configure.log 2>&1 || true
sed -i '/^HAVE_\(SELINUX\|CAP\|ELF\|BERKELEY_DB\|TIRPC\|RPC\|LIBBSD\)/d; s/-DHAVE_\(SELINUX\|LIBCAP\|ELF\|TIRPC\|RPC\)//g' config.mk
make -j"$jobs" CC="$out/bin/hearth-gcc" AR="$T-ar" HOSTCC=gcc SUBDIRS="lib ip misc" SBINDIR=/usr/sbin CONFDIR=/usr/share/iproute2 > make.log 2>&1 || { echo "error: iproute2 didn't build:"; grep -E -A8 'error:|Error [0-9]|undefined' make.log | head -40; exit 1; }
install -Dm755 ip/ip "$sys/usr/sbin/ip"; install -Dm755 misc/ss "$sys/usr/sbin/ss"
mkdir -p "$sys/usr/share/iproute2"; cp -a etc/iproute2/. "$sys/usr/share/iproute2/"

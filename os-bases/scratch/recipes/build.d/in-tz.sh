# The time zones: data only, compiled with their own compiler (zic) on the build machine.
make -s -j"$jobs" zic >/dev/null
make -s ZIC=./zic TZDIR=/usr/share/zoneinfo DESTDIR="$sys" REDO=posix_only ZFLAGS="-b fat" install_data 2>/dev/null \
  || { mkdir -p "$sys/usr/share/zoneinfo" && ./zic -b fat -d "$sys/usr/share/zoneinfo" africa antarctica asia australasia europe northamerica southamerica etcetera backward factory; }
cp zone.tab zone1970.tab iso3166.tab "$sys/usr/share/zoneinfo/"
test -f "$sys/usr/share/zoneinfo/America/Chicago" && test -f "$sys/usr/share/zoneinfo/UTC"

# Time zones, compiled with zic made from the same source for the build machine.
make -s zic CC=gcc > make.log 2>&1 || { echo "error: zic didn't build:"; tail -20 make.log; exit 1; }
make -s version tzdata.zi CC=gcc >> make.log 2>&1 || true
z="$sys/usr/share/zoneinfo"; rm -rf "$z"; mkdir -p "$z"
./zic -b fat -d "$z" africa antarctica asia australasia europe northamerica southamerica etcetera backward factory
cp zone.tab zone1970.tab iso3166.tab leap-seconds.list "$z/"; [ -f tzdata.zi ] && cp tzdata.zi "$z/"
test -f "$z/America/Chicago" && test -f "$z/UTC"

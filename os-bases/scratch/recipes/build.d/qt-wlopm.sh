# wlopm: turns screens off and on.
make -s CC="$out/bin/hearth-gcc" SCANNER=wayland-scanner </dev/null && install -m755 wlopm "$sys/usr/bin/wlopm"

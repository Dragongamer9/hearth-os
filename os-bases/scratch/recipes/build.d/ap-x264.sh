# x264: making H.264 video (Recorder, Hearth Player's trimming; GPL).
CC="$out/bin/hearth-gcc" ./configure --host=x86_64-linux-gnu --cross-prefix="$T-" --prefix=/usr --enable-shared --enable-pic --disable-cli > configure.log 2>&1 || { echo "error: x264's configure failed:"; tail -30 configure.log config.log; exit 1; }
make -j"$jobs" > make.log 2>&1 || { echo "error: x264 didn't build:"; grep -E -A8 'error' make.log | head -40; exit 1; }
make install DESTDIR="$sys" > /dev/null

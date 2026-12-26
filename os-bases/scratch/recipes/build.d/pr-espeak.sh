# espeak-ng: the voice. It makes its languages' files with itself, so it runs here with Hearth's own libraries. No sound card part of
# its own: what it says goes to PipeWire (pw-cat).
if ! cmake -S . -B build -G Ninja -DCMAKE_TOOLCHAIN_FILE="$cmtc" -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr -DCMAKE_INSTALL_LIBDIR=lib -DBUILD_SHARED_LIBS=ON -DENABLE_TESTS=OFF \
    -DUSE_LIBPCAUDIO=OFF -DUSE_LIBSONIC=OFF -DUSE_SPEECHPLAYER=OFF -DUSE_MBROLA=OFF -DUSE_ASYNC=OFF -DUSE_KLATT=OFF -DCMAKE_CROSSCOMPILING=OFF > setup.log 2>&1 </dev/null; then echo "error: $name's setup failed:"; tail -30 setup.log; exit 1; fi
ninja -C build > ninja.log 2>&1 </dev/null || { echo "error: $name didn't build:"; grep -E -A8 'error|FAILED:' ninja.log | cut -c1-400 | head -40; exit 1; }
DESTDIR="$sys" ninja -C build install > install.log 2>&1 </dev/null || { echo "error: $name didn't install:"; tail -20 install.log; exit 1; }
test -s "$sys/usr/share/espeak-ng-data/en_dict" && du -sh "$sys/usr/share/espeak-ng-data"

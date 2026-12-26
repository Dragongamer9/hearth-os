# FFmpeg: what plays and makes video and sound, all open source (GPL; its own decoders for H.264, H.265, AAC, MP3 and the
# rest). Hardware decoding through VA-API and Vulkan where the graphics driver has it.
./configure --prefix=/usr --enable-cross-compile --cross-prefix="$T-" --cc="$out/bin/hearth-gcc" --cxx="$out/bin/hearth-g++" --ld="$out/bin/hearth-gcc" \
  --arch=x86_64 --target-os=linux --pkg-config=pkg-config --enable-gpl --enable-version3 --enable-shared --disable-static --enable-pic \
  --disable-doc --disable-debug --disable-ffplay --disable-autodetect --enable-zlib --enable-libx264 --enable-libvpx --enable-libopus --enable-libvorbis \
  --enable-libmp3lame --enable-libdav1d --enable-libass --enable-libfreetype --enable-libfontconfig --enable-libharfbuzz --enable-libfribidi --enable-libwebp \
  --enable-libdrm --enable-vaapi --enable-vulkan --enable-alsa --enable-libpulse --enable-openssl \
  --enable-ffnvcodec --enable-nvenc --enable-nvdec --enable-cuvid > configure.log 2>&1 || { echo "error: ffmpeg's configure failed:"; tail -10 configure.log; tail -30 ffbuild/config.log; exit 1; }
# (ffmpeg -version says how it was built: without this machine's folders)
sed -i "/^#define FFMPEG_CONFIGURATION/s#$out/##g" config.h; ! grep -q "FFMPEG_CONFIGURATION.*$out" config.h || { echo "error: this machine's folders are in ffmpeg's config.h"; exit 1; }
make -j"$jobs" > make.log 2>&1 || { echo "error: ffmpeg didn't build:"; grep -E -A8 'error' make.log | head -40; exit 1; }
make install DESTDIR="$sys" > /dev/null
rm -rf "$sys/usr/share/ffmpeg/examples"

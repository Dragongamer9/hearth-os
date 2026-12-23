# LDAC, Sony's better sound over Bluetooth (the sending side, Apache-2.0, from Android): the encoder's own source comes in the project's
# release file, which has no folder of its own.
curl -fsSL -o ldac.tar.gz https://github.com/EHfive/ldacBT/releases/download/v2.0.2.6/ldacBT-2.0.2.6.tar.gz
echo "fee05740e86ee66f4540486d92683ee8e8071119907b57ca762c7e5d943ecef0  ldac.tar.gz" | sha256sum -c - >/dev/null
tar xf ldac.tar.gz
if ! cmake -S . -B build -G Ninja -DCMAKE_TOOLCHAIN_FILE="$cmtc" -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr -DLDAC_SOFT_FLOAT=OFF -DINSTALL_LIBDIR=/usr/lib -DINSTALL_INCLUDEDIR=/usr/include -DINSTALL_PKGCONFIGDIR=/usr/lib/pkgconfig > setup.log 2>&1; then
  echo "error: ldacBT's setup failed:"; tail -20 setup.log; exit 1; fi
ninja -C build > ninja.log 2>&1 || { echo "error: ldacBT didn't build:"; tail -30 ninja.log; exit 1; }
DESTDIR="$sys" ninja -C build install >/dev/null

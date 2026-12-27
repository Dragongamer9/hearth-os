# gpu-screen-recorder (GPL-3.0-only), Recorder's best way to record: straight from the graphics card, with the last minutes kept for instant replay.
# The version Hearth OS on Debian has. Its small helper reads the screen from the kernel, which takes a right of its own (CAP_SYS_ADMIN, as on
# Debian); without it, it asks for a password each time. After 58-programs. Sourced by build.sh. (Not a recipe: its archive has no folder of its
# own in it, which cbase.sh can't unpack.)
read -r _ rc_v rc_u rc_s < <(grep '^gpu-screen-recorder ' "$here/parity/source.list")
if [ ! -x "$sys/usr/bin/gpu-screen-recorder" ] || [ "$(cat "$sys/.built-recorder-by-part" 2>/dev/null)" != "$rc_v $rc_s" ]; then
  mkdir -p "$out/downloads"; f="$out/downloads/gpu-screen-recorder-$rc_v.tar.gz"; [ -f "$f" ] || curl -fsSL --retry 5 --retry-all-errors -o "$f" "$rc_u"
  echo "$rc_s  $f" | sha256sum -c --quiet - || { echo "error: gpu-screen-recorder isn't what was recorded"; exit 1; }
  rc_d="$out/src-recorder"; rm -rf "$rc_d"; mkdir -p "$rc_d"; tar xf "$f" -C "$rc_d"
  (export PATH="$out/toolchain/bin:$PATH"; cd "$(dirname "$(find "$rc_d" -maxdepth 2 -name meson.build | sort | head -1)")"
   env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR meson setup build --cross-file "$out/meson-cross.ini" --buildtype=release --prefix=/usr -Dsystemd=false -Dcapabilities=false -Dnvidia_suspend_fix=false > setup.log 2>&1 \
     || { echo "error: gpu-screen-recorder's meson setup failed:"; tail -25 setup.log; exit 1; }
   env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR ninja -C build > ninja.log 2>&1 || { echo "error: gpu-screen-recorder didn't build:"; grep -E -A8 'error:|FAILED:|undefined reference' ninja.log | grep -vE '^/.*hearth-g(cc|\+\+) ' | head -50; exit 1; }
   for b in gpu-screen-recorder gsr-kms-server; do install -m755 "build/$b" "$sys/usr/bin/$b"; done) || exit 1
  echo "$rc_v $rc_s" > "$sys/.built-recorder-by-part"
fi
pr_bin gpu-screen-recorder gsr-kms-server
# (only root may give a file a right, and the whole build runs as an ordinary user: without sudo it stopped here, without a word)
sudo setcap cap_sys_admin+ep "$root/bin/gsr-kms-server"
rc_miss="$(for b in gpu-screen-recorder gsr-kms-server; do readelf -d "$root/bin/$b" | sed -n 's/.*Shared library: \[\(.*\)\]/\1/p'; done | sort -u | while read -r l; do [ -e "$root/usr/lib/$l" ] || printf '%s ' "$l"; done)"
[ -z "$rc_miss" ] || { echo "error: gpu-screen-recorder misses libraries: $rc_miss"; exit 1; }
pr_size "recording from the graphics card"

# libudev again for 32-bit programs (Steam's own list of what it needs from a system has it), into /usr/lib32: only that library, out
# of the same source as the 64-bit udev (dev-udev.sh). It needs libcap's header and library to be built at all, which nothing 32-bit
# here wants otherwise: built for this only, and not kept. Run by cbase.sh in the unpacked source.
(
R="$sys/.i686"; T32=i686-hearth-linux-gnu; S32="$R/sysroot"; w="$PWD/w32"; mkdir -p "$w"; export PATH="$R/toolchain/bin:$PATH"
[ -x "$R/toolchain/bin/$T32-gcc" ] || { echo "error: $name: there's no 32-bit compiler (gcc-32)"; exit 1; }
printf '#!/bin/sh\nexec "%s/toolchain/bin/%s-gcc" --sysroot="%s" -isystem "%s/cap/usr/include" -L"%s/cap/usr/lib32" "$@"\n' "$R" "$T32" "$S32" "$w" "$w" > "$w/gcc"; chmod +x "$w/gcc"
capline="$(cat "$here"/recipes/list.d/*.list | grep '^libcap ' | head -1)"
read -r _ _ capurl capsha _ <<< "$capline"
cap="$(fetch "$capurl" "$capsha" | tail -1)"; [ -d "$cap" ] || { echo "error: $name: no libcap source"; exit 1; }
for step in all install; do
  make -s -C "$cap/libcap" CC="$w/gcc" AR="$T32-ar" RANLIB="$T32-ranlib" OBJCOPY="$T32-objcopy" BUILD_CC=gcc GOLANG=no prefix=/usr lib=lib32 SHARED=yes DESTDIR="$w/cap" $step > "$w/cap-$step.log" 2>&1 || { echo "error: $name: libcap for 32-bit: $(tail -5 "$w/cap-$step.log")"; exit 1; }
done
# (only its header is read, by parts of systemd that don't end up in libudev)
cp "$(find "$sys/usr/include" -name libmount.h | head -1)" "$w/cap/usr/include/" || { echo "error: $name: no libmount.h"; exit 1; }
mkdir -p "$w/pc"; printf 'Name: libcap\nDescription: capabilities\nVersion: 2.73\nLibs: -L%s/cap/usr/lib32 -lcap\nCflags: -I%s/cap/usr/include\n' "$w" "$w" > "$w/pc/libcap.pc"
cat > "$w/meson.ini" <<INI
[binaries]
c = '$w/gcc'
ar = '$T32-ar'
strip = '$T32-strip'
objcopy = '$T32-objcopy'
pkg-config = 'pkg-config'

[properties]
pkg_config_libdir = '$w/pc'

[host_machine]
system = 'linux'
cpu_family = 'x86'
cpu = 'i686'
endian = 'little'
INI
sed -i "s/libcrypt = cc.find_library('crypt')/libcrypt = cc.find_library('crypt', required : false)/" meson.build
perl -0pi -e "s/(libmount = dependency\('mount',\s*version : [^\n]*?)\)/\$1, required : false)/" meson.build
if ! env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR meson setup b32 --cross-file "$w/meson.ini" --prefix=/usr --libdir=lib32 --buildtype=release --auto-features=disabled \
    -Dmode=release -Dlink-udev-shared=false -Dman=disabled -Dtests=false -Dlogind=false -Dvconsole=false -Dgshadow=false -Dldconfig=false -Dkmod=disabled -Dblkid=disabled -Dacl=disabled $args > "$w/setup.log" 2>&1; then
  echo "error: $name's meson setup failed:"; tail -30 "$w/setup.log"; grep -n "libmount = " -A4 meson.build; exit 1
fi
l="$(ninja -C b32 -t targets all | sed 's/: .*//' | grep -E '^libudev\.so\.[0-9.]+$' | sort | tail -1)"
ninja -C b32 "$l" > "$w/ninja.log" 2>&1 || { echo "error: $name didn't build:"; grep -E -A8 'error:|FAILED:' "$w/ninja.log" | head -50; exit 1; }
install -m755 "b32/$l" "$S32/usr/lib32/"; ln -sfn "$l" "$S32/usr/lib32/libudev.so.1"; ln -sfn libudev.so.1 "$S32/usr/lib32/libudev.so"
if "$T32-readelf" -d "$S32/usr/lib32/$l" | grep -q 'libcap'; then echo "error: $name: the 32-bit libudev wants libcap, which isn't kept"; exit 1; fi
) || exit 1

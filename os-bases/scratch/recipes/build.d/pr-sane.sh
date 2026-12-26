# SANE's drivers for scanners that can't scan by themselves (GPL-2.0-or-later, with SANE's exception), and its scanimage. hearth-handy's scanimage is
# the one Hearth's helpers start; it asks this one for a scanner that isn't on the network (programs/README.md). On a USB cable only: the
# network's, cameras and printers' own doors are done elsewhere.
. "$here/recipes/keep-license.sh"
rm -f "$sys"/usr/lib/*.la
[ -x configure ] || { echo "error: $name comes without its configure"; exit 1; }
CC="$out/bin/hearth-gcc" CXX="$out/bin/hearth-g++" CC_FOR_BUILD=gcc CFLAGS="-O2 -ffile-prefix-map=$PWD=/usr/src" ./configure --host="$T" --prefix=/usr --sysconfdir=/etc --localstatedir=/var --libexecdir=/usr/libexec \
  --disable-static --enable-shared --disable-locking --disable-nls --with-usb --without-snmp --without-gphoto2 --without-v4l --without-avahi --without-poppler-glib --without-libcurl > configure.log 2>&1 \
  || { echo "error: $name's configure failed:"; tail -30 configure.log; exit 1; }
# (libtool writes this machine's folder of the C++ library into the drivers made with C++)
sed -i -E 's/^(hardcode_libdir_flag_spec|runpath_var)=.*/\1=""/' libtool
for d in lib include sanei backend frontend; do   # (not its papers: they're made by a program built for Hearth, which this machine doesn't start)
  if [ -f "$d/Makefile" ] && ! make -C "$d" -j"$jobs" > make.log 2>&1; then echo "error: $name's $d didn't build:"; grep -E -A8 'error:|Error [0-9]|undefined reference|cannot find' make.log | head -60; exit 1; fi
done
for d in include backend frontend; do make -C "$d" install DESTDIR="$sys" > install.log 2>&1 || { echo "error: $name's $d didn't install:"; tail -20 install.log; exit 1; }; done
rm -f "$sys"/usr/lib/*.la "$sys"/usr/lib/sane/*.la
# Which USB devices are scanners, for the person at the PC to use (udev): from SANE's own list of what each driver knows.
mkdir -p "$sys/usr/share/hearth-sane"
python3 - doc/descriptions "$sys/usr/lib/sane" > "$sys/usr/share/hearth-sane/60-hearth-scanners.rules" <<'P'
import os, re, sys
drivers = {re.match(r'libsane-(.+)\.so', f)[1] for f in os.listdir(sys.argv[2]) if re.match(r'libsane-(.+)\.so', f)}
ids = {}
for f in sorted(os.listdir(sys.argv[1])):
    if f.endswith('.desc') and f[:-5] in drivers:
        for v, p in re.findall(r'^\s*:usbid\s+"0x([0-9a-fA-F]{4})"\s+"0x([0-9a-fA-F]{4})"', open(os.path.join(sys.argv[1], f), encoding='utf-8', errors='replace').read(), re.M):
            ids.setdefault(v.lower(), set()).add(p.lower())
print('# Scanners SANE has a driver for: whoever is at the PC may use them. Made from its own lists (recipes/build.d/pr-sane.sh).')
print('ACTION=="remove", GOTO="hearth_scanners_end"\nSUBSYSTEM!="usb", GOTO="hearth_scanners_end"\nENV{DEVTYPE}!="usb_device", GOTO="hearth_scanners_end"')
for v in sorted(ids):
    p = sorted(ids[v])
    for i in range(0, len(p), 60):
        print('ATTR{idVendor}=="%s", ATTR{idProduct}=="%s", MODE="0660", TAG+="uaccess", ENV{HEARTH_SCANNER}="1"' % (v, '|'.join(p[i:i + 60])))
print('LABEL="hearth_scanners_end"')
P
n="$(grep -o '[0-9a-f]\{4\}' "$sys/usr/share/hearth-sane/60-hearth-scanners.rules" | wc -l)"; [ "$n" -gt 500 ] || { echo "error: only $n scanners found in SANE's lists"; exit 1; }
echo "::notice title=Scanners::$n kinds, $(ls "$sys"/usr/lib/sane/libsane-*.so.1 | wc -l) drivers"

# NUT (run by cbase.sh in the unpacked source): USB UPSes only, what Home server sets up. Its programs run as "nut" and keep nothing but
# sockets in /run/nut. dummy-ups is a pretend UPS, for the test.
# Its configure reads the names of the drivers out of drivers/Makefile.am, but not the one that stands there as a variable (2.8.3: "Requested
# driver 'dummy-ups' is not defined"). The name put there; the file's time kept, or make would want automake.
touch -r drivers/Makefile.am before; sed -i 's/^\(NUTSW_DRIVERLIST *=.*\)\$(NUTSW_DRIVERLIST_DUMMY_UPS)/\1dummy-ups/' drivers/Makefile.am; touch -r before drivers/Makefile.am; rm before
args="--sysconfdir=/etc/nut --with-usb=libusb-1.0 --with-drivers=usbhid-ups,nutdrv_qx,blazer_usb,dummy-ups --with-user=nut --with-group=nut --with-statepath=/run/nut --with-pidpath=/run/nut \
  --with-altpidpath=/run/nut --with-drvpath=/usr/lib/nut --with-udev-dir=/usr/lib/udev --with-openssl --with-doc=no --with-dev=no --with-snmp=no --with-neon=no --with-avahi=no \
  --with-powerman=no --with-freeipmi=no --with-ipmi=no --with-modbus=no --with-gpio=no --with-linux_i2c=no --with-cgi=no --with-nut-scanner=no --with-nut_monitor=no --with-pynut=no \
  --with-libltdl=no --with-libsystemd=no --with-systemdsystemunitdir=no --with-systemdshutdowndir=no --with-systemdtmpfilesdir=no --with-systemdpresetdir=no --disable-warnings"
. "$here/recipes/build.d/svc-autotools.sh"
for f in upsd upsmon upsdrvctl; do [ -x "$sys/usr/sbin/$f" ] || { echo "error: NUT's $f wasn't made"; ls "$sys/usr/sbin" | head -40; exit 1; }; done
[ -x "$sys/usr/lib/nut/usbhid-ups" ] || { echo "error: NUT's USB driver wasn't made"; grep -i usb configure.log | tail -20; exit 1; }

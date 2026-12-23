# The sensors' reader (iio-sensor-proxy, services/sensors.service). Sourced by build.sh.
if [ -x "$sys/usr/libexec/iio-sensor-proxy" ]; then
  mkdir -p "$root/usr/libexec" "$root/usr/share/dbus-1/system.d" "$root/usr/share/polkit-1/actions"
  install -m755 "$sys/usr/libexec/iio-sensor-proxy" "$root/usr/libexec/iio-sensor-proxy"
  install -m755 "$sys/usr/bin/monitor-sensor" "$root/bin/monitor-sensor"
  "$out/toolchain/bin/x86_64-hearth-linux-gnu-strip" "$root/usr/libexec/iio-sensor-proxy" "$root/bin/monitor-sensor"
  for f in "$sys"/usr/share/dbus-1/system.d/net.hadess.SensorProxy.conf "$sys"/etc/dbus-1/system.d/net.hadess.SensorProxy.conf; do [ -f "$f" ] && cp "$f" "$root/usr/share/dbus-1/system.d/"; done
  cp "$sys"/usr/share/polkit-1/actions/net.hadess.SensorProxy.policy "$root/usr/share/polkit-1/actions/"
  cp "$sys/usr/lib/udev/rules.d/80-iio-sensor-proxy.rules" "$root/usr/lib/udev/rules.d/"
  test -f "$root/usr/share/dbus-1/system.d/net.hadess.SensorProxy.conf"
else echo "::warning title=Sensors::iio-sensor-proxy isn't built: the screen doesn't turn by itself"; fi

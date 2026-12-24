# The sensors' reader (iio-sensor-proxy, services/sensors.service). Sourced by build.sh.
if [ -x "$sys/usr/libexec/iio-sensor-proxy" ]; then
  mkdir -p "$root/usr/libexec" "$root/usr/share/dbus-1/system.d" "$root/usr/share/polkit-1/actions"
  install -m755 "$sys/usr/libexec/iio-sensor-proxy" "$root/usr/libexec/iio-sensor-proxy"
  install -m755 "$sys/usr/bin/monitor-sensor" "$root/bin/monitor-sensor"
  "$out/toolchain/bin/x86_64-hearth-linux-gnu-strip" "$root/usr/libexec/iio-sensor-proxy" "$root/bin/monitor-sensor"
  # (polkit's own word for where its rules go has the groundwork's folder in it: looked for, not guessed)
  for f in net.hadess.SensorProxy.conf:usr/share/dbus-1/system.d net.hadess.SensorProxy.policy:usr/share/polkit-1/actions; do
    at="$(find "$sys" -name "${f%%:*}" -type f -print -quit)"
    [ -n "$at" ] || { echo "error: iio-sensor-proxy's ${f%%:*} isn't in the C groundwork: $(find "$sys" -iname '*SensorProxy*' | head)"; exit 1; }
    install -m644 "$at" "$root/${f#*:}/${f%%:*}"
  done
  cp "$sys/usr/lib/udev/rules.d/80-iio-sensor-proxy.rules" "$root/usr/lib/udev/rules.d/"
else echo "::warning title=Sensors::iio-sensor-proxy isn't built: the screen doesn't turn by itself"; fi

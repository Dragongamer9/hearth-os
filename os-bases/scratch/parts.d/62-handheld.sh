# Handheld Daemon (devices/handheld.list), when Python is in the system (the qt part). Sourced by build.sh.
if [ ! -e "$root/bin/python3" ]; then
  echo "::notice title=Handheld Daemon::not put in: there's no Python in this system (it comes with the qt part)"
else
  hw="$out/handheld-work"; rm -rf "$hw"; mkdir -p "$hw/src" "$hw/whl"
  while read -r f sha url; do
    case "$f" in ''|'#'*) continue ;; esac
    curl -fsSL --retry 3 -o "$hw/whl/$f" "$url"; echo "$sha  $hw/whl/$f" | sha256sum -c - >/dev/null || { echo "error: $f isn't what was recorded"; exit 1; }
  done < "$here/devices/handheld.list"
  tar xf "$hw/whl"/hhd-*.tar.gz -C "$hw/src" --strip-components=1; rm "$hw/whl"/hhd-*.tar.gz
  # pip only unpacks here (all plain Python) and writes the lists of plugins Handheld Daemon finds its parts by.
  site="$root/usr/lib/hhd/site"; rm -rf "$root/usr/lib/hhd"; mkdir -p "$site"
  python3 -m pip install -q --no-deps --no-compile --target "$site" "$hw"/whl/*.whl "$hw/src"
  find "$site" -name '*.so' | grep -q . && { echo "error: something in Handheld Daemon isn't plain Python"; exit 1; }
  rm -rf "$site/bin"
  # The Legion Go's power limits through Linux's own drivers, where there's no acpi_call (devices/handheld-lenovo-linux.patch; tried in the
  # started system by checks.d/62-handheld.sh). A new version it doesn't fit stops the build.
  patch -s -p2 -d "$site" < "$here/devices/handheld-lenovo-linux.patch"
  mkdir -p "$root/usr/share/hearth/checks.d/handheld" && cp "$here/devices/test_lenovo_power.py" "$here/devices/test_ally_pad.py" "$root/usr/share/hearth/checks.d/handheld/"
  # Its commands (hhd, hhdctl), as its own list names them: "hhd = hhd.__main__:main".
  sed -n '/^\[console_scripts\]/,/^\[/p' "$site"/hhd-*.dist-info/entry_points.txt | sed -n 's/^\([a-z][a-z.]*\) *= *\([a-zA-Z_.]*\):\([a-zA-Z_]*\).*/\1 \2 \3/p' | while read -r n m fn; do
    printf '#!/bin/python3\nimport sys\nsys.path.insert(0, "/usr/lib/hhd/site")\nfrom %s import %s\nsys.exit(%s())\n' "$m" "$fn" "$fn" > "$root/bin/$n"; chmod 755 "$root/bin/$n"
  done
  [ -x "$root/bin/hhd" ] || { echo "error: Handheld Daemon has no hhd command"; exit 1; }
  h="$hw/src/usr"
  for f in "$h"/lib/udev/rules.d/*.rules; do [ -f "$f" ] && install -Dm644 "$f" "$root/usr/lib/udev/rules.d/$(basename "$f")"; done
  # Its rules open /dev/uinput, controllers' raw side and more to every program, and 83-hhd-user.rules (for running it without
  # root) every PC's built-in keyboard and mouse: any program could read a password as it's typed. It runs as root here and needs
  # none of that; whoever is at the PC gets controllers through Hearth's rules (72-hearth-only-pads, 60-hearth-controllers).
  rm -f "$root/usr/lib/udev/rules.d/83-hhd-user.rules"
  sed -i -E 's/MODE(:?)="06[0-9]6"/MODE\1="0660"/g; s/, *TAG\+="uaccess"//g' "$root"/usr/lib/udev/rules.d/*hhd*.rules
  if grep -nE 'TAG\+="uaccess"|isa0060|0666|0777' "$root"/usr/lib/udev/rules.d/*hhd*.rules; then echo "error: Handheld Daemon's rules still open things to every program"; exit 1; fi
  # Its rules also take the ROG Ally's whole controller away from everything, whether it runs or not. Only its raw side here: it hides
  # the rest itself once it has its own copy of the controller, so the sticks still do something if it ever doesn't start.
  sed -i -E '/idVendor\}=="0b05"/s/^SUBSYSTEMS=="usb\|hidraw", /KERNEL=="hidraw*", /' "$root"/usr/lib/udev/rules.d/83-hhd.rules
  [ "$(grep -c '^KERNEL=="hidraw\*", ATTRS{idVendor}=="0b05"' "$root/usr/lib/udev/rules.d/83-hhd.rules")" = 2 ] || { echo "error: Handheld Daemon's rules for the ROG Ally aren't the ones known here"; exit 1; }
  for f in "$h"/share/dbus-1/system.d/*.conf; do [ -f "$f" ] && install -Dm644 "$f" "$root/usr/share/dbus-1/system.d/$(basename "$f")"; done
  mkdir -p "$root/usr/share" && basename "$(ls -d "$site"/hhd-*.dist-info)" .dist-info | sed 's/^hhd-//' > "$root/usr/share/hearth-hhd-version"
  # The battery's charge limit, the processor's turbo and the power mode for plugged in and on battery, as you set them in
  # Task Manager and Settings (hearth-hwset, the Debian edition's own): put back at every start and when the charger moves.
  install -Dm755 "$here/../../os/system_files/usr/libexec/nimbus/hearth-hwset" "$root/usr/libexec/nimbus/hearth-hwset"
  cp "$here/../../os/system_files/usr/lib/udev/rules.d/70-hearth-power-plug.rules" "$root/usr/lib/udev/rules.d/"
  cp "$here/devices/hardware-settings.service" "$root/etc/hearth/services/"
  cp "$here/devices/handheld.service" "$root/etc/hearth/services/handheld.service"
  install -m755 "$here/devices/handheld-start" "$root/usr/lib/hearth/handheld-start"
  echo "::notice title=Handheld Daemon::$(cat "$root/usr/share/hearth-hhd-version"), $(du -sh "$site" | cut -f1)"
fi

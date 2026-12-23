# elogind: systemd's logind on its own. Turning off and restarting go to hearth-init, through hearth-ctl's names.
rm -f "$sys"/usr/lib/*.la
want=(-Dmode=release -Dpam=enabled -Dpamlibdir=/usr/lib/security -Dpamconfdir=no -Dacl=enabled -Dpolkit=enabled -Dselinux=disabled -Daudit=disabled -Dutmp=false -Dsmack=false -Dman=disabled -Dhtml=disabled
  -Dtests=false -Dinstall-tests=false -Dtranslations=false -Dcgroup-controller=elogind -Ddefault-hierarchy=unified -Ddefault-kill-user-processes=false -Dudevrulesdir=/usr/lib/udev/rules.d -Dudevbindir=/usr/lib/udev
  -Ddbuspolicydir=/usr/share/dbus-1/system.d -Ddbussystemservicedir=/usr/share/dbus-1/system-services -Dhalt-path=/usr/lib/hearth/halt -Dpoweroff-path=/usr/lib/hearth/poweroff -Dreboot-path=/usr/lib/hearth/reboot
  -Dkexec-path=/usr/lib/hearth/reboot -Dnologin-path=/bin/false -Dbashcompletiondir=no -Dzshcompletiondir=no -Dfuzz-tests=false -Dversion-tag="$version")
have=(); for o in "${want[@]}"; do
  n="${o#-D}"; n="${n%%=*}"
  if grep -qE "^option\('$n'" meson_options.txt meson.options 2>/dev/null; then have+=("$o"); else echo "$name has no \"$n\" setting: left out"; fi
done
if ! env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR meson setup build --cross-file "$cross" --prefix=/usr --libdir=lib --libexecdir=lib/elogind --sbindir=bin --sysconfdir=/etc --localstatedir=/var --default-library=shared --buildtype=release "${have[@]}" > meson-setup.log 2>&1; then
  echo "error: $name's meson setup failed:"; tail -40 meson-setup.log; exit 1
fi
if ! env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR ninja -C build > ninja.log 2>&1; then
  echo "error: $name didn't build:"; grep -E -A8 'error:|FAILED:' ninja.log | grep -vE '^/.*hearth-g(cc|\+\+) ' | head -60; exit 1
fi
DESTDIR="$sys" ninja -C build install > install.log 2>&1 || { echo "error: $name didn't install:"; tail -20 install.log; exit 1; }
echo "$name put in: $(grep -oE 'Installing .* to .*' install.log | grep -vE '\.(h|3|5|8|7|1)$' | sed "s|$sys||" | awk '{print $4"/"$2}' | sed 's|/src/|/|' | tr '\n' ' ' | cut -c1-1500)"
test -x "$sys/usr/bin/loginctl" && test -e "$sys/usr/lib/security/pam_elogind.so" || { echo "error: $name: loginctl or its PAM module wasn't made"; exit 1; }

# Firmware updates (fwupd): what Settings' Firmware & device security asks. Nothing of it runs until something asks for it over D-Bus
# (that page, or Mantel's look once a day), and it ends ten minutes after. Sourced by build.sh.
if [ -x "$sys/usr/libexec/fwupd/fwupd" ]; then
  fstrip="$out/toolchain/bin/x86_64-hearth-linux-gnu-strip"
  mkdir -p "$root"/usr/libexec/fwupd "$root"/usr/share/{dbus-1/system.d,dbus-1/system-services,polkit-1/actions,polkit-1/rules.d,fwupd} "$root/etc/fwupd" "$root/etc/pki" "$root/var/lib/fwupd" "$root/var/cache/fwupd"
  install -m755 "$sys/usr/libexec/fwupd/fwupd" "$root/usr/libexec/fwupd/fwupd"
  install -m755 "$sys/usr/bin/fwupdmgr" "$root/bin/fwupdmgr"
  cp -a "$sys"/usr/lib/lib{fwupd,jcat}*.so* "$root/usr/lib/"
  cp -a "$sys"/usr/lib/fwupd-*/ "$root/usr/lib/"
  find "$root"/usr/lib/fwupd-* -name '*.a' -delete
  "$fstrip" "$root/usr/libexec/fwupd/fwupd" "$root/bin/fwupdmgr" "$root"/usr/lib/lib{fwupd,jcat}.so.? "$root"/usr/lib/fwupd-*/*.so 2>/dev/null || true
  # Its list of what each part is, the makers' signing certificates and the LVFS's address.
  cp -a "$sys"/usr/share/fwupd/. "$root/usr/share/fwupd/"
  cp -a "$sys"/etc/fwupd/. "$root/etc/fwupd/"; cp -a "$sys"/etc/pki/fwupd "$sys"/etc/pki/fwupd-metadata "$root/etc/pki/"
  for f in org.freedesktop.fwupd.conf:usr/share/dbus-1/system.d org.freedesktop.fwupd.policy:usr/share/polkit-1/actions org.freedesktop.fwupd.rules:usr/share/polkit-1/rules.d org.freedesktop.fwupd.service:usr/share/dbus-1/system-services; do
    at="$(find "$sys" -name "${f%%:*}" -type f -print -quit)"
    [ -n "$at" ] || { echo "error: fwupd's ${f%%:*} isn't in the C groundwork"; exit 1; }
    install -m644 "$at" "$root/${f#*:}/${f%%:*}"
  done
  # Never from the USB stick, whoever asks: this PC's parts are left as they are there (init/src/keep.rs).
  mkdir -p "$root/usr/libexec/hearth"
  printf '#!/bin/sh\n[ ! -e /run/hearth/from-stick ] || { echo "no firmware updates from the USB stick" >&2; exit 1; }\nexec /usr/libexec/fwupd/fwupd "$@"\n' > "$root/usr/libexec/hearth/fwupd-start"; chmod 755 "$root/usr/libexec/hearth/fwupd-start"
  # Started by D-Bus itself, as root (there's no systemd to ask); its own idea of where the start-up partition is; and gone soon after.
  printf '[D-BUS Service]\nName=org.freedesktop.fwupd\nExec=/usr/libexec/hearth/fwupd-start\nUser=root\n' > "$root/usr/share/dbus-1/system-services/org.freedesktop.fwupd.service"
  printf '# (Hearth from scratch: parts.d/75-firmware.sh)\n[fwupd]\nIdleTimeout=600\nEspLocation=/boot/efi\n' > "$root/etc/fwupd/fwupd.conf"
  chmod 640 "$root/etc/fwupd/fwupd.conf"
  # Nothing of the PC's own firmware (UEFI) is put in at a start: the program that would isn't here, and GRUB's part is no use.
  rm -rf "$root/etc/grub.d"
else echo "::warning title=Firmware updates::fwupd isn't built: Settings says firmware updates aren't on this system"; fi

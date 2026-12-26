# Programs Hearth OS on Debian has that somebody missed here (PARITY.md): Windows USB sticks, OpenVPN, ssh, rsync, sshfs. After 58-programs, whose
# pr_bin and pr_size it uses. Nothing of it runs until something asks. Sourced by build.sh.
pr_said=""; pr_was="$(du -sk "$root" | cut -f1)"
pr_bin wimlib-imagex; ln -sfn wimlib-imagex "$root/bin/wiminfo"; ln -sfn wimlib-imagex "$root/bin/wimsplit"; cp -a "$sys"/usr/lib/libwim.so.* "$root/usr/lib/"
pr_size "Windows USB sticks"
pr_bin openvpn; cp -a "$sys"/usr/lib/libcap-ng.so.* "$root/usr/lib/"
mkdir -p "$root/usr/lib/NetworkManager/VPN" "$root/usr/share/dbus-1/system.d"
cp "$sys"/usr/lib/NetworkManager/VPN/nm-openvpn-service.name "$root/usr/lib/NetworkManager/VPN/"
cp "$sys"/usr/lib/NetworkManager/libnm-vpn-plugin-openvpn.so "$root/usr/lib/NetworkManager/"
for f in nm-openvpn-service nm-openvpn-service-openvpn-helper; do install -m755 "$sys/usr/libexec/$f" "$root/usr/libexec/$f"; "$pr_strip" "$root/usr/libexec/$f"; done
cp "$(find "$sys/usr/share/dbus-1/system.d" "$sys/etc/dbus-1/system.d" -name 'nm-openvpn-service.conf' 2>/dev/null | head -1)" "$root/usr/share/dbus-1/system.d/"
# The account it changes to once connected: nobody's, in a folder of its own with nothing in it.
grep -q '^nm-openvpn:' "$root/etc/passwd" || printf 'nm-openvpn:x:88:88:OpenVPN once connected:/var/lib/openvpn/chroot:/bin/false\n' >> "$root/etc/passwd"
grep -q '^nm-openvpn:' "$root/etc/group" || printf 'nm-openvpn:x:88:\n' >> "$root/etc/group"
awk -F: '$3==88{n++} END{exit n==1?0:1}' "$root/etc/passwd" || { echo "error: number 88 is somebody else's in /etc/passwd"; exit 1; }
printf 'd /var/lib/openvpn/chroot 0750 nm-openvpn nm-openvpn -\n' > "$root/usr/lib/tmpfiles.d/hearth-openvpn.conf"
pr_size "OpenVPN"
# L2TP/IPsec and IPsec for Settings › VPN (parity/vpn says which of a work's VPNs work on Debian): NetworkManager starts all of it when one connects.
pr_bin pppd xl2tpd; install -m755 "$sys/usr/sbin/ipsec" "$root/bin/ipsec"
mkdir -p "$root/usr/lib/ipsec/plugins" "$root/usr/libexec/ipsec" "$root/etc/ppp" "$root"/etc/ipsec.d/{aacerts,acerts,cacerts,certs,crls,ocspcerts,private,reqs}
cp -a "$sys"/usr/lib/ipsec/lib*.so.* "$root/usr/lib/ipsec/"; cp "$sys"/usr/lib/ipsec/plugins/*.so "$root/usr/lib/ipsec/plugins/"
for f in charon charon-nm starter stroke; do install -m755 "$sys/usr/libexec/ipsec/$f" "$root/usr/libexec/ipsec/$f"; done
install -m755 "$sys/usr/libexec/nm-l2tp-service" "$root/usr/libexec/"; cp "$sys"/usr/lib/NetworkManager/libnm-vpn-plugin-l2tp.so "$root/usr/lib/NetworkManager/"
pr_ppp="$(basename "$(dirname "$(ls "$sys"/usr/lib/pppd/*/pppol2tp.so | sort -V | tail -1)")")"; mkdir -p "$root/usr/lib/pppd/$pr_ppp"
cp "$sys/usr/lib/pppd/$pr_ppp"/{pppol2tp,nm-l2tp-pppd-plugin}.so "$root/usr/lib/pppd/$pr_ppp/"
"$pr_strip" --strip-unneeded "$root"/usr/lib/ipsec/lib*.so.*.* "$root"/usr/lib/ipsec/plugins/*.so "$root"/usr/libexec/ipsec/* "$root/usr/libexec/nm-l2tp-service" "$root/usr/lib/pppd/$pr_ppp"/*.so "$root/usr/lib/NetworkManager/libnm-vpn-plugin-l2tp.so"
cp "$sys/usr/lib/NetworkManager/VPN/nm-l2tp-service.name" "$here/programs/data/nm-strongswan-service.name" "$root/usr/lib/NetworkManager/VPN/"
# (strongSwan puts its one in a folder of the groundwork's own name, as fprintd does: looked for, not guessed)
for f in nm-l2tp-service nm-strongswan-service; do at="$(find "$sys" -name "$f.conf" -type f -print -quit)"; [ -n "$at" ] || { echo "error: $f.conf isn't in the C groundwork: $(find "$sys" -iname '*strongswan*' | head | tr '\n' ' ')"; exit 1; }
  cp "$at" "$root/usr/share/dbus-1/system.d/"; done
install -m644 "$here/programs/data/strongswan.conf" "$root/etc/strongswan.conf"
[ -f "$root/etc/ipsec.secrets" ] || printf '# (the key of a VPN is only in here while it is connected: NetworkManager keeps it)\ninclude ipsec.d/ipsec.nm-l2tp.secrets\n' > "$root/etc/ipsec.secrets"
chmod 600 "$root/etc/ipsec.secrets"; chmod 700 "$root/etc/ipsec.d/private"
pr_size "L2TP and IPsec"
pr_bin ssh scp sftp ssh-add ssh-agent ssh-keygen ssh-keyscan rsync sshfs nano
install -m755 "$sys/usr/bin/ssh-copy-id" "$root/bin/ssh-copy-id"; install -Dm644 "$sys/etc/ssh/ssh_config" "$root/etc/ssh/ssh_config"
pr_size "ssh, rsync, sshfs, nano"
# Older scanners: SANE's drivers, its scanimage where only hearth-handy's looks for it, and the rule that lets the person at the PC use one.
mkdir -p "$root/usr/libexec/hearth/sane" "$root/usr/lib/sane" "$root/etc/sane.d"
install -m755 "$sys/usr/bin/scanimage" "$root/usr/libexec/hearth/sane/scanimage"; cp -a "$sys"/usr/lib/libsane.so.* "$root/usr/lib/"; cp -a "$sys"/usr/lib/sane/libsane-*.so.1* "$root/usr/lib/sane/"
"$pr_strip" --strip-unneeded "$root/usr/libexec/hearth/sane/scanimage" "$root"/usr/lib/libsane.so.1 $(find "$root/usr/lib/sane" -type f)
cp -a "$sys/etc/sane.d/." "$root/etc/sane.d/"
# (not the pretend one, nor the network's: hearth-handy finds those itself)
sed -i -E 's/^(test|net|escl|v4l|pint|dc210|dc240|dc25)$/#\1/' "$root/etc/sane.d/dll.conf"; if grep -qE '^(test|net)$' "$root/etc/sane.d/dll.conf"; then echo "error: SANE's list of drivers changed"; exit 1; fi
cp "$sys/usr/share/hearth-sane/60-hearth-scanners.rules" "$root/usr/lib/udev/rules.d/"
pr_size "scanners (SANE)"
# What you install for yourself in ~/.local/bin is found by its name, in every terminal.
install -Dm644 "$here/../../os/system_files/etc/profile.d/hearth-local-bin.sh" "$root/etc/profile.d/hearth-local-bin.sh"
grep -qs hearth-local-bin "$root/etc/bash.bashrc" || printf '%s\n' '[ -r /etc/profile.d/hearth-local-bin.sh ] && . /etc/profile.d/hearth-local-bin.sh' >> "$root/etc/bash.bashrc"
# gsettings, and Flatpak when it's only asked something, start GVfs by what GLib loads for them (GIO_USE_VFS doesn't stop it), and it stays: at
# sign-in, with nobody using it. They get none of GLib's extras: settings are kept by GLib itself, in a file (~/.config/glib-2.0/settings/keyfile).
# Installing, updating and starting apps have all of it.
if ls "$root"/usr/lib/gio/modules/*dconf* >/dev/null 2>&1; then echo "error: dconf keeps the settings now: gsettings and flatpak below have to load it, or they'd keep other ones"; exit 1; fi
mkdir -p "$root/usr/share/empty"
for b in gsettings flatpak; do
  if head -c4 "$root/bin/$b" | grep -q ELF; then mkdir -p "$root/usr/libexec/hearth"; f="$(realpath "$root/bin/$b")"; rm -f "$root/usr/libexec/hearth/$b"; mv "$f" "$root/usr/libexec/hearth/$b"; rm -f "$root/bin/$b"; fi
done
cat > "$root/bin/gsettings" <<'W'
#!/bin/sh
GIO_MODULE_DIR=/usr/share/empty exec /usr/libexec/hearth/gsettings "$@"
W
cat > "$root/bin/flatpak" <<'W'
#!/bin/sh
for a in "$@"; do
  case "$a" in
    -*) ;;
    info|ps|list|override|remotes|config|permissions|permission-show) GIO_MODULE_DIR=/usr/share/empty exec /usr/libexec/hearth/flatpak "$@" ;;
    *) break ;;
  esac
done
exec /usr/libexec/hearth/flatpak "$@"
W
chmod 755 "$root/bin/gsettings" "$root/bin/flatpak"
pr_miss=""; for f in "$root"/bin/{wimlib-imagex,openvpn,ssh,sftp,ssh-keygen,rsync,sshfs,nano} "$root/usr/libexec/nm-openvpn-service" "$root/usr/libexec/hearth/sane/scanimage" "$root"/usr/lib/sane/*.so.1 "$root/usr/lib/NetworkManager/libnm-vpn-plugin-openvpn.so" "$root"/bin/{pppd,xl2tpd} "$root"/usr/libexec/{nm-l2tp-service,ipsec/charon,ipsec/charon-nm,ipsec/starter} "$root"/usr/lib/ipsec/plugins/*.so; do
  for l in $(readelf -d "$f" | sed -n 's/.*Shared library: \[\(.*\)\]/\1/p'); do [ -e "$root/usr/lib/$l" ] || [ -e "$root/usr/lib/ipsec/$l" ] || pr_miss+=" $l ($(basename "$f"))"; done; done
[ -z "$pr_miss" ] || { echo "error: libraries that aren't there:$pr_miss"; exit 1; }
echo "::notice title=More programs::${pr_said% · }"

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
pr_bin ssh scp sftp ssh-add ssh-agent ssh-keygen ssh-keyscan rsync sshfs
install -m755 "$sys/usr/bin/ssh-copy-id" "$root/bin/ssh-copy-id"; install -Dm644 "$sys/etc/ssh/ssh_config" "$root/etc/ssh/ssh_config"
pr_size "ssh, rsync, sshfs"
# What you install for yourself in ~/.local/bin is found by its name, in every terminal.
install -Dm644 "$here/../../os/system_files/etc/profile.d/hearth-local-bin.sh" "$root/etc/profile.d/hearth-local-bin.sh"
grep -qs hearth-local-bin "$root/etc/bash.bashrc" || printf '%s\n' '[ -r /etc/profile.d/hearth-local-bin.sh ] && . /etc/profile.d/hearth-local-bin.sh' >> "$root/etc/bash.bashrc"
# gsettings only reads and writes settings: asked at sign-in, it started GVfs all the same, which then stays. It's told to leave it alone.
if head -c4 "$root/bin/gsettings" | grep -q ELF; then
  mkdir -p "$root/usr/libexec/hearth"; mv "$(realpath "$root/bin/gsettings")" "$root/usr/libexec/hearth/gsettings"; rm -f "$root/bin/gsettings"
  printf '#!/bin/sh\nGIO_USE_VFS=local exec /usr/libexec/hearth/gsettings "$@"\n' > "$root/bin/gsettings"; chmod 755 "$root/bin/gsettings"
fi
pr_miss=""; for f in "$root"/bin/{wimlib-imagex,openvpn,ssh,sftp,ssh-keygen,rsync,sshfs} "$root/usr/libexec/nm-openvpn-service" "$root/usr/lib/NetworkManager/libnm-vpn-plugin-openvpn.so"; do
  for l in $(readelf -d "$f" | sed -n 's/.*Shared library: \[\(.*\)\]/\1/p'); do [ -e "$root/usr/lib/$l" ] || pr_miss+=" $l ($(basename "$f"))"; done; done
[ -z "$pr_miss" ] || { echo "error: libraries that aren't there:$pr_miss"; exit 1; }
echo "::notice title=More programs::${pr_said% · }"

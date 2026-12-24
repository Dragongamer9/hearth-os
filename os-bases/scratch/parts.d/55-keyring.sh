# Saved passwords (README): GNOME Keyring, opened by the sign-in password (session/pam.d/system-login), the window that asks when it
# must (gcr-prompter), secret-tool, and hearth-keyring's second copy. Sourced by build.sh; the libraries and PAM's part are in
# already (30-session.sh).
kr_strip="$out/toolchain/bin/x86_64-hearth-linux-gnu-strip"
for b in gnome-keyring-daemon secret-tool; do
  [ -x "$sys/usr/bin/$b" ] || { echo "error: $b isn't in the C groundwork (recipes/list.d/55-keyring.list)"; exit 1; }
  install -m755 "$sys/usr/bin/$b" "$root/bin/$b"
done
mkdir -p "$root/usr/libexec/hearth" "$root"/usr/share/dbus-1/services "$root/usr/share/xdg-desktop-portal/portals" "$root/usr/share/glib-2.0/schemas"
install -m755 "$sys/usr/libexec/gcr-prompter" "$root/usr/libexec/gcr-prompter"
"$kr_strip" "$root"/bin/{gnome-keyring-daemon,secret-tool} "$root/usr/libexec/gcr-prompter"
for s in org.freedesktop.secrets org.gnome.keyring org.freedesktop.impl.portal.Secret org.gnome.keyring.SystemPrompter org.gnome.keyring.PrivatePrompter; do
  install -m644 "$sys/usr/share/dbus-1/services/$s.service" "$root/usr/share/dbus-1/services/$s.service"; done
[ -f "$root/usr/lib/security/pam_gnome_keyring.so" ] || { echo "error: PAM's part of GNOME Keyring isn't in: nobody's passwords would open"; exit 1; }
cp "$sys"/usr/share/glib-2.0/schemas/org.gnome.crypto.*.xml "$root/usr/share/glib-2.0/schemas/"
"$sys/usr/lib/ld-linux-x86-64.so.2" --library-path "$sys/usr/lib" "$sys/usr/bin/glib-compile-schemas" "$root/usr/share/glib-2.0/schemas" 2>&1 | tail -3
# Flatpak apps get their own secret through the portal (Mantel's desktop name isn't GNOME's, so it's named here).
install -m644 "$sys/usr/share/xdg-desktop-portal/portals/gnome-keyring.portal" "$root/usr/share/xdg-desktop-portal/portals/"
kr_p="$root/usr/share/xdg-desktop-portal/nimbus-portals.conf"
[ -f "$kr_p" ] || printf '[preferred]\ndefault=gtk\n' > "$kr_p"
grep -q '^org.freedesktop.impl.portal.Secret=' "$kr_p" || printf 'org.freedesktop.impl.portal.Secret=gnome-keyring\n' >> "$kr_p"

cargo test -q --manifest-path "$here/keyring/Cargo.toml" --target-dir "$out/target"
cargo build --release --manifest-path "$here/keyring/Cargo.toml" --target x86_64-unknown-linux-musl --target-dir "$out/target"
install -m755 "$out/target/x86_64-unknown-linux-musl/release/hearth-keyring" "$root/usr/libexec/hearth/hearth-keyring"
install -Dm644 "$here/keyring/keyring-pam.py" "$root/usr/share/hearth/checks/keyring-pam.py"
install -Dm644 "$here/keyring/passwords.service" "$root/etc/hearth/user-services/passwords.service"

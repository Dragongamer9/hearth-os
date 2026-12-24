#!/bin/sh
# Saved passwords, what can be checked without a screen (qt/use.py signs in, out and in again with it).
bad=0
no() { echo "WRONG: $*"; bad=1; }
for f in /bin/gnome-keyring-daemon /bin/secret-tool /usr/libexec/gcr-prompter /usr/lib/security/pam_gnome_keyring.so; do
  [ -e "$f" ] || { no "$f isn't here"; continue; }
  /usr/lib/ld-linux-x86-64.so.2 --list "$f" 2>&1 | grep "not found" && no "$f misses a library"
done
gnome-keyring-daemon --version | head -1 | grep -q gnome-keyring || no "gnome-keyring-daemon doesn't run"
grep -q pam_gnome_keyring /etc/pam.d/system-login || no "signing in doesn't open the saved passwords"
grep -q '^org.freedesktop.impl.portal.Secret=gnome-keyring' /usr/share/xdg-desktop-portal/nimbus-portals.conf || no "Flatpak apps can't ask for theirs"
# a broken file comes back from its second copy, as the person signing in (root starts it, PAM says who)
h="$(awk -F: '$3==1000{print $6}' /etc/passwd)"; who="$(awk -F: '$3==1000{print $1}' /etc/passwd)"; k="$h/.local/share/keyrings"; had=$([ -e "$h" ] && echo yes)
if [ -n "$who" ] && [ ! -e "$k" ]; then
  mkdir -p "$k"; printf '[keyring]\ndisplay-name=t\n' > "$k/login.keyring.bak"; : > "$k/login.keyring"; chown -R 1000:1000 "$h"
  PAM_USER="$who" PAM_TYPE=open_session /usr/libexec/hearth/hearth-keyring check 2>/dev/null || no "hearth-keyring check"
  grep -q display-name=t "$k/login.keyring" && [ -e "$k/login.keyring.broken" ] || no "a broken file didn't come back: $(ls -l "$k")"
  [ "$(stat -c %u:%a "$k/login.keyring")" = 1000:600 ] || no "the file that came back is $(stat -c %u:%a "$k/login.keyring")"
  rm -rf "$k"; [ "$had" = yes ] || rm -rf "$h"
fi
# Signing in goes on whatever the keyring does: PAM asked as the login screen and the lock screen ask it, with the keyring well, gone,
# failing, stuck, and with a broken file. A wrong password is refused every time.
python3 /usr/share/hearth/checks/keyring-pam.py || bad=1
[ $bad = 0 ] && echo "saved passwords: everything worked"
exit $bad

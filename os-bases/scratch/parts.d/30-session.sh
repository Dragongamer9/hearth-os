# Signing in and the session (README: "Signing in and the session"): PAM, accounts, logind, polkit, sudo, greetd,
# Xwayland, and the window managers Firebox and stock labwc. Sourced by build.sh with $root, $sys, $out, $here and cbuild.
ses="$here/session"; repo="$here/../.."
sstrip="$out/toolchain/bin/x86_64-hearth-linux-gnu-strip"
srel="$out/target/x86_64-unknown-linux-musl/release"
[ -e "$root/usr/bin" ] || ln -sfn ../bin "$root/usr/bin"
[ -e "$root/usr/sbin" ] || ln -sfn ../bin "$root/usr/sbin"
mkdir -p "$root"/{var/{log,cache,spool,tmp},opt,usr/local,usr/lib/hearth,usr/libexec/hearth,usr/share/hearth,etc/{hearth,pam.d,sudoers.d,security,polkit-1/rules.d,nimbus},dev/{pts,shm}}
# --- Hearth's own (init/src/bin): the login screen's runner, what's around your desktop, accounts, systemctl's shape
for b in hearth-ctl hearth-login hearth-session hearth-people hearth-syslog hearth-crash; do install -m755 "$srel/$b" "$root/bin/$b"; done
for n in systemctl journalctl systemd-run systemd-cat runuser; do ln -sf hearth-ctl "$root/bin/$n"; done
for n in poweroff reboot halt shutdown; do ln -sf ../bin/hearth-ctl "$root/sbin/$n"; ln -sf hearth-ctl "$root/bin/$n"; ln -sf /bin/hearth-ctl "$root/usr/lib/hearth/$n"; done

# --- programs from the C groundwork (not PAM's unix_update: it's only for SELinux, which Hearth doesn't have; passwd is root's own program here and
# writes the new password itself: checks.d/30-session.sh changes one as the person)
for b in loginctl elogind-inhibit pkexec pkaction pkcheck pkttyagent useradd userdel usermod groupadd groupdel groupmod groupmems gpasswd passwd chpasswd chage chsh chfn newgrp \
  newuidmap newgidmap vipw pwck grpck unix_chkpwd mkhomedir_helper pam_timestamp_check faillock getfacl setfacl Xwayland xkbcomp cvt dbus-run-session dbus-update-activation-environment dbus-launch bash seatd; do
  f=""; for d in bin sbin lib/udev libexec; do [ -f "$sys/usr/$d/$b" ] && f="$sys/usr/$d/$b" && break; done
  if [ -n "$f" ]; then rm -f "$root/bin/$b"; install -m755 "$f" "$root/bin/$b"; "$sstrip" "$root/bin/$b" 2>/dev/null || true; else echo "::warning title=Signing in::$b isn't in the C groundwork"; fi
done
for b in loginctl pkexec unix_chkpwd useradd chpasswd dbus-run-session bash Xwayland; do [ -x "$root/bin/$b" ] || { echo "error: $b isn't in the system"; exit 1; }; done
[ -x "$root/bin/elogind-inhibit" ] && ln -sf elogind-inhibit "$root/bin/systemd-inhibit"
cp -a "$sys"/usr/lib/*.so* "$root/usr/lib/"
for d in security elogind polkit-1; do rm -rf "$root/usr/lib/$d"; [ -d "$sys/usr/lib/$d" ] && cp -a "$sys/usr/lib/$d" "$root/usr/lib/"; done
find "$root/usr/lib/security" -name '*.la' -delete -o -name '*.a' -delete
cp -a "$sys"/usr/share/dbus-1/. "$root/usr/share/dbus-1/"
mkdir -p "$root/usr/share/polkit-1/rules.d" && cp -a "$sys"/usr/share/polkit-1/. "$root/usr/share/polkit-1/"
cp -a "$sys"/etc/security/. "$root/etc/security/" 2>/dev/null || true
# Who may use what in the PC: elogind's rules for udev, beside udev's own (parts.d/60-devices.sh has the rest).
mkdir -p "$root/usr/lib/udev/rules.d" && for x in "$sys"/usr/lib/udev/rules.d/*{uaccess,seat,power-switch}*.rules; do [ -f "$x" ] && cp "$x" "$root/usr/lib/udev/rules.d/"; done
# hearth-init starts these, not the message bus.
rm -f "$root"/usr/share/dbus-1/system-services/{org.freedesktop.login1,org.freedesktop.PolicyKit1}.service
rm -rf "$root/usr/lib/systemd/system/polkit.service"

# --- their settings
rm -f "$root"/etc/pam.d/*; install -m644 "$ses"/pam.d/* "$root/etc/pam.d/"
mkdir -p "$root/etc/elogind"; install -m644 "$ses/logind.conf" "$root/etc/elogind/logind.conf"
install -m440 "$ses/sudoers" "$root/etc/sudoers"
install -m644 "$repo"/os/system_files/usr/share/polkit-1/rules.d/*.rules "$ses/49-hearth-move.rules" "$root/usr/share/polkit-1/rules.d/"
install -m644 "$repo"/os/system_files/usr/share/polkit-1/actions/*.policy "$root/usr/share/polkit-1/actions/"
printf 'PASS_MAX_DAYS 99999\nPASS_MIN_DAYS 0\nPASS_WARN_AGE 7\nUID_MIN 1000\nUID_MAX 60000\nGID_MIN 1000\nGID_MAX 60000\nSYS_UID_MIN 100\nSYS_UID_MAX 999\nUMASK 022\nHOME_MODE 0700\nUSERGROUPS_ENAB yes\nCREATE_HOME yes\nENCRYPT_METHOD SHA512\nSUB_UID_MIN 100000\nSUB_UID_COUNT 65536\nSUB_GID_MIN 100000\nSUB_GID_COUNT 65536\n' > "$root/etc/login.defs"
mkdir -p "$root/etc/default" "$root/etc/skel"; printf 'GROUP=users\nHOME=/home\nSHELL=/bin/bash\nSKEL=/etc/skel\n' > "$root/etc/default/useradd"
printf '/bin/sh\n/bin/bash\n/usr/bin/bash\n/bin/brush\n' > "$root/etc/shells"

# --- accounts: the system's own, the login screen's (greeter), and the stand-in (hearth) whose place this PC's first person takes
sed -i 's#^hearth:.*#hearth:x:1000:1000:Hearth:/home/hearth:/bin/bash#; s#^root:.*#root:x:0:0:root:/root:/bin/bash#' "$root/etc/passwd"
add_user() { grep -q "^$1:" "$root/etc/passwd" || printf '%s:x:%s:%s:%s:%s:/bin/false\n' "$1" "$2" "$2" "$3" "${4:-/}" >> "$root/etc/passwd"; }
add_group() { grep -q "^$1:" "$root/etc/group" || printf '%s:x:%s:%s\n' "$1" "$2" "${3:-}" >> "$root/etc/group"; }
add_user polkitd 27 "Asks before an administrator's things" /var/lib/polkit; add_group polkitd 27
add_user greeter 46 "The login screen" /var/lib/hearth-greeter; add_group greeter 46
add_user nobody 65534 Nobody; add_group nogroup 65534
for g in tty:5 disk:6 lp:7 mem:8 kmem:9 dialout:18 cdrom:24 tape:26 sgx:108 kvm:36 render:105 plugdev:46 seat:45 users:100 utmp:43 shadow:42; do n="${g%:*}"; i="${g#*:}"; while grep -q "^[^:]*:[^:]*:$i:" "$root/etc/group" && ! grep -q "^$n:" "$root/etc/group"; do i=$((i + 200)); done; add_group "$n" "$i"; done
for g in render lp plugdev users kvm seat dialout; do sed -i "s/^\($g:[^:]*:[^:]*\):\$/\1:hearth/" "$root/etc/group"; done
sed -i -E 's/^((video|render):[^:]*:[^:]*:)(.*)$/\1\3,greeter/; s/:,greeter$/:greeter/' "$root/etc/group"
# nobody here has a password: root's and the stand-in's are locked
awk -F: '{print $1":!:20000::::::"}' "$root/etc/passwd" > "$root/etc/shadow"; chmod 600 "$root/etc/shadow"
awk -F: 'seen[$1]++{print "error: two accounts called " $1; bad=1} id[$3]++{print "error: two accounts with number " $3; bad=1} END{exit bad}' "$root/etc/passwd"
awk -F: 'seen[$1]++{print "error: two groups called " $1; bad=1} id[$3]++{print "error: two groups with number " $3; bad=1} END{exit bad}' "$root/etc/group"

# --- greetd, sudo-rs, Firebox and stock labwc (session/programs.sh)
. "$ses/programs.sh"
install -m755 "$out"/ses-bin/{greetd,agreety,sudo,su,visudo} "$root/bin/"

install -m755 "$out/ses-bin/firebox" "$root/usr/libexec/hearth/firebox"
install -m755 "$out/ses-bin/labwc" "$root/bin/labwc"

# --- Hearth's session, login screen and first start
install -m755 "$repo/hosts/linux/session/nimbus-session" "$repo/hosts/linux/session/nimbus-mode" "$root/bin/"
mkdir -p "$root/usr/libexec/nimbus" && install -m755 "$repo/hosts/linux/session/nimbus-watchdog" "$root/usr/libexec/nimbus/"
install -m755 "$ses/nimbus-autologin" "$root/usr/libexec/nimbus/nimbus-autologin"
for f in hearth-greeter hearth-session-start hearth-greeter-pad hearth-admin; do [ -f "$root/usr/libexec/nimbus/$f" ] || install -m755 "$repo/os/system_files/usr/libexec/nimbus/$f" "$root/usr/libexec/nimbus/"; done
install -m755 "$ses/hearth-greeter-start" "$ses/hearth-stage" "$ses/hearth-stage-screens" "$root/usr/libexec/hearth/"
rm -rf "$root/usr/share/hearth/stage" "$root/usr/share/hearth/first-start"
cp -a "$ses/stage" "$root/usr/share/hearth/stage"
mkdir -p "$root/usr/share/hearth/greeter" "$root/usr/share/sddm/themes" "$root/usr/share/wayland-sessions"
cp -a "$repo/os/system_files/usr/share/hearth/greeter/." "$root/usr/share/hearth/greeter/"
cp -a "$root/usr/share/hearth/greeter" "$root/usr/share/hearth/first-start"; cp "$ses"/first-start/*.qml "$root/usr/share/hearth/first-start/"
rm -rf "$root/usr/share/hearth/files-missing"; mkdir -p "$root/usr/share/hearth/files-missing"; cp "$ses"/files-missing/*.qml "$root/usr/share/hearth/greeter/Theme.qml" "$root/usr/share/hearth/files-missing/"
cp -a "$repo/os/system_files/usr/share/sddm/themes/hearth" "$root/usr/share/sddm/themes/"
sed 's#^Exec=.*#Exec=/bin/hearth-session /usr/bin/nimbus-session#; /^TryExec=/d' "$repo/hosts/linux/session/nimbus.desktop" > "$root/usr/share/wayland-sessions/nimbus.desktop"
mkdir -p "$root/etc/hearth/user-services" "$root/usr/lib/tmpfiles.d"
cp "$here"/services/user/dbus.service "$root/etc/hearth/user-services/"
# The rest of what starts with your session comes after its message bus.
for f in "$root"/etc/hearth/user-services/*.service; do [ "$(basename "$f")" = dbus.service ] || grep -q '^after *=' "$f" || printf 'after = dbus\n' >> "$f"; done
printf 'd /var/lib/hearth-greeter 0750 greeter greeter -\nd /var/lib/polkit 0700 polkitd polkitd -\nd /run/lock 1777 root root -\nd /tmp/.X11-unix 1777 root root -\nd /tmp/.ICE-unix 1777 root root -\n' > "$root/usr/lib/tmpfiles.d/hearth-signin.conf"

# --- bash is /bin/bash and /bin/sh: nimbus-session, Mantel's helpers and Steam's scripts are written for it. brush stays as brush.
ln -sf bash "$root/bin/sh"
[ -f "$root/etc/profile" ] || printf '# Every sign-in shell\nexport PATH=/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin\n[ -n "$BASH" ] && [ -r /etc/bash.bashrc ] && . /etc/bash.bashrc\nfor f in /etc/profile.d/*.sh; do [ -r "$f" ] && . "$f"; done; unset f\n' > "$root/etc/profile"
# --- the few programs that run as root for whoever starts them, each asking PAM or polkit first
ses_suid() {
  for b in sudo su passwd chsh chfn newgrp gpasswd unix_chkpwd pkexec newuidmap newgidmap mount umount fusermount3; do [ -f "$root/bin/$b" ] && [ ! -L "$root/bin/$b" ] && chmod 4755 "$root/bin/$b"; done
  for f in "$root/usr/lib/polkit-1/polkit-agent-helper-1"; do [ -f "$f" ] && chmod 4755 "$f"; done
  :
}
ses_suid
echo "::notice title=Signing in::Firebox $(du -h "$root/usr/libexec/hearth/firebox" | cut -f1), labwc $(du -h "$root/bin/labwc" | cut -f1), Xwayland $(du -h "$root/bin/Xwayland" | cut -f1), logind $(du -sh "$root/usr/lib/elogind" | cut -f1), PAM $(du -sh "$root/usr/lib/security" | cut -f1), greetd and sudo $(du -ch "$root"/bin/{greetd,agreety,sudo,su,visudo} | tail -1 | cut -f1)"

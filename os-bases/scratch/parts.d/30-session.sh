# Signing in and the session (README: "Signing in and the session"): PAM, accounts, udev, logind, polkit, sudo, greetd,
# Xwayland, and the window managers Firebox and stock labwc. Sourced by build.sh with $root, $sys, $out, $here and cbuild.
ses="$here/session"; repo="$here/../.."
sstrip="$out/toolchain/bin/x86_64-hearth-linux-gnu-strip"
srel="$out/target/x86_64-unknown-linux-musl/release"
[ -e "$root/usr/bin" ] || ln -sfn ../bin "$root/usr/bin"
[ -e "$root/usr/sbin" ] || ln -sfn ../bin "$root/usr/sbin"
mkdir -p "$root"/{var/{log,cache,spool,tmp},opt,usr/local,usr/lib/hearth,usr/libexec/hearth,usr/share/hearth,etc/{hearth,pam.d,sudoers.d,security,polkit-1/rules.d,nimbus},dev/{pts,shm}}
# a source checked against its recorded sha256, unpacked in $out/src-session/<name>
ses_get() {
  local v u s f d="$out/src-session/$1"
  read -r _ v u s < <(grep "^$1 " "$ses/sources.list")
  mkdir -p "$out/downloads" "$out/src-session"; f="$out/downloads/$1-$v.tar.gz"
  [ -f "$f" ] || curl -fsSL --retry 5 --retry-all-errors -o "$f" "$u"
  local got; got="$(sha256sum "$f" | cut -d' ' -f1)"
  if [ "$s" = first ]; then echo "::notice title=Not checked yet::$1 $v sha256 $got (write it into session/sources.list)" >&2
  elif [ "$s" != "$got" ]; then echo "error: $1 isn't what was recorded (sha256 $got, recorded $s)" >&2; exit 1; fi
  rm -rf "$d"; mkdir -p "$d"; tar xf "$f" -C "$d" --strip-components=1; echo "$d"
}

# --- Hearth's own (init/src/bin): the login screen's runner, what's around your desktop, accounts, systemctl's shape
for b in hearth-ctl hearth-login hearth-session hearth-people hearth-syslog; do install -m755 "$srel/$b" "$root/bin/$b"; done
for n in systemctl journalctl systemd-run systemd-cat; do ln -sf hearth-ctl "$root/bin/$n"; done
for n in poweroff reboot halt shutdown; do ln -sf ../bin/hearth-ctl "$root/sbin/$n"; ln -sf hearth-ctl "$root/bin/$n"; ln -sf /bin/hearth-ctl "$root/usr/lib/hearth/$n"; done

# --- programs from the C groundwork
for b in udevadm udevd loginctl elogind-inhibit pkexec pkaction pkcheck pkttyagent useradd userdel usermod groupadd groupdel groupmod groupmems gpasswd passwd chpasswd chage chsh chfn newgrp \
  newuidmap newgidmap vipw pwck grpck unix_chkpwd unix_update mkhomedir_helper pam_timestamp_check faillock getfacl setfacl Xwayland xkbcomp cvt dbus-run-session dbus-update-activation-environment dbus-launch bash seatd; do
  f=""; for d in bin sbin lib/udev libexec; do [ -f "$sys/usr/$d/$b" ] && f="$sys/usr/$d/$b" && break; done
  if [ -n "$f" ]; then rm -f "$root/bin/$b"; install -m755 "$f" "$root/bin/$b"; "$sstrip" "$root/bin/$b" 2>/dev/null || true; else echo "::warning title=Signing in::$b isn't in the C groundwork"; fi
done
for b in udevd udevadm loginctl pkexec unix_chkpwd useradd chpasswd dbus-run-session bash Xwayland; do [ -x "$root/bin/$b" ] || { echo "error: $b isn't in the system"; exit 1; }; done
[ -x "$root/bin/elogind-inhibit" ] && ln -sf elogind-inhibit "$root/bin/systemd-inhibit"
cp -a "$sys"/usr/lib/*.so* "$root/usr/lib/"
for d in security udev elogind polkit-1; do rm -rf "$root/usr/lib/$d"; [ -d "$sys/usr/lib/$d" ] && cp -a "$sys/usr/lib/$d" "$root/usr/lib/"; done
find "$root/usr/lib/security" -name '*.la' -delete -o -name '*.a' -delete
cp -a "$sys"/usr/share/dbus-1/. "$root/usr/share/dbus-1/"
mkdir -p "$root/usr/share/polkit-1/rules.d" && cp -a "$sys"/usr/share/polkit-1/. "$root/usr/share/polkit-1/"
cp -a "$sys"/etc/security/. "$root/etc/security/" 2>/dev/null || true
[ -d "$sys/etc/udev" ] && cp -a "$sys/etc/udev" "$root/etc/"
# udev's rules: Hearth's own beside eudev's and elogind's; its list of known devices is made ready to read here.
mkdir -p "$root/usr/lib/udev/rules.d" && cp "$repo"/os/system_files/usr/lib/udev/rules.d/*.rules "$root/usr/lib/udev/rules.d/"
"$sys/usr/lib/ld-linux-x86-64.so.2" --library-path "$sys/usr/lib" "$sys/usr/bin/udevadm" hwdb --update --root="$root" || echo "::warning title=Signing in::udev's list of known devices wasn't made"
if [ -s "$root/etc/udev/hwdb.bin" ]; then mv "$root/etc/udev/hwdb.bin" "$root/usr/lib/udev/hwdb.bin"; rm -rf "$root/etc/udev/hwdb.d" "$root/usr/lib/udev/hwdb.d"; fi
# hearth-init starts these, not the message bus.
rm -f "$root"/usr/share/dbus-1/system-services/{org.freedesktop.login1,org.freedesktop.PolicyKit1}.service
rm -rf "$root/usr/lib/systemd/system/polkit.service"

# --- their settings
rm -f "$root"/etc/pam.d/*; install -m644 "$ses"/pam.d/* "$root/etc/pam.d/"
mkdir -p "$root/etc/elogind"; install -m644 "$ses/logind.conf" "$root/etc/elogind/logind.conf"
install -m440 "$ses/sudoers" "$root/etc/sudoers"
install -m644 "$repo"/os/system_files/usr/share/polkit-1/rules.d/*.rules "$root/usr/share/polkit-1/rules.d/"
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
sed -i -E 's/^((video|render|input):[^:]*:[^:]*:)(.*)$/\1\3,greeter/; s/:,greeter$/:greeter/' "$root/etc/group"
# nobody here has a password: root's and the stand-in's are locked
awk -F: '{print $1":!:20000::::::"}' "$root/etc/passwd" > "$root/etc/shadow"; chmod 600 "$root/etc/shadow"
awk -F: 'seen[$1]++{print "error: two accounts called " $1; bad=1} id[$3]++{print "error: two accounts with number " $3; bad=1} END{exit bad}' "$root/etc/passwd"
awk -F: 'seen[$1]++{print "error: two groups called " $1; bad=1} id[$3]++{print "error: two groups with number " $3; bad=1} END{exit bad}' "$root/etc/group"

# --- greetd (signs people in) and sudo-rs, both Rust, on Hearth's PAM
if [ ! -x "$out/ses-bin/greetd" ] || [ ! -x "$out/ses-bin/sudo" ]; then
  mkdir -p "$out/ses-bin"
  g="$(ses_get greetd)"; s="$(ses_get sudo-rs)"
  for m in "$g" "$s"; do
    BINDGEN_EXTRA_CLANG_ARGS="--sysroot=$sys -I$sys/usr/include" cbuild "$m/Cargo.toml" --locked > "$out/ses-$(basename "$m").log" 2>&1 || { echo "error: $(basename "$m") didn't build:"; grep -B2 -A12 -E '^error' "$out/ses-$(basename "$m").log" | head -60 || tail -30 "$out/ses-$(basename "$m").log"; exit 1; }
  done
  for b in greetd agreety; do install -m755 "$out/target-c/$CT/release/$b" "$out/ses-bin/$b"; done
  for b in sudo su visudo; do install -m755 "$out/target-c/$CT/release/$b" "$out/ses-bin/$b"; done
  "$sstrip" "$out"/ses-bin/{greetd,agreety,sudo,su,visudo}
fi
install -m755 "$out"/ses-bin/{greetd,agreety,sudo,su,visudo} "$root/bin/"

# --- the window managers: Firebox (hosts/firebox) as .github/scripts/firebox-build.sh builds it, and stock labwc, the way out
# when Firebox can't run. Each with its own wlroots inside; built again only when their source changes.
ses_wm() { # source folder, program, more settings
  local d="$1" b="$2"; shift 2
  (cd "$d" && rm -rf build && env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR meson setup build --cross-file "$out/meson-cross.ini" --buildtype=release --prefix=/usr --libdir=lib --default-library=static --wrap-mode=default \
    -Dman-pages=disabled -Dnls=disabled -Dxwayland=enabled -Dwlroots:examples=false -Dwlroots:renderers=gles2 -Dwlroots:backends=drm,libinput -Dwlroots:session=enabled -Dwlroots:xwayland=enabled -Dwlroots:werror=false "$@" > setup.log 2>&1 \
    || { echo "error: $b's meson setup failed:"; grep -iE 'ERROR|found: NO' setup.log | tail -12; tail -15 setup.log; exit 1; }
   env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR ninja -C build > ninja.log 2>&1 || { echo "error: $b didn't build:"; grep -E -A8 'error:|FAILED:|undefined reference' ninja.log | grep -vE '^/.*hearth-g(cc|\+\+) ' | head -60; exit 1; }) || exit 1
  install -m755 "$d/build/$b" "$out/ses-bin/$b"; "$sstrip" "$out/ses-bin/$b"
  for w in "$d"/subprojects/*/.git; do echo "$b was built with $(basename "$(dirname "$w")") $(git -C "$(dirname "$w")" describe --tags --always 2>/dev/null)"; done
}
want="$( (cd "$repo" && find hosts/firebox -type f -exec sha1sum {} + | sort; cat "$ses/sources.list" "$out/meson-cross.ini"; declare -f ses_wm) | sha1sum | cut -c1-16)"
if [ "$(cat "$out/ses-bin/wm-built-from" 2>/dev/null)" != "$want" ]; then
  rm -rf "$out/src-session/firebox"; mkdir -p "$out/src-session"; cp -a "$repo/hosts/firebox" "$out/src-session/firebox"
  ses_wm "$out/src-session/firebox" firebox --force-fallback-for=wlroots-0.20,scenefx-0.5 -Dscenefx:examples=false -Dscenefx:werror=false
  l="$(ses_get labwc)"
  # Its wlroots: the same one Firebox's build fetched.
  rm -rf "$l/subprojects/wlroots"; cp -a "$out/src-session/firebox/subprojects/wlroots" "$l/subprojects/wlroots"
  ses_wm "$l" labwc --force-fallback-for=wlroots-0.20
  echo "$want" > "$out/ses-bin/wm-built-from"
fi
install -m755 "$out/ses-bin/firebox" "$root/usr/libexec/hearth/firebox"
install -m755 "$out/ses-bin/labwc" "$root/bin/labwc"

# --- Hearth's session, login screen and first start
install -m755 "$repo/hosts/linux/session/nimbus-session" "$repo/hosts/linux/session/nimbus-mode" "$root/bin/"
mkdir -p "$root/usr/libexec/nimbus" && install -m755 "$repo/hosts/linux/session/nimbus-watchdog" "$root/usr/libexec/nimbus/"
install -m755 "$ses/nimbus-autologin" "$root/usr/libexec/nimbus/nimbus-autologin"
for f in hearth-greeter hearth-session-start hearth-greeter-pad hearth-admin; do [ -f "$root/usr/libexec/nimbus/$f" ] || install -m755 "$repo/os/system_files/usr/libexec/nimbus/$f" "$root/usr/libexec/nimbus/"; done
install -m755 "$ses/hearth-greeter-start" "$ses/hearth-stage" "$root/usr/libexec/hearth/"
rm -rf "$root/usr/share/hearth/stage" "$root/usr/share/hearth/first-start"
cp -a "$ses/stage" "$root/usr/share/hearth/stage"
mkdir -p "$root/usr/share/hearth/greeter" "$root/usr/share/sddm/themes" "$root/usr/share/wayland-sessions"
cp -a "$repo/os/system_files/usr/share/hearth/greeter/." "$root/usr/share/hearth/greeter/"
cp -a "$root/usr/share/hearth/greeter" "$root/usr/share/hearth/first-start"; cp "$ses"/first-start/*.qml "$root/usr/share/hearth/first-start/"
cp -a "$repo/os/system_files/usr/share/sddm/themes/hearth" "$root/usr/share/sddm/themes/"
sed 's#^Exec=.*#Exec=/bin/hearth-session /usr/bin/nimbus-session#; /^TryExec=/d' "$repo/hosts/linux/session/nimbus.desktop" > "$root/usr/share/wayland-sessions/nimbus.desktop"
mkdir -p "$root/etc/hearth/user-services" "$root/usr/lib/tmpfiles.d"
cp "$here"/services/user/dbus.service "$root/etc/hearth/user-services/"
# The rest of what starts with your session comes after its message bus.
for f in "$root"/etc/hearth/user-services/*.service; do [ "$(basename "$f")" = dbus.service ] || grep -q '^after *=' "$f" || printf 'after = dbus\n' >> "$f"; done
printf 'd /var/lib/hearth-greeter 0750 greeter greeter -\nd /var/lib/polkit 0700 polkitd polkitd -\nd /run/lock 1777 root root -\nd /tmp/.X11-unix 1777 root root -\nd /tmp/.ICE-unix 1777 root root -\n' > "$root/usr/lib/tmpfiles.d/hearth-session.conf"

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
echo "::notice title=Signing in::Firebox $(du -h "$root/usr/libexec/hearth/firebox" | cut -f1), labwc $(du -h "$root/bin/labwc" | cut -f1), Xwayland $(du -h "$root/bin/Xwayland" | cut -f1), logind $(du -sh "$root/usr/lib/elogind" | cut -f1), udev $(du -sh "$root/usr/lib/udev" | cut -f1), PAM $(du -sh "$root/usr/lib/security" | cut -f1), greetd and sudo $(du -ch "$root"/bin/{greetd,agreety,sudo,su,visudo} | tail -1 | cut -f1)"

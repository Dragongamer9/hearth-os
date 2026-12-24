# The system's services (services/README.md): the network, Bluetooth, sound, battery, time, language, name, drives, firewall.
# Sourced by build.sh with $root (the system's folder), $sys (the C groundwork), $out, $here.
svc="$here/services"; svc_before="$(du -sm "$root" | cut -f1)"
# shellcheck disable=SC1091
. "$svc/downloads.sh"
warn() { echo "::warning title=Services::$1"; }
# A download checked against its recorded sha256 ("first": its first run, printed to be written here).
svc_get() { # url sha256 file
  mkdir -p "$out/downloads"
  [ -f "$out/downloads/$3" ] || curl -fsSL --retry 5 --retry-all-errors -o "$out/downloads/$3" "$1"
  local got; got="$(sha256sum "$out/downloads/$3" | cut -d' ' -f1)"
  [ "$2" = first ] && { echo "::notice title=Not checked yet::$3 sha256 $got (write it into parts.d/20-services.sh)"; return 0; }
  [ "$2" = "$got" ] || { echo "error: $3 isn't what was recorded (sha256 $got, recorded $2)"; exit 1; }
}

# --- Hearth's own: hearth-sys (one static file, many names). Its tests first.
cargo test -q --manifest-path "$svc/hearth-sys/Cargo.toml" --target-dir "$out/target-test" -- --test-threads=1
cargo build --release --manifest-path "$svc/hearth-sys/Cargo.toml" --target x86_64-unknown-linux-musl --target-dir "$out/target"
install -Dm755 "$out/target/x86_64-unknown-linux-musl/release/hearth-sys" "$root/bin/hearth-sys"
for n in timedatectl localectl hostnamectl powerprofilesctl brightnessctl udisksctl busctl ufw resolvectl avahi-browse hearth-find; do ln -sf hearth-sys "$root/bin/$n"; done
# .local names for every program: the C library loads this (Rust, on Hearth's glibc).
cargo test -q --manifest-path "$svc/nss-hearth/Cargo.toml" --target-dir "$out/target-test"
cbuild "$svc/nss-hearth/Cargo.toml"
install -Dm644 "$out/target-c/$CT/release/libnss_hearth.so" "$root/usr/lib/libnss_hearth.so.2"
# Keeping the clock right: ntpd-rs (Rust).
if [ ! -x "$out/ntpd-rs/bin/ntp-daemon" ]; then
  cargo install ntpd --version "$NTPD_RS" --locked --root "$out/ntpd-rs" --target x86_64-unknown-linux-musl --bin ntp-daemon
fi
install -Dm755 "$out/ntpd-rs/bin/ntp-daemon" "$root/bin/ntp-daemon"
install -Dm644 "$svc/data/ntp.toml" "$root/etc/ntpd-rs/ntp.toml"

# --- programs from the C groundwork. /usr/bin and /usr/sbin are /bin here.
mkdir -p "$root/usr/share/dbus-1/system.d" "$root/usr/share/polkit-1/actions" "$root/usr/libexec" "$root/usr/share"
[ -e "$root/usr/bin" ] || ln -sfn ../bin "$root/usr/bin"
[ -e "$root/usr/sbin" ] || ln -sfn ../bin "$root/usr/sbin"

strip="$out/toolchain/bin/x86_64-hearth-linux-gnu-strip"
for b in openssl curl nft ip ss iw ping tracepath nmcli nm-online NetworkManager wpa_supplicant wpa_cli dnsmasq bluetoothctl upower \
  pactl pacat pw-cat pw-metadata pw-mon pw-link pw-loopback spa-inspect locale getent gdbus lsblk blkid findmnt losetup rfkill mount umount fsck wipefs sfdisk hwclock dmesg logger partx blockdev \
  mkfs.fat fsck.fat fatlabel mkfs.exfat fsck.exfat exfatlabel mkntfs ntfslabel ntfsfix btrfs mkfs.btrfs smartctl \
  cupsd lp lpstat cancel lpadmin lpinfo lpoptions lpq lpr lprm cupsaccept cupsreject cupsenable cupsdisable cupsctl cupsfilter ippeveprinter ipptool; do
  f=""; for d in bin sbin; do [ -e "$sys/usr/$d/$b" ] && f="$sys/usr/$d/$b" && break; done
  if [ -n "$f" ]; then install -m755 "$(readlink -f "$f")" "$root/bin/$b"; "$strip" "$root/bin/$b" 2>/dev/null || true; else warn "$b isn't in the C groundwork"; fi
done
for n in mkfs.vfat:mkfs.fat fsck.vfat:fsck.fat mkfs.ntfs:mkntfs; do ln -sf "${n#*:}" "$root/bin/${n%:*}"; done
for n in pw-play pw-record pw-dsdplay; do ln -sf pw-cat "$root/bin/$n"; done
for n in paplay parecord; do ln -sf pacat "$root/bin/$n"; done
ln -sf pipewire "$root/bin/pipewire-pulse"
# OpenSSL's old ciphers, loaded only by who asks: Wi-Fi at work signs in with MS-CHAP, which needs them.
[ -d "$sys/usr/lib/ossl-modules" ] && cp -a "$sys/usr/lib/ossl-modules" "$root/usr/lib/"
for d in bluetooth upowerd nm-dispatcher nm-dhcp-helper nm-daemon-helper nm-priv-helper; do [ -e "$sys/usr/libexec/$d" ] && cp -a "$sys/usr/libexec/$d" "$root/usr/libexec/"; done
[ -d "$sys/usr/lib/NetworkManager" ] && cp -a "$sys/usr/lib/NetworkManager" "$root/usr/lib/"
# Libraries again: build.sh copied them before; the same files.
cp -a "$sys"/usr/lib/*.so* "$root/usr/lib/"
[ -d "$sys/usr/lib/pulseaudio" ] && cp -a "$sys/usr/lib/pulseaudio" "$root/usr/lib/"   # pactl's own library
# Many programs look for the message bus and the rest in /var/run, its old name.
mkdir -p "$root/var"; [ -e "$root/var/run" ] || ln -sfn ../run "$root/var/run"
for d in terminfo zoneinfo iproute2 alsa alsa-card-profile spa-0.2; do [ -d "$sys/usr/share/$d" ] && cp -a "$sys/usr/share/$d" "$root/usr/share/"; done
cp -a "$sys"/usr/share/dbus-1/. "$root/usr/share/dbus-1/"
[ -d "$sys/usr/share/polkit-1/actions" ] && cp -a "$sys"/usr/share/polkit-1/actions/. "$root/usr/share/polkit-1/actions/"
[ -d "$sys/usr/share/smartmontools" ] && cp -a "$sys/usr/share/smartmontools" "$root/usr/share/"
[ -d "$sys/etc/UPower" ] && cp -a "$sys/etc/UPower" "$root/etc/"
# hearth-init starts the services, not the message bus.
rm -f "$root"/usr/share/dbus-1/system-services/{org.freedesktop.NetworkManager,org.freedesktop.nm_dispatcher,org.freedesktop.nm_priv_helper,org.bluez,org.freedesktop.UPower,fi.w1.wpa_supplicant1}.service "$root/usr/share/dbus-1/services/org.bluez.obex.service"
install -m644 "$svc/data/fun.hearth.System1.conf" "$root/usr/share/dbus-1/system.d/"
install -m644 "$svc/data/fun.hearth.System1.policy" "$root/usr/share/polkit-1/actions/"

# --- NetworkManager's settings, with Hearth's own (Wi-Fi power saving off)
install -Dm644 "$svc/data/NetworkManager.conf" "$root/etc/NetworkManager/NetworkManager.conf"
mkdir -p "$root/usr/lib/NetworkManager/conf.d" && cp "$here/../../os/system_files/usr/lib/NetworkManager/conf.d/"*.conf "$root/usr/lib/NetworkManager/conf.d/"
ln -sfn /run/NetworkManager/resolv.conf "$root/etc/resolv.conf"
printf 'passwd: files\ngroup: files\nshadow: files\nhosts: files hearth [NOTFOUND=return] dns\nnetworks: files\nprotocols: files\nservices: files\n' > "$root/etc/nsswitch.conf"
[ -f /etc/services ] && cp /etc/services /etc/protocols "$root/etc/"
mkdir -p "$root/usr/share/pipewire/pipewire-pulse.conf.d" && cp "$here/../../os/system_files/usr/share/pipewire/pipewire-pulse.conf.d/"*.conf "$root/usr/share/pipewire/pipewire-pulse.conf.d/"

# --- printing: CUPS's filters, printers' ways in (backends) and settings. Only its own socket; ends when it's idle; network
# printers are found by hearth-find when somebody looks (SNMP, which shouts at the whole network, is left out).
if [ -d "$sys/usr/lib/cups" ]; then
  rm -rf "$root/usr/lib/cups"; cp -a "$sys/usr/lib/cups" "$root/usr/lib/"; rm -f "$root/usr/lib/cups/backend/snmp" "$root"/usr/lib/cups/cgi-bin/* 2>/dev/null || true
  find "$root/usr/lib/cups" -type f -exec "$strip" {} \; 2>/dev/null || true
  printf '#!/bin/sh\n# Printers on the home network that need no driver (hearth-sys: mdns.rs). ipp and ipps print to them.\nexec /bin/hearth-find "$@"\n' > "$root/usr/lib/cups/backend/hearth"; chmod 755 "$root/usr/lib/cups/backend/hearth"
  mkdir -p "$root/usr/share/cups" "$root/etc/cups/ppd"; for d in mime usb banners data charsets ppdc ppd; do [ -d "$sys/usr/share/cups/$d" ] && cp -a "$sys/usr/share/cups/$d" "$root/usr/share/cups/"; done
  { grep -vE '^(Listen|Port|Browsing|WebInterface|LogLevel|IdleExitTimeout|DefaultShared) ' "$sys/etc/cups/cupsd.conf.default"; printf '%s\n' 'Listen /run/cups/cups.sock' 'Browsing No' 'DefaultShared No' 'WebInterface No' 'LogLevel warn' 'IdleExitTimeout 60'; } > "$root/etc/cups/cupsd.conf"
  cp "$sys/etc/cups/cups-files.conf.default" "$root/etc/cups/cups-files.conf"; [ -f "$root/etc/cups/snmp.conf" ] || : > "$root/etc/cups/snmp.conf"
  ! grep -qE '^(Port|Listen (localhost|\*|[0-9]))' "$root/etc/cups/cupsd.conf" || { echo "error: CUPS would listen on the network"; exit 1; }
  grep -q '^lp:' "$root/etc/passwd" || printf 'lp:x:7:7:Printing:/var/spool/cups:/bin/false\n' >> "$root/etc/passwd"
  grep -q '^lp:' "$root/etc/group" || printf 'lp:x:7:hearth\n' >> "$root/etc/group"
else warn "CUPS isn't in the C groundwork: no printing"; fi

# --- certificates: Mozilla's list, as curl.se packs it; where programs look for it
svc_get "$CACERT_URL" "$CACERT_SHA" cacert.pem
mkdir -p "$root/etc/ssl/certs" "$root/etc/pki/tls/certs"
cp "$out/downloads/cacert.pem" "$root/etc/ssl/certs/ca-certificates.crt"; chmod 644 "$root/etc/ssl/certs/ca-certificates.crt"
[ -f "$sys/etc/ssl/openssl.cnf" ] && cp "$sys/etc/ssl/openssl.cnf" "$root/etc/ssl/"
ln -sf certs/ca-certificates.crt "$root/etc/ssl/cert.pem"
ln -sf /etc/ssl/certs/ca-certificates.crt "$root/etc/pki/tls/certs/ca-bundle.crt"
(cd "$root/etc/ssl/certs" && awk '/BEGIN CERTIFICATE/{n++} n{print > sprintf("ca-%03d.pem", n)}' ca-certificates.crt && openssl rehash . 2>/dev/null)
[ "$(find "$root/etc/ssl/certs" -name '*.0' | wc -l)" -gt 100 ] || { echo "error: the certificates didn't unpack"; exit 1; }

# --- choices: in /etc (hearth-init keeps its changes on the data partition); UTC until a time zone is picked. The firewall's are
# in /var/lib/hearth/system.
ln -sfn ../usr/share/zoneinfo/UTC "$root/etc/localtime"
ln -sfn /var/lib/hearth/system/ufw "$root/etc/ufw"
mkdir -p "$root/etc/default"; ln -sfn /var/lib/hearth/system/ufw-default "$root/etc/default/ufw"; ln -sfn ../locale.conf "$root/etc/default/locale"

# --- languages: American English and a few more, made with the build machine's localedef (the same glibc) from Hearth's own sources
if [ -d "$sys/usr/share/i18n/locales" ]; then
  mkdir -p "$root/usr/lib/locale" "$root/usr/share/i18n/locales"
  have="$(localedef --prefix="$root" --list-archive 2>/dev/null || true)"   # the qt part makes these and more: not twice
  for l in en_US en_GB en_CA es_US es_MX fr_CA fr_FR de_DE; do
    grep -qx "$l.utf8" <<< "$have" && continue
    I18NPATH="$sys/usr/share/i18n" localedef --prefix="$root" -i "$l" -f UTF-8 "$l.UTF-8" || [ $? -eq 1 ] || { echo "error: $l couldn't be made"; exit 1; }
    cp "$sys/usr/share/i18n/locales/$l" "$root/usr/share/i18n/locales/"   # their names, for Settings
  done
  [ -s "$root/usr/lib/locale/locale-archive" ] || { echo "error: no locale-archive"; exit 1; }
else warn "glibc's i18n sources aren't in the sysroot: only C.UTF-8"; fi

# --- users of their own, and nobody
svc_user() { grep -q "^$1:" "$root/etc/passwd" || printf '%s:x:%s:%s:%s:/:/bin/false\n' "$1" "$2" "$2" "$3" >> "$root/etc/passwd"; grep -q "^${4:-$1}:" "$root/etc/group" || printf '%s:x:%s:\n' "${4:-$1}" "$2" >> "$root/etc/group"; }
svc_user ntp 87 "Keeping the clock right"; svc_user nobody 65534 Nobody nogroup
grep -q '^netdev:' "$root/etc/group" || printf 'netdev:x:86:hearth\n' >> "$root/etc/group"
# What the session starts as you.
mkdir -p "$root/etc/hearth/user-services" && cp "$svc"/user/*.service "$root/etc/hearth/user-services/"
# For the checks only: a pretend Bluetooth card (small, and it does nothing by itself).
mkdir -p "$root/usr/lib/hearth-test"; [ -d "$sys/usr/lib/hearth-test" ] && cp -a "$sys"/usr/lib/hearth-test/. "$root/usr/lib/hearth-test/"
cp "$svc"/test/*.sh "$root/usr/lib/hearth-test/"
# ...and a small disc image to open and close (1 MB, nearly nothing packed).
rm -f "$out/stick-test.img"; truncate -s 1M "$out/stick-test.img" && mkfs.vfat -n "TEST IMAGE" "$out/stick-test.img" >/dev/null && printf 'Hello from an image' > "$out/hello-test.txt" && mcopy -i "$out/stick-test.img" "$out/hello-test.txt" ::hello.txt && cp "$out/stick-test.img" "$root/usr/lib/hearth-test/stick.img"
echo "::notice title=Services::in the system: $(cd "$root/bin" && ls hearth-sys ntp-daemon NetworkManager wpa_supplicant nft bluetoothctl upower pactl pw-cat 2>/dev/null | tr '\n' ' ')· $(( $(du -sm "$root" | cut -f1) - svc_before )) MB added · languages $(du -h "$root/usr/lib/locale/locale-archive" 2>/dev/null | cut -f1), time zones $(du -sh "$root/usr/share/zoneinfo" 2>/dev/null | cut -f1)"

# The system's services (services/README.md): the network, Bluetooth, sound, battery, time, language, name, drives, firewall.
# Sourced by build.sh with $root (the system's folder), $sys (the C groundwork), $out, $here.
svc="$here/services"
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
for n in timedatectl localectl hostnamectl powerprofilesctl brightnessctl udisksctl busctl ufw; do ln -sf hearth-sys "$root/bin/$n"; done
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
for b in openssl curl nft ip ss iw ping tracepath nmcli NetworkManager wpa_supplicant wpa_cli dnsmasq bluetoothctl btmgmt upower \
  pactl pacat pw-cat pw-metadata pw-mon pw-link pw-loopback spa-inspect locale getent gdbus lsblk blkid findmnt losetup rfkill mount umount fsck wipefs sfdisk hwclock dmesg; do
  f=""; for d in bin sbin; do [ -e "$sys/usr/$d/$b" ] && f="$sys/usr/$d/$b" && break; done
  if [ -n "$f" ]; then install -m755 "$(readlink -f "$f")" "$root/bin/$b"; "$strip" "$root/bin/$b" 2>/dev/null || true; else warn "$b isn't in the C groundwork"; fi
done
for n in pw-play pw-record pw-dsdplay; do ln -sf pw-cat "$root/bin/$n"; done
for n in paplay parecord; do ln -sf pacat "$root/bin/$n"; done
ln -sf pipewire "$root/bin/pipewire-pulse"
for d in bluetooth upowerd nm-dispatcher nm-dhcp-helper nm-daemon-helper nm-priv-helper; do [ -e "$sys/usr/libexec/$d" ] && cp -a "$sys/usr/libexec/$d" "$root/usr/libexec/"; done
[ -d "$sys/usr/lib/NetworkManager" ] && cp -a "$sys/usr/lib/NetworkManager" "$root/usr/lib/"
# Libraries again: build.sh copied them before; the same files.
cp -a "$sys"/usr/lib/*.so* "$root/usr/lib/"
for d in terminfo zoneinfo iproute2 alsa; do [ -d "$sys/usr/share/$d" ] && cp -a "$sys/usr/share/$d" "$root/usr/share/"; done
cp -a "$sys"/usr/share/dbus-1/. "$root/usr/share/dbus-1/"
[ -d "$sys/usr/share/polkit-1/actions" ] && cp -a "$sys"/usr/share/polkit-1/actions/. "$root/usr/share/polkit-1/actions/"
[ -d "$sys/etc/UPower" ] && cp -a "$sys/etc/UPower" "$root/etc/"
# hearth-init starts the services, not the message bus.
rm -f "$root"/usr/share/dbus-1/system-services/{org.freedesktop.NetworkManager,org.freedesktop.nm_dispatcher,org.freedesktop.nm_priv_helper,org.bluez,org.freedesktop.UPower,fi.w1.wpa_supplicant1}.service "$root/usr/share/dbus-1/services/org.bluez.obex.service"
install -m644 "$svc/data/fun.hearth.System1.conf" "$root/usr/share/dbus-1/system.d/"
install -m644 "$svc/data/fun.hearth.System1.policy" "$root/usr/share/polkit-1/actions/"

# --- NetworkManager's settings, with Hearth's own (Wi-Fi power saving off)
install -Dm644 "$svc/data/NetworkManager.conf" "$root/etc/NetworkManager/NetworkManager.conf"
mkdir -p "$root/usr/lib/NetworkManager/conf.d" && cp "$here/../../os/system_files/usr/lib/NetworkManager/conf.d/"*.conf "$root/usr/lib/NetworkManager/conf.d/"
ln -sfn /run/NetworkManager/resolv.conf "$root/etc/resolv.conf"
printf 'passwd: files\ngroup: files\nshadow: files\nhosts: files dns\nnetworks: files\nprotocols: files\nservices: files\n' > "$root/etc/nsswitch.conf"
[ -f /etc/services ] && cp /etc/services /etc/protocols "$root/etc/"
mkdir -p "$root/usr/share/pipewire/pipewire-pulse.conf.d" && cp "$here/../../os/system_files/usr/share/pipewire/pipewire-pulse.conf.d/"*.conf "$root/usr/share/pipewire/pipewire-pulse.conf.d/"

# --- certificates: Mozilla's list, as curl.se packs it; where programs look for it
svc_get "$CACERT_URL" "$CACERT_SHA" cacert.pem
mkdir -p "$root/etc/ssl/certs" "$root/etc/pki/tls/certs"
cp "$out/downloads/cacert.pem" "$root/etc/ssl/certs/ca-certificates.crt"; chmod 644 "$root/etc/ssl/certs/ca-certificates.crt"
[ -f "$sys/etc/ssl/openssl.cnf" ] && cp "$sys/etc/ssl/openssl.cnf" "$root/etc/ssl/"
ln -sf certs/ca-certificates.crt "$root/etc/ssl/cert.pem"
ln -sf /etc/ssl/certs/ca-certificates.crt "$root/etc/pki/tls/certs/ca-bundle.crt"
(cd "$root/etc/ssl/certs" && awk '/BEGIN CERTIFICATE/{n++} n{print > sprintf("ca-%03d.pem", n)}' ca-certificates.crt && openssl rehash . 2>/dev/null)
[ "$(find "$root/etc/ssl/certs" -name '*.0' | wc -l)" -gt 100 ] || { echo "error: the certificates didn't unpack"; exit 1; }

# --- choices on the data partition: /etc leads there (hearth-sys writes them; a missing one means the default)
for f in localtime hostname locale.conf vconsole.conf machine-info ufw; do rm -rf "$root/etc/$f"; ln -sfn "/var/lib/hearth/system/$f" "$root/etc/$f"; done
mkdir -p "$root/etc/default"; ln -sfn /var/lib/hearth/system/ufw-default "$root/etc/default/ufw"; ln -sfn /var/lib/hearth/system/locale.conf "$root/etc/default/locale"

# --- languages: American English and a few more, made with the build machine's localedef (the same glibc) from Hearth's own sources
if [ -d "$sys/usr/share/i18n/locales" ]; then
  mkdir -p "$root/usr/lib/locale" "$root/usr/share/i18n/locales"
  for l in en_US en_GB en_CA es_US es_MX fr_CA fr_FR de_DE; do
    I18NPATH="$sys/usr/share/i18n" localedef --prefix="$root" -i "$l" -f UTF-8 "$l.UTF-8" || [ $? -eq 1 ] || { echo "error: $l couldn't be made"; exit 1; }
    cp "$sys/usr/share/i18n/locales/$l" "$root/usr/share/i18n/locales/"   # their names, for Settings
  done
  [ -s "$root/usr/lib/locale/locale-archive" ] || { echo "error: no locale-archive"; exit 1; }
else warn "glibc's i18n sources aren't in the sysroot: only C.UTF-8"; fi

# --- firmware: Intel laptops' sound (SOF, signed by Intel), and which Wi-Fi channels each country allows
svc_get "$SOF_URL" "$SOF_SHA" sof-bin.tar.gz
fw="$root/lib/firmware"; mkdir -p "$fw/intel" "$out/sof" && rm -rf "$out"/sof/* && tar xf "$out/downloads/sof-bin.tar.gz" -C "$out/sof" --strip-components=1
for d in sof sof-tplg sof-ace-tplg sof-ipc4 sof-ipc4-lib sof-ipc4-tplg; do [ -e "$out/sof/$d" ] && rm -rf "$fw/intel/$d" && cp -a "$out/sof/$d" "$fw/intel/"; done
# Packed (xz) as the kernel reads it; links follow their files.
find "$fw/intel"/sof* -type f ! -name '*.xz' -print0 | xargs -0 -r -P"$(nproc)" xz --check=crc32 --lzma2=dict=2MiB
find "$fw/intel"/sof* -type l | while read -r l; do t="$(readlink "$l")"; [ -d "$(dirname "$l")/$t" ] && continue; case "$t" in *.xz) ;; *) ln -sf "$t.xz" "$l.xz"; rm -f "$l" ;; esac; done
svc_get "$REGDB_URL" "$REGDB_SHA" wireless-regdb.tar.xz
tar xf "$out/downloads/wireless-regdb.tar.xz" -C "$fw" --strip-components=1 --wildcards '*/regulatory.db' '*/regulatory.db.p7s'

# --- users of their own, and nobody
printf 'ntp:x:87:87:Keeping the clock right:/:/bin/false\nnobody:x:65534:65534:Nobody:/:/bin/false\n' >> "$root/etc/passwd"
printf 'ntp:x:87:\nnetdev:x:86:hearth\nnogroup:x:65534:\n' >> "$root/etc/group"
# What the session starts as you.
mkdir -p "$root/etc/hearth/user-services" && cp "$svc"/user/*.service "$root/etc/hearth/user-services/"
# For the checks only: a pretend Bluetooth card (small, and it does nothing by itself).
mkdir -p "$root/usr/lib/hearth-test"; [ -d "$sys/usr/lib/hearth-test" ] && cp -a "$sys"/usr/lib/hearth-test/. "$root/usr/lib/hearth-test/"
cp "$svc"/test/*.sh "$root/usr/lib/hearth-test/"
# ...and a small disc image to open and close (1 MB, nearly nothing packed).
rm -f "$out/stick-test.img"; truncate -s 1M "$out/stick-test.img" && mkfs.vfat -n "TEST IMAGE" "$out/stick-test.img" >/dev/null && printf 'Hello from an image' > "$out/hello-test.txt" && mcopy -i "$out/stick-test.img" "$out/hello-test.txt" ::hello.txt && cp "$out/stick-test.img" "$root/usr/lib/hearth-test/stick.img"
echo "::notice title=Services::in the system: $(cd "$root/bin" && ls hearth-sys ntp-daemon NetworkManager wpa_supplicant nft bluetoothctl upower pactl pw-cat 2>/dev/null | tr '\n' ' ')· languages $(du -h "$root/usr/lib/locale/locale-archive" 2>/dev/null | cut -f1), time zones $(du -sh "$root/usr/share/zoneinfo" 2>/dev/null | cut -f1), sound firmware $(du -shc "$fw"/intel/sof* 2>/dev/null | tail -1 | cut -f1)"

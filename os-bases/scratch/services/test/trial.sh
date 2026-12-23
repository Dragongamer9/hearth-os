#!/usr/bin/env bash
# Puts today's hearth-init, session files and services part over an unpacked system and packs it again (OUT/root, OUT/sysroot).
# For trying the services part without building everything: trial.sh OUT
set -euo pipefail
out="$1"; here="$(cd "$(dirname "$0")/../.." && pwd)"; root="$out/root"; sys="$out/sysroot"; CT=x86_64-unknown-linux-gnu; r="$root"; s="$here"
cbuild() { local m="$1"; shift; CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$out/bin/hearth-gcc" RUSTFLAGS="-L native=$sys/usr/lib" cargo build --release --manifest-path "$m" --target $CT --target-dir "$out/target-c" "$@"; }
cargo build -q --release --manifest-path "$here/init/Cargo.toml" --target x86_64-unknown-linux-musl --target-dir "$out/target"
t="$out/target/x86_64-unknown-linux-musl/release"
cp "$t/hearth-init" "$r/init"; for b in ctl login session people syslog drives devices; do cp "$t/hearth-$b" "$r/bin/"; done
install -m755 "$s"/session/{hearth-greeter-start,hearth-stage} "$r/usr/libexec/hearth/"; install -m755 "$s/session/nimbus-autologin" "$r/usr/libexec/nimbus/"; install -m755 "$s"/../../hosts/linux/session/{nimbus-session,nimbus-mode} "$r/bin/"
cp -a "$s/session/stage/." "$r/usr/share/hearth/stage/"; cp "$s"/session/first-start/*.qml "$r/usr/share/hearth/first-start/"
install -m644 "$s"/session/pam.d/* "$r/etc/pam.d/"; install -m644 "$s/session/logind.conf" "$r/etc/elogind/"
# (the earlier run's window managers looked for keyboards in the build machine's folder)
for f in "$r/usr/libexec/hearth/hearth-greeter-start" "$r/bin/nimbus-session"; do grep -q XKB_CONFIG_ROOT "$f" || sed -i '2i export XKB_CONFIG_ROOT=/usr/share/X11/xkb' "$f"; done
cp "$here"/services/*.service "$r/etc/hearth/services/"
# shellcheck disable=SC1091
. "$here/parts.d/20-services.sh"
chmod 4755 "$r/bin/mount" "$r/bin/umount"
cp "$here"/checks.d/*.sh "$r/usr/share/hearth/checks.d/"; chmod 755 "$r"/usr/share/hearth/checks.d/*.sh
for c in "$r"/usr/share/hearth/checks.d/*.sh; do case "$(basename "$c")" in 2*) ;; *) rm "$c" ;; esac; done
(cd "$r" && find . | cpio -o -H newc --quiet -R 0:0 | gzip -4) > "$out/initramfs.cpio.gz"; ls -la "$out/initramfs.cpio.gz"

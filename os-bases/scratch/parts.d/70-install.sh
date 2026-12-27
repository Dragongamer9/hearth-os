# Installing, updating and starting up: hearth-install, hearth-part, the disk tools, the time zones, what each part of
# this system is (parts.json: hearth-update compares the Store's updates with it), and the key updates are signed with.
rs="$out/target/x86_64-unknown-linux-musl/release"
cp "$rs/hearth-install" "$rs/hearth-move" "$rs/hearth-recovery" "$rs/hearth-part" "$root/bin/"
for p in e2fsck mke2fs tune2fs resize2fs e4defrag; do cp "$sys/usr/libexec/hearth-disk/$p" "$root/bin/$p"; done
cp "$sys/usr/libexec/hearth-disk/mke2fs.conf" "$root/etc/mke2fs.conf"
mkdir -p "$root/usr/share/zoneinfo" && cp -a "$sys/usr/share/zoneinfo/." "$root/usr/share/zoneinfo/"
[ -e "$root/etc/localtime" ] || [ -L "$root/etc/localtime" ] || ln -s ../usr/share/zoneinfo/UTC "$root/etc/localtime"
# Where Hearth's own apps and the installer screens look for these two on the Debian edition.
mkdir -p "$root/usr/libexec/hearth" "$root/usr/libexec/nimbus"
ln -sfn /bin/hearth-part "$root/usr/libexec/hearth/hearth-part"
ln -sfn /bin/hearth-install "$root/usr/libexec/nimbus/hearth-install"
[ -e "$root/etc/shadow" ] || { printf 'root:!*:::::::\n' > "$root/etc/shadow"; chmod 600 "$root/etc/shadow"; }
# The Debian edition's homes are /var/home/NAME: a PC that moved from it has that written down in many places (Steam's libraries, Flatpak).
mkdir -p "$root/var"; [ -e "$root/var/home" ] || ln -sfn ../home "$root/var/home"
# Which kinds of partition for people's files this system opens (init/src/held.rs): one that can't open a PC's is never put on it.
mkdir -p "$root/usr/share/hearth"; printf 'ext4\nbtrfs\n' > "$root/usr/share/hearth/files-kinds"
# Which Hearth OS this is, for the Store: its own ("scratch"), so nothing built for Debian is ever put in. Not a version
# number: the owner picks those.
mkdir -p "$root/usr/share/nimbus" "$root/usr/share/hearth/store"
[ -s "$root/usr/share/nimbus/version" ] || echo scratch > "$root/usr/share/nimbus/version"
cp "$here/../../os/system_files/usr/share/hearth/store/catalog-key.pub" "$root/usr/share/hearth/store/"
ver() { cat "$here"/recipes/list "$here"/recipes/list.d/*.list 2>/dev/null | awk -v n="$1" '$1==n{print $2; exit}'; }
python3 - "$(cat "$out/kernel-version")" "$(ver mesa)" "$(sed -n 's/^GLIBC_VER=\([0-9.]*\).*/\1/p' "$here/toolchain.sh" | head -1)" > "$root/usr/share/hearth/parts.json" <<'PY'
import json, sys
print(json.dumps({k: v for k, v in zip(("kernel", "mesa", "glibc"), sys.argv[1:]) if v}))
PY
echo "::notice title=Parts::$(cat "$root/usr/share/hearth/parts.json")"
# The installer's screens (the USB stick's start: hearth.installer=1).
cbuild "$here/install/app/Cargo.toml"
cp "$out/target-c/$CT/release/hearth-install-app" "$root/bin/"

# Hearth Recovery on the stick (hearth.recovery=1): the Debian edition's own screen, driven by this Hearth's engine (init/src/recovery.rs).
mkdir -p "$root/usr/share/hearth-recovery" "$root/usr/libexec/hearth-recovery"; rm -rf "$root/usr/share/hearth-recovery/ui"
cp -r "$here/../../os/recovery/src/ui" "$root/usr/share/hearth-recovery/"; install -m755 "$here/../../os/recovery/src/recovery-pad" "$root/usr/libexec/hearth-recovery/"
ln -sfn /bin/hearth-recovery "$root/usr/libexec/hearth-recovery/hearth-recovery"

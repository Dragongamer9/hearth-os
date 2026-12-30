#!/usr/bin/env bash
# For the quick workflows: this branch's own start-up programs and files in a system another run built.   todays-programs.sh OUT
set -euo pipefail
s="$(cd "$(dirname "$0")/.." && pwd)"; out="$(realpath "$1")"; r="$out/root"; t=target/x86_64-unknown-linux-musl/release
rustup target add x86_64-unknown-uefi x86_64-unknown-linux-musl >/dev/null 2>&1
cargo build -q --release --manifest-path "$s/init/Cargo.toml" --target x86_64-unknown-linux-musl --target-dir target
cargo build -q --release --manifest-path "$s/boot/Cargo.toml" --target x86_64-unknown-uefi --target-dir target
sudo cp $t/hearth-init "$r/init"
# (the installer's screens take a while to build: only for the test that uses them)
if [ -n "${INSTALLER:-}" ]; then
  sudo apt-get install -y -qq libwayland-dev libxkbcommon-dev pkg-config >/dev/null; cargo build -q --release --manifest-path "$s/install/app/Cargo.toml" --target-dir target-app; sudo cp target-app/release/hearth-install-app "$r/bin/hearth-install-app"
fi
# (the log's keeper took hearth-syslog's place: a system built before that has neither its program nor its service)
sudo install -m755 $t/hearth-log "$r/bin/hearth-log"; sudo install -m644 "$s/services/syslog.service" "$r/etc/hearth/services/syslog.service"
for b in "$t"/hearth-*; do n=$(basename "$b"); if [ -x "$b" ] && [ -f "$b" ] && { [ -e "$r/bin/$n" ] || [[ " hearth-move hearth-recovery " = *" $n "* ]]; }; then sudo cp "$b" "$r/bin/$n"; echo "today's $n"; fi; done
cargo build -q --release --manifest-path "$s/games/tools/Cargo.toml" --target x86_64-unknown-linux-musl --target-dir target; sudo cp $t/hearth-steam "$r/bin/hearth-steam"; sudo install -m644 "$s/services/user/steam.service" "$r/etc/hearth/user-services/steam.service"
sudo mkdir -p "$r/usr/games"; sudo ln -sfn /bin/hearth-steam "$r/usr/games/steam"
for f in "$s"/session/pam.d/*; do sudo install -m644 "$f" "$r/etc/pam.d/$(basename "$f")"; done
sudo mkdir -p "$r/var" "$r/usr/share/hearth-recovery" "$r/usr/libexec/hearth-recovery"; [ -e "$r/var/home" ] || sudo ln -sfn ../home "$r/var/home"
sudo cp -r "$s/../../os/recovery/src/ui" "$r/usr/share/hearth-recovery/"; sudo install -m755 "$s/../../os/recovery/src/recovery-pad" "$r/usr/libexec/hearth-recovery/"
# (the drives with a place of their own: apps/HOME-SERVER.md)
sudo install -Dm644 "$s/services/server-finish.service" "$r/etc/hearth/services/server-finish.service"; sudo install -m644 "$s/services/move-list.service" "$r/etc/hearth/services/"
sudo install -m755 "$s/../../hosts/linux/desktop/shell/hearth-home-server" "$r/usr/share/nimbus/desktop/shell/hearth-home-server"; sudo install -m755 "$s/../../os/system_files/usr/libexec/nimbus/hearth-home-server-helper" "$r/usr/libexec/nimbus/hearth-home-server-helper"
# Mantel, the page for files that can't be opened, and who may pick which Hearth starts (tests.d/87, 89)
sudo cp -r "$s"/../../hosts/linux/desktop/shell/. "$r/usr/share/nimbus/desktop/shell/"; sudo mkdir -p "$r/usr/share/hearth/files-missing" "$r/usr/share/backgrounds/hearth"
sudo cp "$s"/session/files-missing/*.qml "$s/../../os/system_files/usr/share/hearth/greeter/Theme.qml" "$r/usr/share/hearth/files-missing/"; sudo install -m755 "$s/session/hearth-greeter-start" "$r/usr/libexec/hearth/hearth-greeter-start"
sudo install -m644 "$s/services/greeter-pad.service" "$r/etc/hearth/services/greeter-pad.service"; sudo install -m755 "$s/../../os/system_files/usr/libexec/nimbus/hearth-greeter-pad" "$r/usr/libexec/nimbus/hearth-greeter-pad"
sudo install -m644 "$s/session/49-hearth-move.rules" "$r/usr/share/polkit-1/rules.d/49-hearth-move.rules"
if [ -f "$s/services/data-drives.service" ]; then sudo mkdir -p "$r/var/mnt" "$r/etc/hearth/services"; sudo install -m644 "$s/services/data-drives.service" "$r/etc/hearth/services/"; fi
cp target/x86_64-unknown-uefi/release/hearth-boot.efi "$out/boot/BOOTX64.EFI"; touch "$out/initramfs.cpio.gz"; df -h . | tail -1
for b in hearth-move hearth-recovery hearth-install hearth-update; do
  [ -x "$r/bin/$b" ] || { echo "::error title=Today's programs::$b isn't in the system: built: $(ls $t | grep '^hearth-' | grep -v '\.d$' | tr '\n' ' '); bin: $(ls -ld "$r/bin")"; exit 1; }; done

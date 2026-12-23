#!/usr/bin/env bash
# Builds the from-scratch Hearth base's first step: the kernel from kernel.org's source, hearth-init and uutils
# (Rust, static), packed into a start-up image. Runs on GitHub (scratch-base.yml), not on a computer here.
#   build.sh OUT_DIR
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
out="$(realpath -m "${1:-$here/out}")"
mkdir -p "$out"
KERNEL="$(awk '$1=="version"{print $2}' "$here/kernel.config")"
UUTILS="${UUTILS:-}"   # empty: the newest on crates.io (written down in the build notes)
BRUSH="${BRUSH:-}"
jobs="$(nproc)"

echo "::group::Kernel $KERNEL"
want="$(cat "$here/kernel.config" "$here/devices/kernel-config.sh" | sha256sum | cut -c1-16)"
if [ ! -f "$out/bzImage" ] || [ "$(cat "$out/kernel-built-from" 2>/dev/null)" != "$want" ]; then
  major="${KERNEL%%.*}"
  cd "$out"
  curl -fsSLO "https://cdn.kernel.org/pub/linux/kernel/v${major}.x/linux-${KERNEL}.tar.xz"
  curl -fsSLO "https://cdn.kernel.org/pub/linux/kernel/v${major}.x/sha256sums.asc"
  # The download must match kernel.org's published checksum.
  grep " linux-${KERNEL}.tar.xz\$" sha256sums.asc | sha256sum -c -
  tar xf "linux-${KERNEL}.tar.xz"
  cd "linux-${KERNEL}"
  # The switches (kernel.config), and what of them this kernel doesn't have or didn't keep on.
  "$here/devices/kernel-config.sh" "$here/kernel.config" "$out/kernel-switches"
  echo "::notice title=Kernel switches::$(awk 'BEGIN{ORS="%0A"} {print}' "$out/kernel-switches")"
  make -s -j"$jobs" bzImage modules
  cp arch/x86/boot/bzImage "$out/bzImage"
  # The drivers (modules), with the lists hearth-init reads (modules.dep, modules.alias), stripped.
  rm -rf "$out/modules"
  make -s INSTALL_MOD_PATH="$out/modules" INSTALL_MOD_STRIP=1 modules_install
  rm -f "$out"/modules/lib/modules/*/build "$out"/modules/lib/modules/*/source
  echo "::notice title=Kernel::$(find "$out/modules" -name '*.ko*' | wc -l) drivers as modules, $(du -sh "$out/modules" | cut -f1)"
  # What a driver built apart (Nvidia's own) needs of this kernel: headers and the symbols' list. Never the signing key.
  rm -rf "$out/kernel-devel"; mkdir -p "$out/kernel-devel"
  if CC=gcc HOSTCC=gcc MAKE=make srctree=. SRCARCH=x86 scripts/package/install-extmod-build "$out/kernel-devel" >/dev/null 2>"$out/kernel-devel.log"; then
    find "$out/kernel-devel" -name '*.pem' -delete
    echo "::notice title=Kernel::kernel-devel for drivers built apart: $(du -sh "$out/kernel-devel" | cut -f1)"
  else echo "::warning title=Kernel::no kernel-devel: $(tail -3 "$out/kernel-devel.log" | tr '\n' ' ')"; rm -rf "$out/kernel-devel"; fi
  echo "$KERNEL" > "$out/kernel-version"
  echo "$want" > "$out/kernel-built-from"
  cd "$out" && rm -rf "linux-${KERNEL}" "linux-${KERNEL}.tar.xz" sha256sums.asc
fi
echo "::endgroup::"

echo "::group::hearth-init (Rust)"
cargo build --release --manifest-path "$here/init/Cargo.toml" --target x86_64-unknown-linux-musl --target-dir "$out/target"
echo "::endgroup::"

echo "::group::uutils coreutils (Rust)"
if [ ! -x "$out/uutils/bin/coreutils" ]; then
  ver=()
  [ -n "$UUTILS" ] && ver=(--version "$UUTILS")
  # Every command a Unix system has (df, id, whoami and the rest), in uutils' set for static (musl) builds.
  cargo install coreutils "${ver[@]}" --locked --features feat_os_unix_musl --root "$out/uutils" --target x86_64-unknown-linux-musl
fi
"$out/uutils/bin/coreutils" --version | head -1 | tee "$out/uutils-version"
echo "::endgroup::"

echo "::group::brush, the shell (Rust)"
if [ ! -x "$out/brush/bin/brush" ]; then
  ver=()
  [ -n "$BRUSH" ] && ver=(--version "$BRUSH")
  cargo install brush-shell "${ver[@]}" --locked --root "$out/brush" --target x86_64-unknown-linux-musl
fi
"$out/brush/bin/brush" --version | head -1 | tee "$out/brush-version"
echo "::endgroup::"

echo "::group::hearth-boot, the boot loader (Rust, UEFI)"
cargo build --release --manifest-path "$here/boot/Cargo.toml" --target x86_64-unknown-uefi --target-dir "$out/target"
mkdir -p "$out/boot"
cp "$out/target/x86_64-unknown-uefi/release/hearth-boot.efi" "$out/boot/BOOTX64.EFI"
ls -la "$out/boot/BOOTX64.EFI"
echo "::endgroup::"

echo "::group::hearth-splash, the start-up screen (Rust, KMS)"
cargo build --release --manifest-path "$here/splash/Cargo.toml" --target x86_64-unknown-linux-musl --target-dir "$out/target"
echo "::endgroup::"

sys="$out/sysroot"
# Rust programs on the C groundwork: linked by Hearth's GCC to Hearth's glibc and the C libraries' shared copies (the
# graphics programs must be: Mesa loads its drivers while running). hearth-init, the tools and the shell above stay
# single static files (musl inside), so starting the PC never depends on a library being there.
CT=x86_64-unknown-linux-gnu
cbuild() { # Cargo.toml, more cargo arguments
  local manifest="$1"; shift
  CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$out/bin/hearth-gcc" \
  RUSTFLAGS="-L native=$sys/usr/lib" \
  PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_SYSROOT_DIR="$sys" PKG_CONFIG_LIBDIR="$sys/usr/lib/pkgconfig:$sys/usr/share/pkgconfig" \
  CC_x86_64_unknown_linux_gnu="$out/bin/hearth-gcc" CXX_x86_64_unknown_linux_gnu="$out/bin/hearth-g++" \
  AR_x86_64_unknown_linux_gnu="$out/toolchain/bin/x86_64-hearth-linux-gnu-ar" \
  cargo build --release --manifest-path "$manifest" --target $CT --target-dir "$out/target-c" "$@"
}
echo "::group::hearth-inputcheck (Rust, on the C groundwork: libinput, xkbcommon)"
if [ -f "$sys/usr/lib/libinput.so" ]; then
  cbuild "$here/inputcheck/Cargo.toml"
else
  echo "::warning title=hearth-inputcheck::not built: there's no $sys/usr/lib/libinput.so ($(ls "$sys/usr/lib" 2>/dev/null | tr '\n' ' '))"
fi
echo "::endgroup::"

echo "::group::Firehold, Hearth's compositor (Rust, Smithay), and hearth-hello, the first window"
if [ -f "$sys/usr/lib/libgbm.so" ] && [ -f "$sys/usr/lib/libseat.so" ]; then
  # On the screens (DRM/KMS, libinput, libseat). XWayland is built in (its code is Rust) but not started yet.
  # Without "egl" (smithay/use_system_lib): Firehold speaks Wayland in Rust only, apps hand it pictures through
  # linux-dmabuf, and nothing of ours links the C libwayland (only Mesa does, for apps that use OpenGL or Vulkan).
  cbuild "$here/../../hosts/firehold-comp/Cargo.toml" --no-default-features --features udev,xwayland
  cbuild "$here/hello/Cargo.toml"
  # Mantel in Rust, the desktop (iced: drawn with wgpu where there's a graphics card, tiny-skia where there isn't).
  cbuild "$here/../../archive/hosts/mantel-rs/Cargo.toml"
  # Hearth Files (iced) and its file work in Rust (hearth-files-rs: the Python one's twin; there's no Python here).
  cbuild "$here/../../hosts/hearth-files-rs/Cargo.toml"
  if ! cbuild "$here/../../hosts/hearth-ui/Cargo.toml" -p hearth-files-app > "$out/files-app.log" 2>&1; then
    { grep -B2 -A14 -E '^error' "$out/files-app.log" || tail -30 "$out/files-app.log"; } | head -80 | awk 'BEGIN{ORS="%0A"} {print}' | sed 's/^/::warning title=Hearth Files didn'"'"'t build::/'; echo
  fi
  # Hearth's other apps in Rust (the owner, Dec 7, after starting it on his laptop: "no apps"). Each that builds goes
  # in; one that doesn't is said and left out.
  for app in hearth-settings-app hearth-task-manager hearth-notes hearth-resmon-app hearth-store hearth-capture-app; do
    if ! cbuild "$here/../../hosts/hearth-ui/Cargo.toml" -p "$app" > "$out/app-$app.log" 2>&1; then
      { grep -B2 -A14 -E '^error' "$out/app-$app.log" || tail -30 "$out/app-$app.log"; } | head -60 | awk 'BEGIN{ORS="%0A"} {print}' | sed "s/^/::warning title=$app didn't build::/"; echo
    fi
  done
else
  echo "::warning title=Firehold::not built: Mesa's gbm or libseat isn't in the C groundwork yet"
fi
echo "::endgroup::"

echo "::group::Start-up image"
root="$out/root"
rm -rf "$root"
mkdir -p "$root"/{bin,dev,proc,sys,run,tmp,root,home/hearth,etc/hearth/services,boot/efi,var/hearth}
cp "$out/target/x86_64-unknown-linux-musl/release/hearth-init" "$root/init"
cp "$out/target/x86_64-unknown-linux-musl/release/hearth-update" "$root/bin/hearth-update"
cp "$out/target/x86_64-unknown-linux-musl/release/hearth-drives" "$root/bin/hearth-drives"
cp "$out/target/x86_64-unknown-linux-musl/release/hearth-splash" "$root/bin/hearth-splash"
# The C groundwork's data and its checker: keyboard layouts, libinput's device notes.
if [ -x "$out/target-c/$CT/release/hearth-inputcheck" ]; then
  cp "$out/target-c/$CT/release/hearth-inputcheck" "$root/bin/"
  mkdir -p "$root/usr/share/X11"
  xkb="$sys/usr/share/X11/xkb"; [ -d "$xkb" ] || xkb="$sys/usr/share/xkeyboard-config-2"
  cp -aL "$xkb" "$root/usr/share/X11/xkb"
  [ -d "$sys/usr/share/libinput" ] && cp -a "$sys/usr/share/libinput" "$root/usr/share/"
  # glibc, libgcc_s, libstdc++ and the C libraries' shared copies, all in /usr/lib; /lib64 is the same folder, and
  # glibc's loader is where every Linux program asks for it (/lib64/ld-linux-x86-64.so.2).
  mkdir -p "$root/lib" "$root/usr/lib"
  cp -a "$sys"/usr/lib/*.so* "$root/usr/lib/"
  ln -sfn usr/lib "$root/lib64"
  ln -sf ../usr/lib/ld-linux-x86-64.so.2 "$root/lib/ld-linux-x86-64.so.2"
  test -e "$root/lib64/ld-linux-x86-64.so.2" && test -e "$root/usr/lib/libc.so.6"
fi
# Firehold, the first window, Mesa's drivers, seatd and a font for the titles.
rel="$out/target-c/$CT/release"
if [ -x "$rel/firehold-comp" ] && [ -x "$rel/hearth-hello" ]; then
  cp "$rel/firehold-comp" "$rel/hearth-hello" "$root/bin/"
  # Hearth's mark for hearth-hello, made from its one source (os/branding/hearth-logo.svg).
  mkdir -p "$root/usr/share/hearth"
  rsvg-convert -w 200 -h 200 "$here/../../os/branding/hearth-logo.svg" -o "$root/usr/share/hearth/hearth-logo.png"
  # Mantel and its pictures, icons and wallpapers (the QML Mantel's folder, which it shares).
  if [ -x "$rel/hearth-mantel" ]; then
    cp "$rel/hearth-mantel" "$root/bin/"
    mkdir -p "$root/usr/share/nimbus/desktop/shell"
    cp -a "$here/../../hosts/linux/desktop/shell/images" "$here/../../hosts/linux/desktop/shell/icons" "$root/usr/share/nimbus/desktop/shell/"
  fi
  # Firehold's keys: the Windows ones (desktop/rc.xml).
  mkdir -p "$root/usr/share/hearth/desktop" && cp "$here/desktop/rc.xml" "$root/usr/share/hearth/desktop/rc.xml"
  # Hearth Files: the window, and hearth-files (Rust) where it looks for it (the shell folder, as on Debian).
  if [ -x "$rel/hearth-files-app" ]; then
    cp "$rel/hearth-files-app" "$root/bin/"
    mkdir -p "$root/usr/share/nimbus/desktop/shell" "$root/usr/share/nimbus/desktop/theme"
    cp "$rel/hearth-files" "$root/usr/share/nimbus/desktop/shell/hearth-files"
    cp "$here/../../hosts/linux/desktop/theme/palettes.json" "$root/usr/share/nimbus/desktop/theme/"
  fi
  # Hearth's apps that built, each with its entry for Mantel's app menu and dock (/usr/share/applications).
  icons=/usr/share/nimbus/desktop/shell/icons
  mkdir -p "$root/usr/share/applications"
  entry() { # binary, name, icon, categories
    [ -x "$root/bin/$1" ] || return 0
    printf '[Desktop Entry]\nType=Application\nName=%s\nExec=/bin/%s\nIcon=%s\nCategories=%s\nStartupWMClass=%s\n' "$2" "$1" "$3" "$4" "$1" > "$root/usr/share/applications/$1.desktop"
  }
  for b in hearth-settings-app hearth-task-manager hearth-notes-app hearth-resmon-app hearth-store-app hearth-capture-app; do
    [ -x "$rel/$b" ] && cp "$rel/$b" "$root/bin/"
  done
  entry hearth-files-app "Hearth Files" "$icons/folder-accent.svg" "System;FileManager;"
  entry hearth-settings-app "Settings" "$icons/gear-accent.svg" "Settings;"
  entry hearth-store-app "Hearth Store" "$icons/store-accent.svg" "System;"
  entry hearth-task-manager "Task Manager" /usr/share/hearth/hearth-logo.png "System;Monitor;"
  entry hearth-resmon-app "Resource Monitor" /usr/share/hearth/hearth-logo.png "System;Monitor;"
  entry hearth-notes-app "Notes" /usr/share/hearth/hearth-logo.png "Utility;"
  entry hearth-capture-app "Capture" /usr/share/hearth/hearth-logo.png "Utility;"
  echo "::notice title=Apps::in the system: $(ls "$root/usr/share/applications" | sed 's/\.desktop//' | tr '\n' ' ')"
  "$out/toolchain/bin/x86_64-hearth-linux-gnu-strip" "$root/bin/firehold-comp"
  # The C libraries each one needs, for the log (Firehold and Mantel shouldn't need libwayland).
  for b in firehold-comp hearth-mantel hearth-hello hearth-files-app hearth-files; do
    [ -f "$root/bin/$b" ] || [ -f "$rel/$b" ] || continue
    f="$root/bin/$b"; [ -f "$f" ] || f="$rel/$b"
    echo "::notice title=$b links::$(readelf -d "$f" | sed -n 's/.*Shared library: \[\(.*\)\]/\1/p' | tr '\n' ' ')"
  done
  cp "$sys/usr/bin/seatd" "$root/bin/"
  [ -d "$sys/usr/lib/dri" ] && cp -a "$sys/usr/lib/dri" "$root/usr/lib/"
  [ -d "$sys/usr/lib/gbm" ] && cp -a "$sys/usr/lib/gbm" "$root/usr/lib/"
  [ -d "$sys/usr/share/drirc.d" ] && mkdir -p "$root/usr/share" && cp -a "$sys/usr/share/drirc.d" "$root/usr/share/"
  # Vulkan: the drivers' lists (icd.d: radv, anv), which the Vulkan loader reads to find them.
  [ -d "$sys/usr/share/vulkan" ] && mkdir -p "$root/usr/share" && cp -a "$sys/usr/share/vulkan" "$root/usr/share/"
  echo "::notice title=Graphics drivers::Vulkan: $(ls "$sys"/usr/share/vulkan/icd.d 2>/dev/null | tr '\n' ' ')· OpenGL: $(ls "$sys"/usr/lib/dri 2>/dev/null | sed 's/_dri.so//' | tr '\n' ' ')"
  font=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf
  [ -f "$font" ] && mkdir -p "$root/usr/share/fonts/truetype/dejavu" && cp "$font" "$root/usr/share/fonts/truetype/dejavu/"
  du -sh "$root/usr/lib" "$root/bin/firehold-comp"
fi
# What other people's apps stand on (recipes/list): the message bus, sound, fonts. Their programs, the parts they
# load while running, and their settings; /usr/bin is /bin here, for the ones that look there.
if [ -x "$sys/usr/bin/pipewire" ] || [ -x "$sys/usr/bin/dbus-daemon" ]; then
  for b in dbus-daemon dbus-send dbus-uuidgen pipewire wireplumber pw-cli pw-dump pw-top wpctl fc-cache fc-list fc-match; do
    [ -x "$sys/usr/bin/$b" ] && cp "$sys/usr/bin/$b" "$root/bin/"
  done
  mkdir -p "$root/usr/lib" "$root/usr/share" "$root/etc"
  for d in pipewire-0.3 spa-0.2 wireplumber-0.5 alsa-lib; do [ -d "$sys/usr/lib/$d" ] && cp -a "$sys/usr/lib/$d" "$root/usr/lib/"; done
  for d in pipewire wireplumber alsa dbus-1 fontconfig; do [ -d "$sys/usr/share/$d" ] && cp -a "$sys/usr/share/$d" "$root/usr/share/"; done
  for d in fonts dbus-1 pipewire; do [ -d "$sys/etc/$d" ] && cp -a "$sys/etc/$d" "$root/etc/"; done
  [ -e "$root/usr/bin" ] || ln -sfn ../bin "$root/usr/bin"
  # Each start gets its own machine id for now (the system is read-only; a kept one comes with the installer).
  ln -sfn /run/machine-id "$root/etc/machine-id"
  echo "::notice title=Sound, bus, fonts::in the system: $(cd "$root/bin" && ls dbus-daemon pipewire wireplumber wpctl fc-list 2>/dev/null | tr '\n' ' ')· $(du -sh "$root/usr/lib/pipewire-0.3" "$root/usr/lib/spa-0.2" 2>/dev/null | awk '{print $1}' | tr '\n' ' ')"
fi
# The drivers hearth-init loads by itself (init/src/modules.rs) and hearth-devices for what's plugged in later.
if [ -d "$out/modules/lib/modules" ]; then
  mkdir -p "$root/lib/modules" && cp -a "$out"/modules/lib/modules/* "$root/lib/modules/"
fi
cp "$out/target/x86_64-unknown-linux-musl/release/hearth-devices" "$root/bin/hearth-devices"
# The desktop on a normal start (init/src/bin/hearth-desktop.rs, services/desktop.service).
cp "$out/target/x86_64-unknown-linux-musl/release/hearth-desktop" "$root/bin/hearth-desktop"
# The kernel asks for some drivers itself (request_module: the sound card's codec, file systems) through
# /sbin/modprobe: hearth-devices answers to that name too.
mkdir -p "$root/sbin" && ln -sf ../bin/hearth-devices "$root/sbin/modprobe"
# Firmware: what graphics cards, Wi-Fi and Bluetooth chips load when their driver starts (the kernel reads
# /lib/firmware itself), from kernel.org's linux-firmware, checked against its published checksum; only the
# makers in firmware.list.
"$here/firmware.sh" "$out" "$root/lib/firmware"
cp "$out/uutils/bin/coreutils" "$root/bin/coreutils"
# One program, many names.
for cmd in $("$out/uutils/bin/coreutils" --list); do
  [ "$cmd" = "[" ] && continue
  ln -sf coreutils "$root/bin/$cmd"
done
cp "$out/brush/bin/brush" "$root/bin/brush"
ln -sf brush "$root/bin/sh"
ln -sf brush "$root/bin/bash"
# The terminal speaks C:\ (dir, copy, del, cd C:\..., D:): Hearth's Windows commands, with hearth-win (Rust) for the
# paths. Every interactive shell reads them (/etc/bash.bashrc; each person's .bashrc points there).
if [ -x "$rel/hearth-win" ]; then
  cp "$rel/hearth-win" "$root/bin/"
  mkdir -p "$root/usr/share/hearth/shell"
  cp "$here/../../os/system_files/usr/share/hearth/shell/windows-commands.bash" "$root/usr/share/hearth/shell/"
  printf '%s\n' '# Hearth from scratch: every interactive shell' '[ -r /usr/share/hearth/shell/windows-commands.bash ] && . /usr/share/hearth/shell/windows-commands.bash' > "$root/etc/bash.bashrc"
fi
# Users: root and the person (hearth).
printf 'root:x:0:0:root:/root:/bin/sh\nmessagebus:x:18:18:D-Bus:/run/dbus:/bin/false\nhearth:x:1000:1000:Hearth:/home/hearth:/bin/sh\n' > "$root/etc/passwd"
printf 'root:x:0:\nwheel:x:10:hearth\nmessagebus:x:18:\naudio:x:29:hearth\nvideo:x:44:hearth\ninput:x:104:hearth\nhearth:x:1000:\n' > "$root/etc/group"
# The network: the kernel asks for an address (ip=dhcp); QEMU's names server.
printf 'nameserver 10.0.2.3\n' > "$root/etc/resolv.conf"
printf '127.0.0.1 localhost\n127.0.1.1 hearth\n' > "$root/etc/hosts"
cp "$here"/services/*.service "$root/etc/hearth/services/"
# Hearth (C:)'s folders at the top, the Windows way (init/src/layout.rs): Users, Program Files, Games, Windows;
# Linux's own are hidden.
mkdir -p "$root/data" "$root/usr"
ln -sfn home "$root/Users"; ln -sfn data/apps "$root/Program Files"; ln -sfn data/games "$root/Games"; ln -sfn usr "$root/Windows"
# ProgramData: what apps share between people (Linux's /var/lib), hidden as on Windows.
mkdir -p "$root/var/lib"; ln -sfn var/lib "$root/ProgramData"
printf '%s\n' ProgramData bin boot data dev etc home init lib lib64 lost+found media mnt opt proc root run sbin srv sys tmp usr var > "$root/.hidden"
printf 'NAME="Hearth"\nID=hearth\nPRETTY_NAME="Hearth (from scratch, test)"\n' > "$root/etc/os-release"
# Each part of the system that isn't the base above: parts.d/NN-name.sh, run here with $root (the system's folder), $sys
# (what the C groundwork built), $out, $here and cbuild (a Rust program on the C groundwork).
for part in "$here"/parts.d/*.sh; do
  [ -f "$part" ] || continue
  echo "::endgroup::"; echo "::group::$(basename "$part" .sh)"
  # shellcheck disable=SC1090
  . "$part"
done
# The parts' own checks inside the running system (hearth-init runs them with hearth.test.parts=1).
if compgen -G "$here/checks.d/*.sh" >/dev/null; then
  mkdir -p "$root/usr/share/hearth/checks.d" && cp "$here"/checks.d/*.sh "$root/usr/share/hearth/checks.d/" && chmod 755 "$root"/usr/share/hearth/checks.d/*.sh
fi
(cd "$root" && find . | cpio -o -H newc --quiet | gzip -6) > "$out/initramfs.cpio.gz"
ls -la "$out/bzImage" "$out/initramfs.cpio.gz"
echo "::endgroup::"

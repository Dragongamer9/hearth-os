#!/bin/bash
# Turns Debian 13 "trixie" (Peppermint OS's base, prepared by os-bases/peppermint/Containerfile) into Hearth OS as
# a bootc image: "Hearth OS (Debian 13)", the main edition. Runs once, inside the image build.
# The Hearth parts follow os/build_files/build.sh (the Bazzite build) and os-bases/cachyos/build.sh as closely as
# possible; what's different is the base: apt instead of dnf/pacman, everything Bazzite already carried installed
# here, and the bootc layout bootcrew's debian-bootc uses. See docs/BASE-PEPPERMINT.md.
set -ouex pipefail

NVIDIA="${NVIDIA:-1}"
PEPPERMINT_DESKTOP="${PEPPERMINT_DESKTOP:-0}"
BPO=trixie-backports
export DEBIAN_FRONTEND=noninteractive
APT=(apt-get install -y --no-install-recommends -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold)
OPTIONAL_MISSING=()

have_pkg() { apt-cache show "$1" >/dev/null 2>&1; }
# Something nice to have that may not be in the repositories (or not under this name): install it if it's there,
# say so if not.
optional() {
  local p
  for p in "$@"; do
    if have_pkg "$p"; then "${APT[@]}" "$p" || OPTIONAL_MISSING+=("$p(failed)"); else OPTIONAL_MISSING+=("$p"); fi
  done
}
# What a package would bring with it, said before it's installed (the image check's notices): the new packages, their
# size, and a warning if that is a Plasma session or a login manager. Never stops the build.
pkg_cost() {
  local new kb s p
  have_pkg "$1" || return 0
  new=$(apt-get install -s "${APT[@]:3}" "$1" 2>/dev/null | awk '/^Inst /{print $2}' | tr '\n' ' ' || true)
  kb=0
  for p in $new; do s=$(apt-cache show "$p" 2>/dev/null | awk '/^Installed-Size:/{print $2; exit}' || true); kb=$((kb + ${s:-0})); done
  echo "::notice title=$1::$(echo $new | wc -w) new package(s), $((kb / 1024)) MB installed: $(echo "$new" | cut -c1-3000)" || true
  case " $new " in
    *" plasma-workspace "*|*" plasma-desktop "*|*" plasma-session"*|*" sddm "*|*" kde-plasma-desktop "*|*" plasma-workspace-wayland "*)
      echo "::warning title=$1::it brings a Plasma session or a login manager: $(echo "$new" | tr ' ' '\n' | grep -E '^(plasma|sddm|kde-plasma)' | tr '\n' ' ')";;
  esac
  return 0
}

# No services start during the build (there's no running system to start them in).
printf '#!/bin/sh\nexit 101\n' > /usr/sbin/policy-rc.d
chmod 755 /usr/sbin/policy-rc.d

apt-get update -y

# ------------------------------------------------------------------ ostree comes from the builder (newer than trixie's)
# The placeholder packages tell dpkg that libostree-1-1, ostree and ostree-boot are there (flatpak depends on
# libostree-1-1); holding them keeps trixie's older ostree from replacing the one bootc needs.
dpkg -i /hearth-debs/*.deb
apt-mark hold libostree-1-1 ostree ostree-boot
# The libraries the builder's programs (ostree, bootc, bootupd, Quickshell, RyzenAdj, HHD) link against.
mapfile -t BUILDER_DEPS < <(grep -v -e '^$' -e '^libostree-1-1$' /usr/share/hearth/builder-runtime-deps.txt)
"${APT[@]}" "${BUILDER_DEPS[@]}"
ldconfig
ostree --version
bootc --version

# ------------------------------------------------------------------ the system: kernel, firmware, boot pieces
# dracut before the kernel, so the kernel's hooks use it (and not initramfs-tools). Until Hearth's own dracut
# settings are copied in (with the system files, below), only "generic": the hooks' initramfs in /boot is thrown
# away, the real one is built at the end into /usr/lib/modules.
mkdir -p /etc/dracut.conf.d
echo 'hostonly="no"' > /etc/dracut.conf.d/00-hearth-build.conf
"${APT[@]}" dracut systemd systemd-sysv systemd-resolved systemd-timesyncd udev kmod dbus
# The kernel from trixie-backports: newer than trixie's 6.12, which handhelds need (ROG Ally / Ally X, Legion Go,
# Legion Go S, Steam Deck OLED, MSI Claw: input, audio and power fixes land in every release). Signed by Debian,
# so it boots with Secure Boot on. Headers: only for building Nvidia's module below.
"${APT[@]}" -t "$BPO" linux-image-amd64 linux-headers-amd64
# Firmware (non-free-firmware): graphics (AMD, Intel, Nvidia GSP), Wi-Fi/Bluetooth chips handhelds and PCs use,
# Intel/AMD sound (SOF: the Steam Deck, Legion Go, MSI Claw), Cirrus amplifiers (ROG Ally speakers), microcode.
"${APT[@]}" -t "$BPO" firmware-linux-free firmware-misc-nonfree firmware-amd-graphics firmware-intel-graphics \
  firmware-iwlwifi firmware-realtek firmware-atheros firmware-mediatek firmware-brcm80211 \
  firmware-intel-sound firmware-sof-signed firmware-cirrus amd64-microcode intel-microcode wireless-regdb || \
  "${APT[@]}" -t "$BPO" firmware-linux firmware-iwlwifi firmware-realtek firmware-atheros firmware-sof-signed \
    amd64-microcode intel-microcode wireless-regdb
optional firmware-nvidia-graphics firmware-libertas
KDIRS=(/usr/lib/modules/*/)
[ "${#KDIRS[@]}" -eq 1 ] || { echo "expected exactly one kernel, found: ${KDIRS[*]}"; exit 1; }
KVER=$(basename "${KDIRS[0]}")
# bootc and ostree look for the kernel next to its modules (Debian puts it in /boot, which the image doesn't keep).
# Newer Debian kernels already keep it there (/boot only links to it).
[ "/boot/vmlinuz-$KVER" -ef "/usr/lib/modules/$KVER/vmlinuz" ] || cp "/boot/vmlinuz-$KVER" "/usr/lib/modules/$KVER/vmlinuz"

"${APT[@]}" \
  ca-certificates curl less nano file sudo locales polkitd pkexec \
  util-linux fdisk parted gdisk efibootmgr btrfs-progs e2fsprogs xfsprogs dosfstools ntfs-3g exfatprogs \
  rsync cpio zstd skopeo podman pciutils usbutils lsof procps psmisc \
  network-manager wpasupplicant iw bluez bluez-obexd openssh-client \
  pipewire pipewire-audio pipewire-pulse pipewire-alsa pipewire-jack wireplumber libspa-0.2-bluetooth alsa-utils rtkit \
  upower udisks2 fwupd flatpak xdg-user-dirs xdg-utils \
  plymouth plymouth-themes \
  python3 python3-evdev python3-dbus python3-gi python3-yaml python3-rich python3-xlib python3-serial \
  python3-pyroute2 libusb-1.0-0 \
  shim-signed grub-efi-amd64-signed
# Settings 1.14: Thunderbolt and USB4 devices (bolt, Bluetooth & devices › Thunderbolt), OpenVPN files in Network &
# internet › VPN (NetworkManager's plugin), and the sound a notification can play (Settings › Notifications).
optional bolt network-manager-openvpn sound-theme-freedesktop
optional power-profiles-daemon fonts-inter fonts-noto-core fonts-noto-cjk fonts-noto-color-emoji fonts-liberation fonts-dejavu-core

# ------------------------------------------------------------------ graphics and Steam (AMD, Intel; Nvidia below)
# Mesa from trixie-backports with its 32-bit half (they must be the same version), then Steam (contrib) on top so
# its 32-bit dependencies agree. Steam's licence is accepted here (debconf), the way the Steam Deck ships it.
echo 'steam steam/question select I AGREE' | debconf-set-selections
echo 'steam steam/license note ' | debconf-set-selections
echo 'steam-installer steam/question select I AGREE' | debconf-set-selections
echo 'steam-installer steam/license note ' | debconf-set-selections
"${APT[@]}" -t "$BPO" \
  mesa-vulkan-drivers mesa-vulkan-drivers:i386 libgl1-mesa-dri libgl1-mesa-dri:i386 libglx-mesa0 libglx-mesa0:i386 \
  libegl-mesa0 libgbm1 mesa-va-drivers libvulkan1 libvulkan1:i386 vulkan-tools mesa-utils \
  intel-media-va-driver xwayland \
  steam-installer steam-devices
"${APT[@]}" -t "$BPO" gamescope mangohud mangoapp
# Debian puts games' programs in /usr/games, which isn't on every PATH (the session, the checks): link them.
for b in gamescope gamescopereaper gamescopestream gamescopectl mangoapp mangohud; do
  if [ -e "/usr/games/$b" ] && [ ! -e "/usr/bin/$b" ]; then ln -s "../games/$b" "/usr/bin/$b"; fi
done
command -v gamescope
optional gamemode libgamemode0:i386 zenity
# Windows apps and Proton outside Steam's runtime (docs/WINDOWS-APPS.md): Wine draws text with the system's FreeType,
# and 32-bit programs need its 32-bit half ("Wine cannot find the FreeType font library": no text). Optional.
optional libfreetype6 libfreetype6:i386 libfontconfig1:i386
# Steam's launcher lives in /usr/games on Debian; Hearth's session calls `steam` from the usual PATH.
STEAM_BIN=$(command -v steam || ls /usr/games/steam 2>/dev/null || true)
[ -n "$STEAM_BIN" ] || { echo "Steam's launcher wasn't installed"; exit 1; }
[ -e /usr/bin/steam ] || ln -s "$STEAM_BIN" /usr/bin/steam

# ------------------------------------------------------------------ Nvidia: the open kernel module, in the same image
# Debian's own Nvidia packages (550) don't build against trixie-backports' newer kernels, so the driver comes from
# NVIDIA's own repository for Debian 13 (newer driver, the same Debian package names). It only loads on an Nvidia
# card (GeForce GTX 16 series, RTX 20 series and newer: the open module's range). The module is built here for
# the image's kernel with DKMS.
if [ "$NVIDIA" = "1" ]; then
  curl -fsSL --retry 3 -o /tmp/cuda-keyring.deb \
    https://developer.download.nvidia.com/compute/cuda/repos/debian13/x86_64/cuda-keyring_1.1-1_all.deb
  dpkg -i /tmp/cuda-keyring.deb
  apt-get update -y
  if have_pkg nvidia-open; then "${APT[@]}" nvidia-open; else "${APT[@]}" nvidia-kernel-open-dkms nvidia-driver; fi
  dkms autoinstall -k "$KVER" || true
  dkms status
  find "/usr/lib/modules/$KVER" -name 'nvidia.ko*' | grep . >/dev/null || {
    echo "Nvidia's open kernel module didn't build for $KVER (see the DKMS output above)"
    find /var/lib/dkms -name make.log -exec tail -40 {} \; 2>/dev/null || true
    exit 1
  }
  # 32-bit Nvidia libraries (bughunt): Steam's own 32-bit parts and 32-bit games need them. Without them glvnd
  # falls back to Mesa's 32-bit GL, which can't drive an Nvidia card ("failed to load driver: nvidia-drm"). They
  # must be the same driver release as the 64-bit ones (they talk to the same kernel module), so that version is
  # asked for by name. Debian's own 32-bit ones are an older release (550) and would be worse than none, so there's
  # no fallback to them. If NVIDIA's repository has no 32-bit build of this release, the image is still built (64-bit
  # games and Steam's 64-bit parts work), with a warning in the build and in the image check.
  NV_VER=$(dpkg-query -W -f='${Version}' nvidia-driver-libs 2>/dev/null || true)
  if [ -n "$NV_VER" ]; then
    "${APT[@]}" "nvidia-driver-libs:i386=$NV_VER" || true
  else
    "${APT[@]}" nvidia-driver-libs:i386 || true
  fi
  if ! ls /usr/lib/i386-linux-gnu/libGLX_nvidia.so.0 >/dev/null 2>&1; then
    echo "::warning::Nvidia's 32-bit libraries (nvidia-driver-libs:i386${NV_VER:+ $NV_VER}) aren't in NVIDIA's repository: 32-bit games and Steam's 32-bit parts fall back to Mesa on Nvidia"
    OPTIONAL_MISSING+=("nvidia-driver-libs:i386${NV_VER:+=$NV_VER}")
  fi
  # Nvidia's suspend helpers only where an Nvidia driver is loaded.
  for s in nvidia-suspend nvidia-resume nvidia-hibernate nvidia-suspend-then-hibernate; do
    if [ -f "/usr/lib/systemd/system/$s.service" ]; then
      mkdir -p "/usr/lib/systemd/system/$s.service.d"
      printf '[Unit]\nConditionPathExists=/proc/driver/nvidia\n' > "/usr/lib/systemd/system/$s.service.d/10-hearth-only-nvidia.conf"
      systemctl enable "$s.service" || true
    fi
  done
  # Nvidia's persistence daemon isn't needed on a desktop/handheld (and fails without a card).
  systemctl disable nvidia-persistenced.service 2>/dev/null || true
fi
# acpi_call: Handheld Daemon sets the Legion Go's power limits through it. Built for the image's kernel too.
if have_pkg acpi-call-dkms; then
  "${APT[@]}" acpi-call-dkms && dkms autoinstall -k "$KVER" || OPTIONAL_MISSING+=("acpi-call-dkms(failed)")
fi

# ------------------------------------------------------------------ Hearth's signing key (Secure Boot, Fortnite)
# The modules Hearth builds itself (Nvidia's driver, acpi_call) signed with Hearth OS's own key, so they load with
# Secure Boot on once that key is approved on the PC (Settings › Gaming › Fortnite and anti-cheat: mokutil, one blue
# screen at the next start), and Easy Anti-Cheat v2 accepts them once Epic lists the key (the owner, Dec 2: "Do part 1
# and part 2"). The private key is the owner's (a CI secret, never in the repository); without it the modules are left
# as before. The public half is os/system_files/usr/share/hearth/keys/hearth-os-mok.der.
MOK_KEY=/run/secrets/hearth_mok_key
MOK_CRT=/usr/share/hearth/keys/hearth-os-mok.der
if [ -s "$MOK_KEY" ] && [ -s "$MOK_CRT" ]; then
  SIGN=$(ls /usr/src/linux-headers-"$KVER"/scripts/sign-file /usr/lib/linux-kbuild-*/scripts/sign-file 2>/dev/null | head -1)
  if [ -z "$SIGN" ]; then echo "::error::sign-file isn't in the kernel headers: Hearth's modules weren't signed"; exit 1; fi
  n=0
  for m in $(find "/usr/lib/modules/$KVER" \( -name 'nvidia*.ko*' -o -name 'acpi_call.ko*' \)); do
    case "$m" in
      *.ko.xz) xz -d -f "$m"; m="${m%.xz}" ;;
      *.ko.zst) zstd -q -d --rm -f "$m"; m="${m%.zst}" ;;
      *.ko.gz) gzip -d -f "$m"; m="${m%.gz}" ;;
    esac
    "$SIGN" sha256 "$MOK_KEY" "$MOK_CRT" "$m"
    n=$((n + 1))
  done
  depmod -a "$KVER"
  echo "::notice title=signed modules::$n of Hearth's own modules signed with Hearth OS's key"
else
  echo "::notice title=signed modules::no signing key in this build: Hearth's own modules aren't signed (Secure Boot keeps them out)"
fi

# ------------------------------------------------------------------ Handheld Daemon (controllers, TDP, power button)
# Built by the builder from hhd-dev/hhd (tag in builder.sh) into /usr/lib/hhd, its Python dependencies installed
# above from Debian. Hearth uses HHD, not InputPlumber (not in Debian anyway), and picks it up at runtime.
test -x /usr/bin/hhd
/usr/lib/hhd/bin/python3 -c 'import hhd, adjustor, evdev, yaml, rich, Xlib, serial, pyroute2, gi, dbus; print("hhd", hhd.__file__)'
systemctl enable hhd.service

# ------------------------------------------------------------------ Desktop Mode: labwc + Quickshell (+ what Bazzite carried)
"${APT[@]}" -t "$BPO" labwc
"${APT[@]}" grim slurp brightnessctl wlr-randr wlsunset xdotool x11-utils x11-xserver-utils \
  gnome-keyring libpam-gnome-keyring qt6-wayland \
  xdg-desktop-portal xdg-desktop-portal-wlr xdg-desktop-portal-gtk foot fuse-overlayfs bubblewrap \
  libwebkit2gtk-4.1-0 gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-libav libnss3 libgbm1
# Hearth Files' "Your devices" (hearth_netshares.py, docs/HEARTH-LINK.md): a shared folder is opened with `gio mount
# smb://…` (libglib2.0-bin), through gvfs's SMB backend (gvfs-backends), shown as a folder under /run/user/UID/gvfs
# (gvfs-fuse), and its sharing password kept in the keyring with secret-tool (libsecret-tools). Without these the
# shares were listed but none would open. All D-Bus-activated on first use: nothing starts at sign-in or in Game Mode.
"${APT[@]}" libglib2.0-bin gvfs gvfs-backends gvfs-fuse libsecret-tools
# avahi-browse finds other computers sharing at home (a missing one only means they aren't listed).
optional avahi-utils
# Search and Hearth Files (1.14): pdftotext lets the file index read PDFs (Settings › Search › Search inside
# documents) and pdftoppm draws PDFs' first page as their preview in Files (poppler-utils, about 1 MB). Optional:
# without it PDFs are found by name and shown with their icon.
optional poppler-utils
# Auto-brightness (Settings › Display, 1.14): iio-sensor-proxy reads a laptop's or handheld's light sensor for
# hearth-screens (net.hadess.SensorProxy, as KDE and GNOME use it). udev starts it only on a PC with a sensor; off in
# Settings until you turn it on. Optional: without it the kernel's sensor files are read instead.
optional iio-sensor-proxy
command -v gio secret-tool
# Hearth Files' locked Briefcases (hearth-briefcase): gocryptfs keeps a Briefcase's files encrypted inside the folder
# (FUSE: fuse3, below), so a lost USB stick gives nothing away. Required: the image fails here without it.
"${APT[@]}" gocryptfs
command -v gocryptfs || { echo "::error::gocryptfs isn't in the image: Briefcases couldn't be locked or unlocked"; exit 1; }
[ -x /usr/libexec/gvfsd-smb ] || [ -x /usr/lib/gvfs/gvfsd-smb ] || { echo "::error::gvfs's SMB backend (gvfsd-smb) isn't in the image: Hearth Files couldn't open shared folders"; exit 1; }
[ -x /usr/libexec/gvfsd-fuse ] || [ -x /usr/lib/gvfs/gvfsd-fuse ] || { echo "::error::gvfsd-fuse isn't in the image: opened shared folders couldn't be shown as folders"; exit 1; }
# The rest of what Desktop Mode, Couch Co-op and Hearth Browser (Electron) use; names that can differ.
optional qt6-svg-plugins qt5ct breeze-icon-theme 7zip libarchive-tools gstreamer1.0-plugins-bad gstreamer1.0-pipewire \
  libasound2t64 libcups2t64 libgtk-3-0t64 libxss1 libatk-bridge2.0-0t64
# Claude Desktop (Hearth Settings › Claude: Anthropic's package, unpacked in the user's home folder by
# desktop/shell/hearth-claude, never shipped in this image): gpg checks Anthropic's signature; the app links
# GTK 3, NSS, libdrm/gbm, libxtst, PipeWire and AT-SPI (above), and opens libsecret (the sign-in kept in the
# password store), libnotify (notifications) and the tray library while it runs.
"${APT[@]}" gpg
optional libsecret-1-0 libnotify4 libxcb-dri3-0 libatspi2.0-0t64 libuuid1 xdg-utils libayatana-appindicator3-1
# Quickshell's QML modules (Hearth's shell imports QtQuick, Layouts, Particles, Window; Quickshell itself the rest).
optional qt6ct qml6-module-qtquick qml6-module-qtquick-layouts qml6-module-qtquick-particles qml6-module-qtquick-window \
  qml6-module-qtquick-controls qml6-module-qtquick-templates qml6-module-qtquick-shapes qml6-module-qtquick-effects \
  qml6-module-qtqml-workerscript qml6-module-qt5compat-graphicaleffects qml6-module-qtquick-dialogs
# Printing (Settings › Printers: CUPS, driverless IPP Everywhere, ipp-usb, Avahi) and clipboard history (Super+V).
optional cups cups-filters ipp-usb avahi-daemon libnss-mdns wl-clipboard cliphist wtype
# Desktop Mode: screenshot notifications (notify-send) and turning the screen off when idle (Settings › Power).
optional libnotify-bin wlopm
# A polkit agent for Desktop Mode's password prompts. Debian keeps polkit-gnome's in a folder labwc's autostart
# doesn't look in: link it where it does.
# Debian 13 has no policykit-1-gnome any more: MATE's agent (GTK, small) first, then LXDE's, then LXQt's. Without
# one, pkexec prompts (Apps' system installs, Hearth Text saving system files) fail.
if have_pkg policykit-1-gnome && "${APT[@]}" policykit-1-gnome 2>/dev/null && [ -x /usr/lib/policykit-1-gnome/polkit-gnome-authentication-agent-1 ]; then
  ln -sf /usr/lib/policykit-1-gnome/polkit-gnome-authentication-agent-1 /usr/libexec/polkit-gnome-authentication-agent-1
else
  optional mate-polkit
  if ! ls /usr/libexec/polkit-mate-authentication-agent-1 /usr/lib/*/mate-polkit/polkit-mate-authentication-agent-1 >/dev/null 2>&1; then optional lxpolkit lxqt-policykit; fi
fi
for a in /usr/libexec/polkit-mate-authentication-agent-1 /usr/lib/*/mate-polkit/polkit-mate-authentication-agent-1 /usr/libexec/polkit-gnome-authentication-agent-1 /usr/bin/lxpolkit /usr/bin/lxqt-policykit-agent; do
  if [ -x "$a" ]; then echo "polkit agent: $a"; break; fi
done

# ------------------------------------------------------------------ .deb files (Hearth's Debian box) and AppImages
# The system is an image (/usr is read-only), so a .deb is installed into a Debian 13 container made with Distrobox
# (hearth-debbox, the Install Package window): rootless podman needs newuidmap/newgidmap (uidmap) and a network
# helper (passt, or slirp4netns). Each account's id range in /etc/subuid and /etc/subgid comes from useradd, the
# installer and hearth-home-repair (every boot). AppImages: FUSE 2 (most AppImages' runtime loads libfuse.so.2) and
# a `fusermount` (fuse3 only has fusermount3, which does the same job: linked).
"${APT[@]}" distrobox uidmap libfuse2t64 fuse3
optional passt slirp4netns
if ! command -v fusermount >/dev/null && command -v fusermount3 >/dev/null; then ln -s "$(command -v fusermount3)" /usr/bin/fusermount; fi
touch /etc/subuid /etc/subgid
command -v distrobox && command -v newuidmap && ls /usr/lib/x86_64-linux-gnu/libfuse.so.2

# ------------------------------------------------------------------ KDE pieces Mantel and Hearth's KDE apps use
# Mantel (Quickshell) is Hearth's only desktop, on KWin from 1.14 with labwc (above) as its fallback (nimbus-session's
# run_classic; docs/DESKTOPS.md "Mantel on KWin"). Hearth Plasma, Hearth GNOME, Hearth COSMIC and 1.13's KDE Plasma /
# GNOME downloads are gone: their sessions (plasma-workspace, plasma-desktop and Plasma's applets; gnome-shell, mutter,
# gnome-session, gnome-control-center and GNOME's apps) aren't installed. What's here:
#   kwin-wayland         KWin, Mantel's window manager (required: the build stops without kwin_wayland)
#   kglobalacceld        KWin's keyboard shortcuts service (optional)
#   xdg-desktop-portal-kde
#                        KDE's portal (optional; not picked for ScreenCast or RemoteDesktop: hearth-portals.conf
#                        names Hearth's own. In 1.14 Remote desktop (hearth-vnc) types and clicks under KWin through its
#                        uinput fallback; a RemoteDesktop in Hearth's portal backend comes later)
#   libkscreen-bin / kscreen
#                        kscreen-doctor, screens under KWin (optional; hearth-screens uses it)
#   polkit-kde-agent-1   Mantel's password prompts (labwc/autostart and nimbus-watchdog try it first)
#   breeze               the Breeze Qt style and cursors Hearth's look uses (theme/apply.sh, labwc/environment)
#   kde-cli-tools, plasma-integration, qml6-module-org-kde-kirigami
#                        for the KDE apps Hearth ships (hosts/hearth-kde: Hearth Files from Dolphin, Terminal, Text,
#                        Reader, Capture, Calculator); install.sh brings those apps and their KDE Frameworks itself
# plasma-workspace's gdb needed libdebuginfod from backports; kept in case anything else brings gdb in.
if dpkg -l libelf1t64 2>/dev/null | grep -q '~bpo'; then "${APT[@]}" -t "$BPO" libdebuginfod1t64 libdebuginfod-common || true; fi
optional polkit-kde-agent-1 breeze kde-cli-tools plasma-integration qml6-module-org-kde-kirigami
"${APT[@]}" kwin-wayland || true
if ! command -v kwin_wayland >/dev/null; then
  echo "::error title=KWin::kwin_wayland isn't installed (package kwin-wayland): Mantel runs on KWin from 1.14"
  exit 1
fi
# Hearth's own window frames under KWin are an Aurorae theme (theme/hearth_aurorae.py writes it): without Aurorae KWin
# falls back to Breeze's frames (still works, just not Hearth's look).
# Debian packages it as kwin-style-aurorae (the source is aurorae).
if have_pkg kwin-style-aurorae; then optional kwin-style-aurorae; else optional aurorae; fi
[ -n "$(ls /usr/lib/*/qt6/plugins/org.kde.kdecoration2/*aurorae* /usr/lib/qt6/plugins/org.kde.kdecoration2/*aurorae* 2>/dev/null)" ] \
  || echo "::warning title=KWin::Aurorae isn't installed: KWin's window frames fall back to Breeze instead of Hearth's"
optional kglobalacceld xdg-desktop-portal-kde
# KWin's Overview and Desktop grid (Mantel's Task view button, Super+W, View + Y) load Milou's search QML
# (org.kde.milou): without it they don't open (Present windows still does).
optional milou
# The Desktop Cube (Settings › Virtual desktops, SetKwinDesktops.qml): trixie ships it in kwin-addons (kdeplasma-addons'
# cube effect and extra Alt+Tab looks; no Plasma session). Optional: without it the page greys the switch and says why.
# The image check says what it brings with it (packages, size) and warns if that is a Plasma session or a login manager.
pkg_cost kwin-addons
optional kwin-addons
# kscreen-doctor is in Debian's libkscreen-bin (Plasma 6's libkscreen; there's no libkf6screen-bin).
if have_pkg libkscreen-bin; then optional libkscreen-bin; else optional kscreen; fi
command -v kscreen-doctor >/dev/null || echo "::warning title=KWin::kscreen-doctor isn't installed (libkscreen-bin / kscreen): screens under KWin need it"
# Hearth Capture (1.14, Capture.qml): Read text (tesseract, English) and QR codes (zbarimg) on a screenshot; optional,
# Capture says so when they're missing
optional tesseract-ocr tesseract-ocr-eng zbar-tools
# gdb's gcore: Task Manager › Details › Create dump file (1.12, mockup tm-2); optional, so a missing gdb never stops the build
optional gdb
# dmidecode: Task Manager › Memory's speed and slots (1.12, mockup task-manager-memory)
optional dmidecode

# ------------------------------------------------------------------ the login screen (SDDM, as on Bazzite)
# nimbus-autologin writes SDDM's autologin; the Hearth theme (os/system_files) is Qt 6, as trixie's SDDM is.
# SDDM's login screen itself runs on X (its default), so the X server comes along.
"${APT[@]}" sddm xserver-xorg-core xserver-xorg-input-libinput
optional qml6-module-qtquick-virtualkeyboard qml6-module-qtmultimedia
# AMD's X driver for the login screen's X server (it came with the Xfce session before that went off by default).
optional xserver-xorg-video-amdgpu
# Hearth's own login screen (1.14, a test, off by default: hearth-login-screen): greetd signs in, cage shows Hearth's
# greeter (Quickshell). Optional: without them hearth-login-select keeps SDDM. Installed before the display-manager
# link below, so SDDM stays the display manager whatever greetd's package does (checked at the end of this file).
optional greetd cage
# HEARTH-PAM-KEYRING: signing in at the login screen with your password unlocks the password store (GNOME Keyring,
# Settings › Passwords). Debian's sddm file usually has these lines already; add them only when missing. "-" and
# "optional": a missing or failing module never stops anyone signing in (autologin has no password: the session's
# own unprotected Hearth keyring stays, nimbus-session).
for f in /etc/pam.d/sddm; do
  [ -f "$f" ] || continue
  grep -Eq '^-?auth[[:space:]]+optional[[:space:]]+pam_gnome_keyring\.so' "$f" || printf '%s\n' '-auth     optional  pam_gnome_keyring.so' >> "$f"
  grep -Eq '^-?session[[:space:]]+optional[[:space:]]+pam_gnome_keyring\.so' "$f" || printf '%s\n' '-session  optional  pam_gnome_keyring.so auto_start' >> "$f"
done

# ------------------------------------------------------------------ Xfce session (optional, off by default)
# Hearth OS is Debian-based now; the Xfce session (a plain fallback desktop on the login screen) is off by default
# and only built with --build-arg PEPPERMINT_DESKTOP=1. Minimal (no recommends): roughly 150 MB. Hearth's session
# stays the default and the autologin.
if [ "$PEPPERMINT_DESKTOP" = "1" ]; then
  "${APT[@]}" xfce4-session xfwm4 xfce4-panel xfdesktop4 xfce4-settings xfce4-terminal thunar
  optional xfce4-whiskermenu-plugin xfce4-pulseaudio-plugin xfce4-notifyd network-manager-gnome
  if [ -f /usr/share/xsessions/xfce.desktop ]; then
    sed -i -e 's/^Name=.*/Name=Xfce desktop/' /usr/share/xsessions/xfce.desktop
  fi
fi

# ------------------------------------------------------------------ files that just get copied in
# Hearth's (os/system_files, shared with the Bazzite build), then this image's Debian-specific ones on top.
cp -avf /ctx/system_files/. /
cp -avf /ctx/peppermint_files/. /
# The Hearth Store's quick updates (1.18 on Debian: hearth-part, shared with the Fedora edition before).
chmod 755 /usr/libexec/hearth/hearth-part
# Root-owned system parts (1.18, docs/STORE-SYSTEM-PARTS.md): newer copies of the helpers that run as root, never
# from a home folder; anything wrong and the built-in helper runs.
chmod 755 /usr/libexec/hearth/hearth-system-part
# Hearth Plasma's, Hearth GNOME's and Hearth COSMIC's old pieces in the shared system files (still used by other
# bases): not in this image. (1.13's KDE Plasma and GNOME choices, with their own Hearth pieces, were retired in 1.14:
# archive/desktops-kde-gnome, docs/archive/DESKTOPS-KDE-GNOME.md.)
rm -rf /usr/share/plasma/look-and-feel/org.hearth.desktop /usr/share/plasma/desktoptheme/hearth \
  /usr/share/hearth-plasma /usr/share/hearth-cosmic /usr/share/gnome-shell/modes/hearth.json
rm -rf /usr/share/plasma/plasmoids/org.hearth.* /usr/share/gnome-shell/extensions/*@hearthos.fun
rm -f /usr/share/applications/hearth-cosmic-*.desktop
rmdir --ignore-fail-on-non-empty -p /usr/share/plasma/plasmoids /usr/share/plasma/look-and-feel /usr/share/plasma/desktoptheme /usr/share/gnome-shell/modes /usr/share/gnome-shell/extensions 2>/dev/null || true
chmod 440 /etc/sudoers.d/hearth-wheel

# ------------------------------------------------------------------ Hearth icon set (branding/icons)
# Every Hearth app's icon (Hearth, Settings, Files, Terminal, Disks, Browser, Task Manager, Apps, the installer and
# the newer apps: hearth-text, hearth-photos...) in the hicolor theme, so Mantel, labwc's Alt+Tab and any other
# desktop find them by name (Icon=hearth-settings). Drawn by branding/icons/make-icons.py: one SVG each plus PNGs
# from 16 to 256 px. Apps on other branches only need their .desktop file's Icon= set to their name.
optional hicolor-icon-theme adwaita-icon-theme libgtk-3-bin
for svg in /ctx/icons/apps/*.svg; do
  install -Dm644 "$svg" "/usr/share/icons/hicolor/scalable/apps/$(basename "$svg")"
done
for dir in /ctx/icons/png/*x*; do
  install -d "/usr/share/icons/hicolor/$(basename "$dir")/apps"
  install -m644 "$dir"/*.png "/usr/share/icons/hicolor/$(basename "$dir")/apps/"
done
# The old 512 px Hearth logo (os/system_files, without the tile) would win over the set at large sizes.
rm -f /usr/share/icons/hicolor/512x512/apps/hearth.png
test -f /usr/share/icons/hicolor/scalable/apps/hearth-settings.svg
test -f /usr/share/icons/hicolor/48x48/apps/hearth-files.png
gtk-update-icon-cache -f -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
# ---- end of the Hearth icon set

# ------------------------------------------------------------------ Hearth itself, under /usr (the OS updates it)
mkdir -p /usr/lib/nimbus
if [ -x /ctx/nimbus-app/hearth ]; then
  # The Rust app (hosts/hearth-rs): one file, drawn by the system's WebKit (libwebkit2gtk-4.1-0, installed above).
  install -Dm755 /ctx/nimbus-app/hearth /usr/lib/nimbus/nimbus
  # Hearth Browser's Electron build (hosts/linux): the Quick Access overlay app, and the old browser.
  if [ -d /ctx/nimbus-app/browser ]; then
    mkdir -p /usr/lib/hearth-browser && cp -a /ctx/nimbus-app/browser/. /usr/lib/hearth-browser/
    if [ -f /usr/lib/hearth-browser/chrome-sandbox ]; then chown root:root /usr/lib/hearth-browser/chrome-sandbox && chmod 4755 /usr/lib/hearth-browser/chrome-sandbox; fi
  fi
  # Hearth drawn by Chromium (hosts/electron): the `nimbus` program starts it on Nvidia graphics (docs/RENDERERS.md).
  if [ -x /ctx/nimbus-app/electron/hearth-electron ]; then
    mkdir -p /usr/lib/hearth-electron && cp -a /ctx/nimbus-app/electron/. /usr/lib/hearth-electron/
    if [ -f /usr/lib/hearth-electron/chrome-sandbox ]; then chown root:root /usr/lib/hearth-electron/chrome-sandbox && chmod 4755 /usr/lib/hearth-electron/chrome-sandbox; fi
  fi
  # Hearth drawn by Qt Quick (hosts/hearth-qml, Experimental): only when chosen in Settings › Display › Renderer
  # (docs/RENDERERS.md). Built by CI inside this image's base (.github/scripts/hearth-qml-build.sh), so it links this Qt.
  # Its packages: the same list as hearth-qml-build.sh runtime_pkgs.
  if [ -x /ctx/nimbus-app/qml/hearth-qml ]; then
    "${APT[@]}" qml6-module-qtquick qml6-module-qtquick-window qml6-module-qtquick-shapes qml6-module-qtquick-layouts qml6-module-qtqml-workerscript qml6-module-qtqml-models qt6-qpa-plugins qt6-image-formats-plugins libsdl2-2.0-0 || echo "warning: some of the Qt renderer's packages didn't install"
    mkdir -p /usr/lib/hearth-qml && cp -a /ctx/nimbus-app/qml/. /usr/lib/hearth-qml/
    chmod 755 /usr/lib/hearth-qml/hearth-qml
  fi
else
  cp -a /ctx/nimbus-app/. /usr/lib/nimbus/
fi
test -x /usr/lib/nimbus/nimbus
if [ -f /usr/lib/nimbus/chrome-sandbox ]; then chown root:root /usr/lib/nimbus/chrome-sandbox && chmod 4755 /usr/lib/nimbus/chrome-sandbox; fi
# /usr/bin/nimbus: the Game Mode host (1.18, every Hearth part in the Store): the Hearth Store's newer copy only when
# you installed one (hearth-part: made for this Hearth OS, hasn't failed, never as root; one that closes right after
# starting goes back to the built-in one at once), else the built-in /usr/lib/nimbus/nimbus exactly as before.
rm -f /usr/bin/nimbus
printf '#!/bin/sh\n# Hearth'"'"'s Game Mode host: the Hearth Store'"'"'s newer copy when one is installed (hearth-part), else the built-in one.\n[ -n "$HOME" ] && [ -e "$HOME/.local/share/hearth/parts/hearth-game-mode/part.json" ] && [ -x /usr/libexec/hearth/hearth-part ] && exec /usr/libexec/hearth/hearth-part run hearth-game-mode /usr/lib/nimbus/nimbus "$@"\nexec /usr/lib/nimbus/nimbus "$@"\n' > /usr/bin/nimbus
chmod 755 /usr/bin/nimbus
sh -n /usr/bin/nimbus
# ---- hearthfetch (hosts/hearthfetch): Hearth OS's system summary for the terminal, built with the app.
if [ -x /ctx/nimbus-app/hearthfetch ]; then install -Dm755 /ctx/nimbus-app/hearthfetch /usr/bin/hearthfetch; fi
# ---- Hearth Sync (hosts/decky-hearth-sync, docs/HEARTH-SYNC.md): the Decky plugin that keeps Hearth's non-Steam games
# in Steam's library. Only files, copied into Decky's plugins folder by the built-in Decky's service (hearth-decky run)
# each time Steam Game Mode starts, when it changed. No service is enabled here and nothing runs at
# boot. The older Hearth plugin (hosts/decky-hearth, the takeover) isn't shipped for now. Not in this build: skipped.
if [ -f /ctx/nimbus-app/decky-hearth-sync/plugin.json ] && [ -f /ctx/nimbus-app/decky-hearth-sync/dist/index.js ]; then
  mkdir -p /usr/share/hearth && rm -rf /usr/share/hearth/decky-hearth-sync && cp -a /ctx/nimbus-app/decky-hearth-sync /usr/share/hearth/decky-hearth-sync \
    && chmod -R a+rX /usr/share/hearth/decky-hearth-sync && echo "Hearth Sync (Decky plugin) added" \
    || { echo "warning: Hearth Sync didn't copy; Steam Game Mode goes without it"; rm -rf /usr/share/hearth/decky-hearth-sync; }
else
  echo "warning: Hearth Sync isn't in this build; Steam Game Mode goes without it"
fi
# ---- Decky Loader, built in (docs/STEAM-GAME-MODE.md): a pinned stable release of Decky's PluginLoader, checked against
# its SHA-256 (and that it's a program of the expected size), in /usr/lib/hearth-decky with its version. It runs only
# while Steam Game Mode does: nimbus-session starts hearth-decky@<you>.service (os/system_files, User=root as Decky needs,
# not enabled) without a password (49-hearth-decky.rules). Decky is updated with Hearth OS: bump all three lines together.
DECKY_VERSION=v3.3.1
DECKY_SHA256=7bb73b0502c49e7194f34f9ce4ddb6777764e9277d7a5e54665f66460d50c315
DECKY_SIZE=35277600
curl -fsSL --retry 3 -o /tmp/PluginLoader "https://github.com/SteamDeckHomebrew/decky-loader/releases/download/$DECKY_VERSION/PluginLoader"
echo "$DECKY_SHA256  /tmp/PluginLoader" | sha256sum -c -
test "$(stat -c %s /tmp/PluginLoader)" = "$DECKY_SIZE"
test "$(head -c 4 /tmp/PluginLoader | od -An -tx1 | tr -d ' \n')" = 7f454c46
install -Dm755 /tmp/PluginLoader /usr/lib/hearth-decky/PluginLoader
echo "$DECKY_VERSION" > /usr/lib/hearth-decky/version
rm -f /tmp/PluginLoader
test -f /usr/lib/systemd/system/hearth-decky@.service
echo "Decky Loader $DECKY_VERSION built in"
# Hearth Music (hosts/decky-hearth-music, docs/HEARTH-MUSIC.md): theme songs in Steam's library, shipped and copied
# into Decky's plugins folder the same way (hearth-decky PLUGINS). Only files. Not in this build: skipped.
if [ -f /ctx/nimbus-app/decky-hearth-music/plugin.json ] && [ -f /ctx/nimbus-app/decky-hearth-music/dist/index.js ]; then
  mkdir -p /usr/share/hearth && rm -rf /usr/share/hearth/decky-hearth-music && cp -a /ctx/nimbus-app/decky-hearth-music /usr/share/hearth/decky-hearth-music \
    && chmod -R a+rX /usr/share/hearth/decky-hearth-music && echo "Hearth Music (Decky plugin) added" \
    || { echo "warning: Hearth Music didn't copy; Steam Game Mode goes without it"; rm -rf /usr/share/hearth/decky-hearth-music; }
else
  echo "warning: Hearth Music isn't in this build; Steam Game Mode goes without it"
fi
# Hearth Link (hosts/decky-hearth-link, docs/HEARTH-LINK-PLUGIN.md): the second Decky plugin, copied and refreshed by
# hearth-decky the same way. Only files; skipped when not in this build.
if [ -f /ctx/nimbus-app/decky-hearth-link/plugin.json ] && [ -f /ctx/nimbus-app/decky-hearth-link/dist/index.js ]; then
  mkdir -p /usr/share/hearth && rm -rf /usr/share/hearth/decky-hearth-link && cp -a /ctx/nimbus-app/decky-hearth-link /usr/share/hearth/decky-hearth-link \
    && chmod -R a+rX /usr/share/hearth/decky-hearth-link && echo "Hearth Link (Decky plugin) added" \
    || { echo "warning: Hearth Link didn't copy; Steam Game Mode goes without it"; rm -rf /usr/share/hearth/decky-hearth-link; }
fi
# ---- end Hearth Decky plugin
# ---- end hearthfetch
# ---- hearth-steam (hosts/hearth-steam): the lightweight Steam engine, experimental and off by default. Hearth starts its
# user service (hearth-steam-engine.service, not enabled) only while Settings › Library › Steam engine is Lightweight.
# Not in this build, or it doesn't install: skipped with a warning (Hearth then always uses the normal Steam client).
if [ -x /ctx/nimbus-app/hearth-steam/hearth-steam ] && [ -f /ctx/nimbus-app/hearth-steam/hearth-steam-engine.service ]; then
  if mkdir -p /usr/lib/hearth-steam && cp -a /ctx/nimbus-app/hearth-steam/. /usr/lib/hearth-steam/ \
     && install -Dm644 /usr/lib/hearth-steam/hearth-steam-engine.service /usr/lib/systemd/user/hearth-steam-engine.service; then
    chmod 755 /usr/lib/hearth-steam/hearth-steam
    # The Hearth Store's newer copy when one is installed (1.18; hearth_part_start is defined further down, so the
    # same two lines here): its user service starts /usr/libexec/hearth/start/hearth-steam.
    install -d /usr/libexec/hearth/start
    printf '#!/bin/sh\n# Hearth'"'"'s lightweight Steam engine: the Hearth Store'"'"'s newer copy when one is installed (hearth-part), else the built-in one.\n[ -n "$HOME" ] && [ -e "$HOME/.local/share/hearth/parts/hearth-steam/part.json" ] && [ -x /usr/libexec/hearth/hearth-part ] && exec /usr/libexec/hearth/hearth-part run hearth-steam /usr/lib/hearth-steam/hearth-steam "$@"\nexec /usr/lib/hearth-steam/hearth-steam "$@"\n' > /usr/libexec/hearth/start/hearth-steam
    chmod 755 /usr/libexec/hearth/start/hearth-steam
    sh -n /usr/libexec/hearth/start/hearth-steam
    sed -i 's#^ExecStart=/usr/lib/hearth-steam/hearth-steam#ExecStart=/usr/libexec/hearth/start/hearth-steam#' /usr/lib/systemd/user/hearth-steam-engine.service
    echo "hearth-steam installed: $(du -sh /usr/lib/hearth-steam | cut -f1)"
  else
    echo "warning: hearth-steam didn't install; this image goes without the lightweight Steam engine"
    rm -rf /usr/lib/hearth-steam /usr/lib/systemd/user/hearth-steam-engine.service
  fi
else
  echo "warning: hearth-steam isn't in this build; this image goes without the lightweight Steam engine"
fi
# ---- end hearth-steam

# ------------------------------------------------------------------ SVG icons for GTK (librsvg's gdk-pixbuf loader)
# Without it GTK can't draw an SVG icon and aborts the whole program the first time it needs one (Hearth's Game Mode
# crashed over and over on CachyOS: "image-missing.svg: Unrecognized image file format"). The loaders list is
# rebuilt so the SVG loader is in it.
"${APT[@]}" librsvg2-common libgdk-pixbuf2.0-bin
# Newer gdk-pixbuf loads SVG (and other images) through glycin's loaders instead.
"${APT[@]}" glycin-loaders || true
for q in /usr/bin/gdk-pixbuf-query-loaders /usr/bin/gdk-pixbuf-query-loaders-64 /usr/lib/*/gdk-pixbuf-2.0/gdk-pixbuf-query-loaders; do
  [ -x "$q" ] && { "$q" --update-cache || true; break; }
done

# ------------------------------------------------------------------ Hearth Disks (hosts/hearth-disks)
# The disk manager, built with the app (base-peppermint.yml). udisks2 does all its changes (installed with the base packages above).
# Make a bootable USB (Disks' USB maker, src/usb): parted and gdisk lay out a Windows USB drive, wimtools splits and reads
# Windows' install.wim, gpg checks the projects' signatures, xz and zstd unpack compressed disk images.
"${APT[@]}" parted gdisk wimtools gnupg xz-utils zstd dosfstools curl || true
for t in parted sgdisk wimlib-imagex wiminfo gpg xz zstd mkfs.vfat fsck.vfat; do command -v "$t" >/dev/null || echo "warning: $t is missing, so Make a bootable USB can't do everything"; done
command -v udisksctl >/dev/null || echo "warning: udisks2 is missing, so Disks can't change drives"
if [ -x /ctx/nimbus-app/hearth-disks ]; then
  install -Dm755 /ctx/nimbus-app/hearth-disks /usr/bin/hearth-disks
  if ldd /usr/bin/hearth-disks | grep "not found"; then echo "warning: Disks is missing the libraries above"; fi
  install -d /usr/share/applications
  cat > /usr/share/applications/hearth-disks.desktop <<DESKTOP
[Desktop Entry]
Name=Disks
GenericName=Disk Manager
Comment=See your drives and their health, format USB drives and SD cards, and set up drives for games
Exec=/usr/bin/hearth-disks
Icon=hearth-disks
Type=Application
Categories=System;Utility;
Keywords=disk;drive;partition;format;usb;sd;card;mount;eject;storage;steam;library;
DESKTOP
  cat > /usr/share/applications/hearth-usb-maker.desktop <<DESKTOP
[Desktop Entry]
Name=Make a Bootable USB
GenericName=Bootable USB Maker
Comment=Download Linux or Windows and put it on a USB drive to install it, checked before it's written
Exec=/usr/bin/hearth-disks --usb %f
Icon=hearth-disks
Type=Application
Categories=System;Utility;
MimeType=application/x-cd-image;application/x-iso9660-image;application/x-raw-disk-image;application/x-raw-disk-image-xz-compressed;
Keywords=usb;iso;bootable;installer;flash;burn;write;linux;windows;fedora;ubuntu;debian;arch;rufus;etcher;
DESKTOP
  # "Tell me if this drive starts to fail" (Disks › Properties › Health, docs/STORAGE.md): a user timer, daily and about
  # 10 minutes after signing in, runs `hearth-disks --health-watch`. With no drive turned on in ~/.config/nimbus/disks.json
  # it ends at once and changes nothing. Only the timer is enabled (timers.target.wants); nothing depends on it, so
  # signing in, Steam Game Mode and Mantel never wait for it and its trouble stays its own.
  install -d /usr/lib/systemd/user/timers.target.wants
  cat > /usr/lib/systemd/user/hearth-disks-health.service <<'UNIT'
[Unit]
Description=Hearth Disks: tell you if a drive starts to fail (only drives you turned it on for)
ConditionPathExists=/usr/bin/hearth-disks

[Service]
Type=oneshot
ExecStart=/usr/bin/hearth-disks --health-watch
TimeoutStartSec=2min
Nice=19
IOSchedulingClass=idle
UNIT
  cat > /usr/lib/systemd/user/hearth-disks-health.timer <<'UNIT'
[Unit]
Description=Hearth Disks' drive health check, daily and soon after signing in

[Timer]
OnStartupSec=10min
OnCalendar=daily
RandomizedDelaySec=10min
Persistent=true

[Install]
WantedBy=timers.target
UNIT
  ln -sf ../hearth-disks-health.timer /usr/lib/systemd/user/timers.target.wants/hearth-disks-health.timer
fi

# ------------------------------------------------------------------ Hearth Time (hosts/hearth-time)
# Clock, Calendar, Notes and Weather: one program, /usr/bin/hearth-time, with a link per app (hearth-clock,
# hearth-calendar, hearth-notes, hearth-weather), their menu entries, and the small background service
# that rings alarms and timers with the apps closed, shows calendar reminders and keeps the weather summary fresh
# (hearth-time.service, a systemd user service, on for every user). Built with the app (base-*.yml), carried in
# os/nimbus-app/hearth-time/. Alarms open their window with xprop/xdotool in Game Mode and wlopm in Desktop Mode
# (installed above), and play their tone with pw-play.
if [ -x /ctx/nimbus-app/hearth-time/hearth-time ]; then
  install -Dm755 /ctx/nimbus-app/hearth-time/hearth-time /usr/bin/hearth-time
  if ldd /usr/bin/hearth-time | grep "not found"; then echo "warning: Hearth Time is missing the libraries above"; fi
  install -d /usr/share/applications /usr/lib/systemd/user
  # Their icons (hearth-clock, hearth-calendar, hearth-notes, hearth-weather) come with Hearth's icon set.
  for a in clock calendar notes weather; do ln -sf hearth-time "/usr/bin/hearth-$a"; done
  hearth_time_entry() {  # id, name, comment, categories, keywords[, file types it opens]
    cat > "/usr/share/applications/hearth-$1.desktop" <<DESKTOP
[Desktop Entry]
Name=$2
Comment=$3
Exec=/usr/bin/hearth-$1${6:+ %u}
TryExec=/usr/bin/hearth-time
Icon=hearth-$1
Type=Application
Categories=$4
Keywords=$5
StartupNotify=true
StartupWMClass=io.github.dragongamer9.hearth.$1
${6:+MimeType=$6}
DESKTOP
  }
  hearth_time_entry clock Clock "Alarms, timers, a stopwatch and world clocks" "Utility;Clock;" "alarm;timer;stopwatch;world;clock;time;"
  hearth_time_entry calendar Calendar "Your events and reminders, and .ics calendars" "Office;Calendar;" "calendar;event;reminder;ics;schedule;agenda;" "text/calendar;x-scheme-handler/webcal;x-scheme-handler/webcals;"
  hearth_time_entry notes Notes "Quick notes and checklists, kept as plain files in Documents/Notes" "Office;Utility;" "note;notes;checklist;todo;markdown;memo;"
  hearth_time_entry weather Weather "The forecast for a place you choose (Open-Meteo)" "Utility;" "weather;forecast;temperature;rain;"
  cat > /usr/lib/systemd/user/hearth-time.service <<'UNIT'
[Unit]
Description=Hearth Clock alarms and timers, Calendar reminders and the weather summary

[Service]
ExecStart=/usr/bin/hearth-time --service
Restart=on-failure
RestartSec=5
Nice=5

[Install]
WantedBy=default.target
UNIT
  systemctl --global enable hearth-time.service 2>/dev/null \
    || { mkdir -p /etc/systemd/user/default.target.wants && ln -sf /usr/lib/systemd/user/hearth-time.service /etc/systemd/user/default.target.wants/hearth-time.service; }
fi
# ---- end of Hearth Time
# The "a disc was inserted" notice for Hearth Player (hearth-disc-notify, asleep on udev; docs/PLAYER-DISCS.md); its
# unit only starts where Hearth Player is installed.
install -d /usr/lib/systemd/user/default.target.wants
ln -sf ../hearth-disc-notify.service /usr/lib/systemd/user/default.target.wants/hearth-disc-notify.service
# ---- Hearth Tools (hosts/hearth-tools): Disk Usage, System Info, Logs, Network Tools, Passwords & Keys, Printers &
# Scanner and Welcome & Tips in one program (/usr/bin/hearth-tools --app NAME), built with the app (base-peppermint.yml)
# and carried in os/nimbus-app/hearth-tools/ with its menu entries (hearth-*.desktop; their icons come with Hearth's icon set). What the
# tools run: SANE's scanimage and sane-airscan (network scanners), traceroute and tracepath, iw (Wi-Fi link details).
optional sane-utils sane-airscan traceroute iputils-tracepath iw
# 1.14: a dictionary for spell checking in KDE and GTK apps (Settings › Region & language › Spell check).
optional hunspell-en-us
# 1.14: Info Center's Temperatures & fans names the sensors with lm-sensors (it reads /sys/class/hwmon without it).
pkg_cost lm-sensors
optional lm-sensors
if [ -x /ctx/nimbus-app/hearth-tools/hearth-tools ]; then
  install -Dm755 /ctx/nimbus-app/hearth-tools/hearth-tools /usr/bin/hearth-tools
  if ldd /usr/bin/hearth-tools | grep "not found"; then echo "warning: Hearth Tools is missing the libraries above"; fi
  install -d /usr/share/applications
  install -m644 /ctx/nimbus-app/hearth-tools/hearth-*.desktop /usr/share/applications/
fi
# ---- end Hearth Tools
# ---- Hearth Benchmark (Hearth Tools' --app benchmark): the programs its tests run. 7-Zip (processor), fio (storage),
# glmark2 for X11 and Wayland (OpenGL and the game-style scenes) and vkmark (Vulkan). All optional: a missing one is
# listed at the end of the build and its test is skipped in the app, never a failed image.
optional 7zip fio vkmark glmark2-x11 glmark2-wayland
command -v glmark2 >/dev/null || command -v glmark2-wayland >/dev/null || optional glmark2
command -v 7z >/dev/null || command -v 7zz >/dev/null || command -v 7za >/dev/null || optional p7zip-full
# ---- end Hearth Benchmark
# ---- Nearby Share and Hearth Connect (hosts/hearth-nearby, hosts/hearth-connect) ------------------------------
# Hearth's apps for phones and nearby devices, built with the app (base-peppermint.yml) and carried in os/nimbus-app
# (their icons, hearth-nearby and hearth-connect, come with Hearth's icon set). Nearby Share speaks LocalSend's protocol, Hearth Connect KDE Connect's. playerctl lets a phone
# control this PC's music, wl-clipboard/wtype give Hearth Connect the clipboard and typing in Desktop Mode, and
# notify-send's library its notifications. Their firewall helper and polkit rule come from os/system_files
# (hearth-link-firewall, 49-hearth-link.rules): ports open only while the apps listen, and only to local addresses.
optional playerctl wl-clipboard wtype libnotify-bin
# Phone link (docs/PHONE-LINK.md): sshfs opens the phone's files (KDE Connect's SFTP); wireplumber's wpctl is the volume.
optional sshfs
for app in hearth-nearby hearth-connect; do
  if [ -x "/ctx/nimbus-app/$app" ]; then
    install -Dm755 "/ctx/nimbus-app/$app" "/usr/bin/$app"
    if ldd "/usr/bin/$app" | grep "not found"; then echo "warning: $app is missing the libraries above"; fi
  fi
done
chmod 755 /usr/libexec/nimbus/hearth-link-firewall 2>/dev/null || true
# Hearth Storage's root helper (Windows sharing, waking from the network; 49-hearth-storage.rules).
chmod 755 /usr/libexec/nimbus/hearth-storage-helper 2>/dev/null || true
# ---- Hearth home server (Settings › Home server, docs/HOME-SERVER.md) ------------------------------------------
# Samba for the shared folders, smartmontools for drive health, nftables for "Only reachable through Tailscale",
# and Tailscale from Tailscale's own repository (its signing key checked against the fingerprint below before it's
# trusted). Every service they bring is disabled here, and the build fails if one is left on: nothing listens or
# runs until the owner turns it on in Settings, and none of them is part of starting the PC, the session or Game Mode.
chmod 755 /usr/libexec/nimbus/hearth-home-server-helper 2>/dev/null || true
"${APT[@]}" samba smartmontools nftables
# Stage 2 (Backups & sync, People, Alerts & power), all Debian trixie's own packages: restic (backups, encrypted),
# rclone (cloud targets, and receiving your other Hearth devices' backups), Syncthing (folder sync between Hearth
# devices), hdparm (spinning down idle data drives) and NUT (a UPS). Nice to have: a missing one is said in Settings.
optional restic rclone syncthing hdparm nut-client nut-server
# AI pictures (ComfyUI) needs git and Python's venv to install itself into ~/ComfyUI when the owner asks (Debian's own
# small packages; ComfyUI, PyTorch and the Kokoro image are never in the image). Nice to have: Settings says if missing.
optional git python3-venv
TS_FPR=2596A99EAAB33821893C0A79458CA832957F5868   # Tailscale Inc. (Package repository signing key)
if curl -fsSL --retry 3 -o /tmp/tailscale.gpg https://pkgs.tailscale.com/stable/debian/trixie.noarmor.gpg; then
  command -v gpg >/dev/null || "${APT[@]}" gpg
  TS_GOT=$(GNUPGHOME=$(mktemp -d) gpg --show-keys --with-colons /tmp/tailscale.gpg 2>/dev/null | awk -F: '/^fpr:/ { print $10; exit }' || true)
  if [ "$TS_GOT" != "$TS_FPR" ]; then
    echo "::error::Tailscale's repository key isn't the expected one (got '$TS_GOT', expected $TS_FPR): not trusting it"
    exit 1
  fi
  install -Dm644 /tmp/tailscale.gpg /usr/share/keyrings/tailscale-archive-keyring.gpg
  echo 'deb [signed-by=/usr/share/keyrings/tailscale-archive-keyring.gpg] https://pkgs.tailscale.com/stable/debian trixie main' \
    > /etc/apt/sources.list.d/tailscale.list
  apt-get update -y
  "${APT[@]}" tailscale
  rm -f /tmp/tailscale.gpg
else
  echo "::warning::couldn't reach Tailscale's repository: Tailscale is left out of this image (Settings › Home server says so)"
  OPTIONAL_MISSING+=("tailscale")
fi
# Samba with nothing shared and no guests; the home server and Hearth Storage include their own shares at the end.
cat > /etc/samba/smb.conf <<'SMBCONF'
# Hearth OS: Samba starts with nothing shared. Settings › Home server › Shared folders and Hearth Storage's Windows
# sharing add their shares from their own files, included below by their helpers. Change shares there.
[global]
   workgroup = WORKGROUP
   server string = Hearth OS
   server role = standalone server
   server min protocol = SMB3
   map to guest = Never
   restrict anonymous = 2
   usershare allow guests = no
   disable netbios = yes
   smb ports = 445
   load printers = no
   printing = bsd
   printcap name = /dev/null
   passdb backend = tdbsam
   logging = systemd
SMBCONF
testparm -s /etc/samba/smb.conf >/dev/null
printf '%s\n' '# Samba (Settings › Home server): its cache and log folders (the image keeps /var empty).' \
  'd /var/cache/samba 0755 root root -' 'd /var/log/samba 0750 root adm -' > /usr/lib/tmpfiles.d/hearth-samba.conf
for u in smbd nmbd samba-ad-dc tailscaled smartmontools smartd nftables nut-server nut-monitor nut-client nut-driver-enumerator syncthing-resume; do
  systemctl disable "$u.service" 2>/dev/null || true
done
systemctl disable nut.target nut-driver.target nut-driver-enumerator.path 2>/dev/null || true
# Stage 3 (Services, AI, Safety): the services timer (Light mode for the AI service and the media server, the
# ransomware guard) and the timers that start Ollama and Jellyfin a minute after the PC starts. Ollama and Jellyfin
# themselves are NOT in the image: Settings downloads them only when the owner asks (their makers' releases, SHA-256
# checked) into /var/lib/hearth/apps; their services have no [Install] and don't start without that and Hearth's drop-in.
HS_TIMERS="hearth-home-server-snapshots.timer hearth-home-server-backup.timer hearth-home-server-alerts.timer hearth-home-server-power.timer hearth-home-server-wake.timer hearth-home-server-receive.timer hearth-home-server-services.timer hearth-ollama.timer hearth-jellyfin.timer"
for t in $HS_TIMERS; do systemctl disable "$t" 2>/dev/null || true; done
systemctl --global disable hearth-taildrop.service syncthing.service hearth-home-server-web.service hearth-server-mode-web.service hearth-comfyui.timer hearth-kokoro.timer hearth-voice-studio.timer hearth-colibri.timer \
  hearth-vaultwarden.timer hearth-nextcloud.timer hearth-home-assistant.timer 2>/dev/null || true
for u in smbd.service nmbd.service tailscaled.service smartmontools.service nftables.service nut-server.service nut-monitor.service \
         nut-driver-enumerator.service nut.target syncthing-resume.service hearth-ollama.service hearth-jellyfin.service $HS_TIMERS; do
  if [ "$(systemctl is-enabled "$u" 2>/dev/null)" = enabled ]; then echo "::error::$u is on in the image: home server services stay off until the owner turns them on"; exit 1; fi
done
for u in hearth-taildrop.service syncthing.service hearth-home-server-web.service hearth-server-mode-web.service hearth-comfyui.timer hearth-kokoro.timer hearth-colibri.timer hearth-vaultwarden.timer hearth-nextcloud.timer hearth-home-assistant.timer; do
  if [ "$(systemctl --global is-enabled "$u" 2>/dev/null)" = enabled ]; then echo "::error::$u (a user service) is on in the image"; exit 1; fi
done
# AI pictures (ComfyUI) and AI voices (Kokoro-FastAPI): user services with no [Install] (only their timers, off here,
# or Settings start them), and nothing of theirs in the image: no ComfyUI for new accounts, no Kokoro image in Podman's storage.
for u in hearth-comfyui.service hearth-kokoro.service hearth-colibri.service; do
  if grep -q '^\[Install\]' "/usr/lib/systemd/user/$u" 2>/dev/null; then echo "::error::$u has an [Install] section: only its timer may start it"; exit 1; fi
done
# Colibri (1.14, docs/SERVER-MODE.md): its engine and models are downloaded only when the owner asks, into his Home.
if [ -e /etc/skel/.local/share/hearth/colibri ] || [ -e /etc/skel/colibri-models ] || ls /etc/systemd/user/*.wants/hearth-colibri.* >/dev/null 2>&1; then
  echo "::error::Colibri is in the image: it's installed only when the owner asks"; exit 1
fi
if [ -e /etc/skel/ComfyUI ] || ls /etc/systemd/user/*.wants/hearth-comfyui.* /etc/systemd/user/*.wants/hearth-kokoro.* >/dev/null 2>&1 \
   || grep -qs kokoro /var/lib/containers/storage/overlay-images/images.json; then
  echo "::error::ComfyUI or Kokoro is in the image: they're installed only when the owner asks"; exit 1
fi
for u in hearth-ollama.service hearth-jellyfin.service hearth-home-server-services.service; do
  if grep -q '^\[Install\]' "/usr/lib/systemd/system/$u" 2>/dev/null; then echo "::error::$u has an [Install] section: only its timer may start it"; exit 1; fi
done
if [ -e /var/lib/hearth/apps ] || command -v ollama >/dev/null 2>&1 || command -v jellyfin >/dev/null 2>&1; then
  echo "::error::Ollama or Jellyfin is in the image: they're installed only when the owner asks"; exit 1
fi
if ls /etc/systemd/system/*.wants/syncthing@*.service >/dev/null 2>&1; then echo "::error::a syncthing@ service is on in the image"; exit 1; fi
# Backups' state and restic's cache (the image keeps /var empty; made at boot, nothing else).
printf '%s\n' '# Settings › Home server: the state of backups and alerts, and the restic cache.' \
  'd /var/lib/hearth 0755 root root -' 'd /var/cache/hearth-restic 0700 root root -' > /usr/lib/tmpfiles.d/hearth-home-server.conf
command -v smbd smbpasswd testparm smartctl nft
command -v tailscale || echo "warning: no Tailscale in this image"
for b in restic rclone syncthing hdparm upsmon; do command -v "$b" || echo "warning: no $b in this image (Settings › Home server says so)"; done
# ---- end of Hearth home server
# ---- Share this device's AI (docs/AI-SHARE.md): the user service that answers on port 8189 and the timer that loads its
# Tailscale-only firewall rule are both off until the owner turns sharing on in Settings.
systemctl disable hearth-ai-share-firewall.timer 2>/dev/null || true
systemctl --global disable hearth-ai-share.service 2>/dev/null || true
if [ "$(systemctl is-enabled hearth-ai-share-firewall.timer 2>/dev/null)" = enabled ]; then echo "::error::hearth-ai-share-firewall.timer is on in the image: AI sharing stays off until the owner turns it on"; exit 1; fi
if [ "$(systemctl --global is-enabled hearth-ai-share.service 2>/dev/null)" = enabled ]; then echo "::error::hearth-ai-share.service (a user service) is on in the image"; exit 1; fi
if grep -q '^\[Install\]' /usr/lib/systemd/system/hearth-ai-share-firewall.service 2>/dev/null; then echo "::error::hearth-ai-share-firewall.service has an [Install] section: only its timer may start it"; exit 1; fi
if [ -e /etc/hearth/ai-share.nft ]; then echo "::error::/etc/hearth/ai-share.nft is in the image: it's written only when the owner turns sharing on"; exit 1; fi
# ---- end Share this device's AI
if dpkg -s firewalld >/dev/null 2>&1 || dpkg -s ufw >/dev/null 2>&1; then echo "a firewall is in this image: Nearby Share and Hearth Connect open their ports with it"; else echo "no firewall in this image: nothing to open"; fi
install -d /usr/share/applications /usr/lib/systemd/user
if [ -x /usr/bin/hearth-nearby ]; then
  cat > /usr/share/applications/hearth-nearby.desktop <<DESKTOP
[Desktop Entry]
Name=Nearby Share
GenericName=File Sharing
Comment=Send and receive files with phones and computers on the same network (works with LocalSend)
Exec=/usr/bin/hearth-nearby %F
Icon=hearth-nearby
Type=Application
Categories=Network;FileTransfer;Utility;
Keywords=localsend;share;send;receive;nearby;airdrop;transfer;phone;files;
DESKTOP
fi
if [ -x /usr/bin/hearth-connect ]; then
  cat > /usr/share/applications/hearth-connect.desktop <<DESKTOP
[Desktop Entry]
Name=Hearth Connect
GenericName=Phone Link
Comment=Link your phone: files, notifications, clipboard, phone as touchpad, music, find my phone (works with KDE Connect)
Exec=/usr/bin/hearth-connect
Icon=hearth-connect
Type=Application
Categories=Network;Utility;
Keywords=kde connect;kdeconnect;phone;android;iphone;notifications;clipboard;remote;touchpad;
DESKTOP
  # The background service that keeps the phone linked, at every sign-in in both modes, but only while the person has
  # turned Phone link on (Settings › Phone, Quick Access, or the Hearth Connect window): ExecCondition checks first
  # (off: the unit is skipped, not failed), and the service exits at once if it's off anyway. Nothing listens on the
  # network before they ask for it, and a skipped user unit can't hold up the session.
  cat > /usr/lib/systemd/user/hearth-connect.service <<UNIT
[Unit]
Description=Hearth Connect (your phone, linked; KDE Connect's protocol)

[Service]
ExecCondition=/usr/bin/hearth-connect --enabled-check
ExecStart=/usr/bin/hearth-connect --daemon
Restart=on-failure
RestartSec=5

[Install]
WantedBy=default.target
UNIT
  systemctl --global enable hearth-connect.service 2>/dev/null \
    || { mkdir -p /etc/systemd/user/default.target.wants && ln -sf /usr/lib/systemd/user/hearth-connect.service /etc/systemd/user/default.target.wants/hearth-connect.service; }
fi
# ---- end of Nearby Share and Hearth Connect

# ---- Hearth Link (hosts/hearth-link): your Hearth devices paired, Hearth data kept in sync, games copied between them.
# Built with the app (base-peppermint.yml) and carried in os/nimbus-app. A small user service, started with every session
# (default.target): it answers only paired devices (and pairing while a code is showing), stays quiet while a game
# runs (Hearth's hearth-playing file), and gives way to anything else under load (low CPU/IO weight). Its UDP ports
# open to the local network only, through hearth-link-firewall.
if [ -x "/ctx/nimbus-app/hearth-link" ]; then
  install -Dm755 /ctx/nimbus-app/hearth-link /usr/bin/hearth-link
  if ldd /usr/bin/hearth-link | grep "not found"; then echo "warning: hearth-link is missing the libraries above"; rm -f /usr/bin/hearth-link; fi
fi
if [ -x /usr/bin/hearth-link ]; then
  install -d /usr/lib/systemd/user/default.target.wants
  cat > /usr/lib/systemd/user/hearth-link.service <<UNIT
[Unit]
Description=Hearth Link (your Hearth devices: sync and game copies)
After=network-online.target

[Service]
ExecStart=/usr/bin/hearth-link serve
Restart=on-failure
RestartSec=3
Nice=10
CPUWeight=20
IOWeight=20
IOSchedulingClass=best-effort
IOSchedulingPriority=7

[Install]
WantedBy=default.target
UNIT
  ln -sf ../hearth-link.service /usr/lib/systemd/user/default.target.wants/hearth-link.service
fi
# ---- end of Hearth Link

# ==== Hearth Paint, the emoji picker, Hearth Fonts, Hearth Theater, and Settings › Accessibility (hosts/hearth-paint,
# hearth-emoji, hearth-fonts, hearth-gamma, hearth-theater, desktop/shell/hearth-access): built by CI next to the Hearth app and carried in
# os/nimbus-app (their icons are in the Hearth icon set, installed above). The emoji picker types with wtype and copies with wl-copy; Fonts uses fontconfig;
# Settings › Accessibility uses Orca (the screen reader, with speech-dispatcher and eSpeak NG) and xprop (gamescope's
# zoom and colour filters in Game Mode). Each app is left out if it didn't build or can't find its libraries.
optional orca speech-dispatcher espeak-ng at-spi2-core fontconfig wtype wl-clipboard x11-utils
# hearth_part_start NAME BUILT-IN [START]: START (default /usr/bin/NAME) is the Hearth Store's two-line start (1.18, every
# Hearth part in the Store): the Store's newer copy only when you installed one (hearth-part: made for this Hearth OS,
# hasn't failed, never as root; one that closes right after starting goes back to the built-in one at once), else the
# built-in program exactly as before.
hearth_part_start() {
  _s="${3:-/usr/bin/$1}"
  install -d "$(dirname "$_s")"
  printf '#!/bin/sh\n# Hearth %s: the Hearth Store'"'"'s newer copy when one is installed (hearth-part), else the built-in program.\n[ -n "$HOME" ] && [ -e "$HOME/.local/share/hearth/parts/%s/part.json" ] && [ -x /usr/libexec/hearth/hearth-part ] && exec /usr/libexec/hearth/hearth-part run %s %s "$@"\nexec %s "$@"\n' "$1" "$1" "$1" "$2" "$2" > "$_s"
  chmod 755 "$_s"
  sh -n "$_s"
}
for app in hearth-paint hearth-emoji hearth-fonts hearth-gamma hearth-theater; do
  [ -x "/ctx/nimbus-app/$app" ] || { echo "warning: $app wasn't built, so it's left out"; continue; }
  install -Dm755 "/ctx/nimbus-app/$app" "/usr/bin/$app"
  if ldd "/usr/bin/$app" | grep "not found"; then echo "warning: $app needs libraries this image doesn't have (above); left out"; rm -f "/usr/bin/$app"; fi
done
# hearth-gamma (Desktop Mode's colour filter, a Hearth gaming piece) updates from the Hearth Store: the program in
# /usr/libexec/hearth/apps, /usr/bin/hearth-gamma its two-line start.
if [ -x /usr/bin/hearth-gamma ]; then
  install -Dm755 /usr/bin/hearth-gamma /usr/libexec/hearth/apps/hearth-gamma
  hearth_part_start hearth-gamma /usr/libexec/hearth/apps/hearth-gamma
fi
install -d /usr/share/applications
if [ -x /usr/bin/hearth-paint ]; then
  cat > /usr/share/applications/hearth-paint.desktop <<DESKTOP
[Desktop Entry]
Name=Paint
GenericName=Drawing
Comment=Draw, and mark up pictures and screenshots
Exec=/usr/bin/hearth-paint %f
Icon=hearth-paint
Type=Application
Categories=Graphics;2DGraphics;RasterGraphics;
MimeType=image/png;image/jpeg;image/webp;image/bmp;image/gif;
Keywords=paint;draw;drawing;sketch;annotate;markup;screenshot;picture;image;crop;
StartupWMClass=hearth-paint
DESKTOP
fi
if [ -x /usr/bin/hearth-emoji ]; then
  cat > /usr/share/applications/hearth-emoji.desktop <<DESKTOP
[Desktop Entry]
Name=Emoji & Symbols
Comment=Type emoji, symbols and special characters into any app (Super+.)
Exec=/usr/bin/hearth-emoji
Icon=hearth-emoji
Type=Application
Categories=Utility;
Keywords=emoji;emoticon;smiley;symbol;character;special;accent;kaomoji;unicode;
StartupWMClass=hearth-emoji
DESKTOP
fi
if [ -x /usr/bin/hearth-fonts ]; then
  cat > /usr/share/applications/hearth-fonts.desktop <<DESKTOP
[Desktop Entry]
Name=Fonts
GenericName=Font Viewer
Comment=See your fonts, and install or remove fonts
Exec=/usr/bin/hearth-fonts %f
Icon=hearth-fonts
Type=Application
Categories=Utility;
MimeType=font/ttf;font/otf;font/collection;font/sfnt;application/x-font-ttf;application/x-font-otf;application/vnd.ms-opentype;
Keywords=font;fonts;typeface;ttf;otf;install;
StartupWMClass=hearth-fonts
DESKTOP
  # Font files open in it (Hearth Files too): its MimeType, made the default with the others (Hearth's default apps, below).
fi
if [ -x /usr/bin/hearth-theater ]; then
  cat > /usr/share/applications/hearth-theater.desktop <<DESKTOP
[Desktop Entry]
Name=Theater
GenericName=Video Sites
Comment=Your own wall of video sites, full screen and controller-ready
Exec=/usr/bin/hearth-theater
Icon=hearth-theater
Type=Application
Categories=AudioVideo;Video;
Keywords=video;tv;movies;anime;shows;watch;streaming;theater;
StartupWMClass=hearth-theater
DESKTOP
fi
cat > /usr/share/applications/hearth-accessibility.desktop <<DESKTOP
[Desktop Entry]
Name=Accessibility
Comment=Magnifier, colour filters, screen reader, bigger text
Exec=/usr/bin/hearth-settings accessibility
Icon=hearth-accessibility
Type=Application
Categories=Settings;Accessibility;
Keywords=accessibility;a11y;magnifier;zoom;screen reader;orca;colour;color;filter;contrast;text size;
DESKTOP
update-desktop-database /usr/share/applications >/dev/null 2>&1 || true
# ==== end Hearth Paint, Emoji, Fonts and Accessibility

# CI builds the app in a debian:trixie container, so every library it links must be here under the same name.
if ldd /usr/lib/nimbus/nimbus | grep "not found"; then
  echo "The Hearth app needs libraries this image doesn't have (above)"; exit 1
fi

# ---- Hearth Terminal (hosts/hearth-terminal): built by CI next to the Hearth app (base-*.yml) and carried in
# os/nimbus-app. Mantel opens it for its terminal (desktop/open.sh); its menu entry (hearth-terminal.desktop) and
# Mantel's xdg-terminal-exec list come from os/system_files. foot stays installed as the fallback.
if [ -x /ctx/nimbus-app/hearth-terminal ]; then
  install -Dm755 /ctx/nimbus-app/hearth-terminal /usr/bin/hearth-terminal
  # A terminal that can't start is worse than none: then Mantel falls back to foot.
  if ldd /usr/bin/hearth-terminal | grep 'not found'; then echo "Hearth Terminal needs libraries this image doesn't have (above); left out"; rm -f /usr/bin/hearth-terminal; fi
  # Debian's "the terminal" for apps that ask for one (foot stays registered as the fallback).
  if [ -x /usr/bin/hearth-terminal ]; then update-alternatives --install /usr/bin/x-terminal-emulator x-terminal-emulator /usr/bin/hearth-terminal 60 || true; fi
fi
# ---- end of Hearth Terminal

# ==================================================================== Hearth Recorder, Camera and Share
# (hosts/hearth-recorder, hosts/hearth-camera, hosts/hearth-share; built with the app by base-peppermint.yml, tested
# by capture-apps.yml.) Hearth's screen recorder (instant replay and a sound recorder too), webcam app and screen
# sharing. What they run:
#  - ffmpeg (Debian's has every encoder: VA-API, NVENC, libx264, Opus, MP3)
#  - wf-recorder and slurp: capturing Mantel's desktop, an area too
#  - gpu-screen-recorder: capture and encoding on the graphics card in Game Mode and Desktop Mode, and its own
#    instant replay. Debian 13 doesn't package it, so CI builds it in trixie (gsr/ in the app's folder);
#    gsr-kms-server needs CAP_SYS_ADMIN to read the screen.
#  - GStreamer with PipeWire's plugin: Game Mode (gamescope's own stream) without gpu-screen-recorder, and Share there
#  - pactl and pw-dump (sound sources, gamescope's stream), v4l-utils (cameras), qrencode (Share's QR code)
optional ffmpeg wf-recorder slurp pulseaudio-utils pipewire-bin gstreamer1.0-tools gstreamer1.0-pipewire gstreamer1.0-plugins-good \
  gstreamer1.0-plugins-bad gstreamer1.0-plugins-ugly gstreamer1.0-libav v4l-utils libnotify-bin qrencode libcap2-bin
if [ -x /ctx/nimbus-app/gsr/gpu-screen-recorder ] && ! command -v gpu-screen-recorder >/dev/null; then
  # Its libraries (most come with ffmpeg and PipeWire already).
  optional libpulse0 libva2 libva-drm2 libdrm2 libwayland-client0 libwayland-egl1 libcap2 libxdamage1 libxcomposite1 libxrandr2 libvulkan1 libegl1 libgl1
  install -Dm755 /ctx/nimbus-app/gsr/gpu-screen-recorder /usr/bin/gpu-screen-recorder
  [ -x /ctx/nimbus-app/gsr/gsr-kms-server ] && install -Dm755 /ctx/nimbus-app/gsr/gsr-kms-server /usr/bin/gsr-kms-server
  if ldd /usr/bin/gpu-screen-recorder | grep 'not found'; then
    echo "warning: gpu-screen-recorder needs libraries this image doesn't have (above); left out"; rm -f /usr/bin/gpu-screen-recorder /usr/bin/gsr-kms-server
  fi
fi
# Without its capability gpu-screen-recorder asks for the password every time it records.
if [ -x /usr/bin/gsr-kms-server ]; then setcap cap_sys_admin+ep /usr/bin/gsr-kms-server || echo "warning: couldn't give gsr-kms-server its capability"; fi
for app in hearth-recorder hearth-camera hearth-share; do
  if [ -x "/ctx/nimbus-app/$app" ]; then
    install -Dm755 "/ctx/nimbus-app/$app" "/usr/bin/$app"
    # One that can't start is left out (its menu entry too).
    if ldd "/usr/bin/$app" | grep 'not found'; then echo "warning: $app needs libraries this image doesn't have (above); left out"; rm -f "/usr/bin/$app"; fi
  fi
done
if [ -x /usr/bin/hearth-recorder ] || [ -x /usr/bin/hearth-camera ] || [ -x /usr/bin/hearth-share ]; then
  # Their menu entries (ids starting with "hearth": Mantel's app menu lists them as Hearth's own apps).
  install -d /usr/share/applications
  if [ -x /usr/bin/hearth-recorder ]; then
    cat > /usr/share/applications/hearth-recorder.desktop <<DESKTOP
[Desktop Entry]
Name=Recorder
GenericName=Screen Recorder
Comment=Record the screen, a game or your voice, and keep instant replays of games
Exec=/usr/bin/hearth-recorder
Icon=hearth-recorder
Type=Application
Categories=AudioVideo;Video;Recorder;
Keywords=record;screen;recording;video;capture;replay;clip;game;microphone;voice;sound;
StartupNotify=true
StartupWMClass=hearth-recorder
Actions=sound;

[Desktop Action sound]
Name=Sound recorder
Exec=/usr/bin/hearth-recorder --sound
DESKTOP
  fi
  if [ -x /usr/bin/hearth-camera ]; then
    cat > /usr/share/applications/hearth-camera.desktop <<DESKTOP
[Desktop Entry]
Name=Camera
GenericName=Webcam
Comment=Take photos and videos with your webcam
Exec=/usr/bin/hearth-camera
Icon=hearth-camera
Type=Application
Categories=AudioVideo;Video;Graphics;Photography;
Keywords=camera;webcam;photo;selfie;video;picture;
StartupNotify=true
StartupWMClass=hearth-camera
DESKTOP
  fi
  if [ -x /usr/bin/hearth-share ]; then
    cat > /usr/share/applications/hearth-share.desktop <<DESKTOP
[Desktop Entry]
Name=Share Screen
GenericName=Screen Sharing
Comment=Show this screen on a TV, phone or another computer (web browser or Moonlight)
Exec=/usr/bin/hearth-share
Icon=hearth-share
Type=Application
Categories=Network;AudioVideo;
Keywords=share;screen;cast;mirror;tv;stream;moonlight;miracast;chromecast;browser;
StartupNotify=true
StartupWMClass=hearth-share
DESKTOP
  fi
fi
# ==================================================================== end of Hearth Recorder, Camera and Share
# ------------------------------------------------------------------ Hearth's gaming apps (hosts/hearth-gaming)
# Controller Lab, Saves, Mods and Hearth Games: built with the app (base-peppermint.yml) and carried in os/nimbus-app; their icons come
# with Hearth's icon set (branding/icons, above: Icon=hearth-controller-lab ...). Desktop Mode lists them
# with Hearth's own apps (their ids start with "hearth"); Game Mode opens them from Settings › Controls and a
# game's ⋯ menu (hearth-core gaming_apps.rs). Saves' hourly timer is on for everyone and does nothing until a
# schedule is chosen in Saves (hearth-saves --auto). Mods unpacks .7z and .rar files with bsdtar.
command -v bsdtar >/dev/null || echo "warning: bsdtar is missing, so Mods can only unpack .zip files"
gaming_entry() {   # id, name, generic name, comment, keywords
  [ -x "/usr/bin/$1" ] || return 0
  cat > "/usr/share/applications/$1.desktop" <<DESKTOP
[Desktop Entry]
Name=$2
GenericName=$3
Comment=$4
Exec=/usr/bin/$1
Icon=$1
Type=Application
Categories=Game;Utility;
Keywords=$5
StartupNotify=true
StartupWMClass=$1
DESKTOP
}
install -d /usr/share/applications
# Each one updates from the Hearth Store (1.18): the program in /usr/libexec/hearth/apps, /usr/bin/<app> its two-line start.
for app in hearth-controller-lab hearth-saves hearth-mods hearth-gamestore; do
  [ -x "/ctx/nimbus-app/$app" ] || { echo "warning: $app wasn't built, so this image goes without it"; continue; }
  install -Dm755 "/ctx/nimbus-app/$app" "/usr/libexec/hearth/apps/$app"
  if ldd "/usr/libexec/hearth/apps/$app" | grep "not found"; then echo "warning: $app needs the libraries above; left out"; rm -f "/usr/libexec/hearth/apps/$app"; continue; fi
  hearth_part_start "$app" "/usr/libexec/hearth/apps/$app"
done
gaming_entry hearth-controller-lab "Controller Lab" "Controller Tester" "Test every button, stick, trigger, gyro and rumble; measure stick drift and calibrate" "controller;gamepad;joystick;test;tester;calibrate;drift;deadzone;rumble;gyro;battery;"
gaming_entry hearth-saves "Saves" "Game Save Backup" "Back up and restore your games' saves, and move them to another PC" "save;saves;backup;restore;game;steam;proton;usb;"
gaming_entry hearth-mods "Mods" "Mod Manager" "Install mods for your games, turn them on and off, and choose their order" "mod;mods;modding;manager;nexus;game;"
gaming_entry hearth-gamestore "Hearth Games" "Game Store" "Your GOG, Epic Games and Battle.net games: sign in, install, play and uninstall" "gog;epic;epic games;battle.net;battlenet;blizzard;store;games;library;install;heroic;"
if [ -x /usr/bin/hearth-saves ]; then
  install -d /usr/lib/systemd/user/timers.target.wants
  cat > /usr/lib/systemd/user/hearth-saves-auto.service <<'UNIT'
[Unit]
Description=Hearth Saves: scheduled game save backup

[Service]
Type=oneshot
ExecStart=/usr/bin/hearth-saves --auto
Nice=10
IOSchedulingClass=idle
UNIT
  cat > /usr/lib/systemd/user/hearth-saves-auto.timer <<'UNIT'
[Unit]
Description=Hearth Saves: look every hour whether a scheduled backup is due

[Timer]
OnBootSec=10min
OnUnitActiveSec=1h
Persistent=true

[Install]
WantedBy=timers.target
UNIT
  ln -sf ../hearth-saves-auto.timer /usr/lib/systemd/user/timers.target.wants/hearth-saves-auto.timer
fi
# Hearth Mods and Nexus Mods: the site's "Mod Manager Download" button opens nxm:// links, which go to Hearth Mods'
# download queue (hearth-mods --nxm; hearth-system makes it the default for them with Hearth's other apps). Mods put in
# with the overlay (fuse-overlayfs) are laid over their games again at each sign-in (hearth-mods --remount).
if [ -x /usr/bin/hearth-mods ]; then
  cat > /usr/share/applications/hearth-mods-nxm.desktop <<'DESKTOP'
[Desktop Entry]
Name=Mods (Nexus Mods downloads)
Comment=Downloads a mod from Nexus Mods' "Mod Manager Download" button
Exec=/usr/bin/hearth-mods --nxm %u
Icon=hearth-mods
Type=Application
NoDisplay=true
MimeType=x-scheme-handler/nxm;
DESKTOP
  install -d /usr/lib/systemd/user/default.target.wants
  cat > /usr/lib/systemd/user/hearth-mods-remount.service <<'UNIT'
[Unit]
Description=Hearth Mods: lay overlay mods over their games again

[Service]
Type=oneshot
ExecStart=/usr/bin/hearth-mods --remount

[Install]
WantedBy=default.target
UNIT
  ln -sf ../hearth-mods-remount.service /usr/lib/systemd/user/default.target.wants/hearth-mods-remount.service
fi
# Wabbajack modlists: jackify-engine (Jackify's native Linux build of wabbajack-cli; GPL-3.0, source:
# https://github.com/Omni-guides/dev-jackify-engine), the newest Linux release, in /usr/lib/hearth/jackify-engine
# (hearth-gaming wabbajack.rs). Without it, Hearth Mods downloads it on first use.
if [ "$(uname -m)" = x86_64 ]; then
  jurl="$(curl -fsSL --retry 3 https://api.github.com/repos/Omni-guides/dev-jackify-engine/releases/latest \
    | grep -oE '"browser_download_url": *"[^"]*linux[^"]*x64[^"]*\.tar\.gz"' | head -n1 | sed -E 's/.*"(https[^"]+)"/\1/')" || true
  jtag="$(curl -fsSL --retry 3 https://api.github.com/repos/Omni-guides/dev-jackify-engine/releases/latest | grep -oE '"tag_name": *"[^"]+"' | head -n1 | sed -E 's/.*"([^"]+)"$/\1/')" || true
  if [ -n "$jurl" ] && curl -fsSL --retry 3 -o /tmp/jackify-engine.tar.gz "$jurl"; then
    rm -rf /tmp/jackify-engine && mkdir -p /tmp/jackify-engine && tar -xzf /tmp/jackify-engine.tar.gz -C /tmp/jackify-engine
    jbin="$(find /tmp/jackify-engine -type f -name jackify-engine | head -n1)"
    if [ -n "$jbin" ]; then
      rm -rf /usr/lib/hearth/jackify-engine && mkdir -p /usr/lib/hearth
      cp -a "$(dirname "$jbin")" /usr/lib/hearth/jackify-engine
      chmod 755 /usr/lib/hearth/jackify-engine/jackify-engine
      printf '%s\n' "$jtag" > /usr/lib/hearth/jackify-engine/hearth-version.txt
      printf 'jackify-engine %s, GPL-3.0 (based on Wabbajack, GPL-3.0).\nSource: https://github.com/Omni-guides/dev-jackify-engine\n' "$jtag" > /usr/lib/hearth/jackify-engine/SOURCE.txt
    else echo "warning: the jackify-engine download has no jackify-engine in it; Hearth Mods downloads it on first use"; fi
    rm -rf /tmp/jackify-engine /tmp/jackify-engine.tar.gz
  else echo "warning: couldn't download jackify-engine; Hearth Mods downloads it on first use"; fi
fi
# ---- end of Hearth's gaming apps

# The session (Game Mode + Desktop Mode), installed to the system paths instead of /usr/local.
install -Dm755 /ctx/session/nimbus-session /usr/bin/nimbus-session
install -Dm755 /ctx/session/nimbus-mode /usr/bin/nimbus-mode
install -Dm755 /ctx/session/nimbus-watchdog /usr/libexec/nimbus/nimbus-watchdog
mkdir -p /usr/share/wayland-sessions /usr/share/nimbus
sed 's#/usr/local/bin/nimbus-session#/usr/bin/nimbus-session#g' /ctx/session/nimbus.desktop > /usr/share/wayland-sessions/nimbus.desktop
# "Hearth Classic" on the login screen too (Mantel). 1.13's "KDE Plasma (Hearth)" / "GNOME (Hearth)" entries are
# gone with those choices (retired in 1.14); a login screen that remembers one starts Hearth's first entry instead, and
# nimbus-session --desktop=kde|gnome still opens Mantel with the notice.
sed 's#/usr/local/bin/nimbus-session#/usr/bin/nimbus-session#g' /ctx/session/hearth-classic.desktop > /usr/share/wayland-sessions/hearth-classic.desktop
rm -f /usr/share/wayland-sessions/hearth-plasma.desktop /usr/share/wayland-sessions/hearth-cosmic.desktop \
  /usr/share/wayland-sessions/hearth-kde.desktop /usr/share/wayland-sessions/hearth-gnome.desktop
# KDE's and GNOME's own login entries would start them without Hearth's session (a KDE Plasma or GNOME someone
# downloaded in 1.13 stays in their writable system until they remove it): moved aside (dpkg-divert, so their
# packages put them in /usr/share/hearth/desktop-sessions instead).
mkdir -p /usr/share/hearth/desktop-sessions
for f in wayland-sessions/plasma.desktop wayland-sessions/plasmawayland.desktop xsessions/plasma.desktop xsessions/plasmax11.desktop \
         wayland-sessions/gnome.desktop wayland-sessions/gnome-wayland.desktop xsessions/gnome.desktop xsessions/gnome-xorg.desktop \
         wayland-sessions/gnome-classic.desktop wayland-sessions/gnome-classic-wayland.desktop xsessions/gnome-classic.desktop xsessions/gnome-classic-xorg.desktop; do
  dpkg-divert --list "/usr/share/$f" | grep -q . || dpkg-divert --local --no-rename --divert "/usr/share/hearth/desktop-sessions/$(echo "$f" | tr / -)" --add "/usr/share/$f"
done
cp -a /ctx/desktop /usr/share/nimbus/desktop
# 1.14: Hearth's own system sounds (desktop/sounds, GPL-3.0 like Hearth) as a freedesktop sound theme other apps can use too.
mkdir -p /usr/share/sounds && ln -sfn /usr/share/nimbus/desktop/sounds/hearth /usr/share/sounds/hearth || echo "warning: couldn't link Hearth's sound theme"
# Hearth's own login screen uses Mantel's on-screen keyboard: its board, keys and engine, copied next to the greeter.
mkdir -p /usr/share/hearth/greeter
cp -a /usr/share/nimbus/desktop/shell/OskBoard.qml /usr/share/nimbus/desktop/shell/OskKey.qml /usr/share/hearth/greeter/
rm -rf /usr/share/hearth/greeter/osk && mkdir -p /usr/share/hearth/greeter/osk
cp -a /usr/share/nimbus/desktop/shell/osk/hearth-osk.js /usr/share/hearth/greeter/osk/
chmod 755 /usr/share/nimbus/desktop/labwc/autostart /usr/share/nimbus/desktop/kwin/autostart /usr/share/nimbus/desktop/open.sh /usr/share/nimbus/desktop/theme/apply.sh /usr/share/nimbus/desktop/shell/hearth-pad /usr/share/nimbus/desktop/shell/hearth-buttons /usr/share/nimbus/desktop/shell/hearth-controller /usr/share/nimbus/desktop/shell/hearth-power /usr/share/nimbus/desktop/shell/hearth-browser /usr/share/nimbus/desktop/shell/hearth-tasks /usr/share/nimbus/desktop/shell/hearth-files /usr/share/nimbus/desktop/shell/hearth-your-desktop /usr/share/nimbus/desktop/shell/hearth-companion /usr/share/nimbus/desktop/shell/hearth-winapps /usr/bin/hearth-winapps /usr/share/nimbus/desktop/shell/hearth_proton_run.py /usr/bin/hearth-proton-run /usr/bin/hearth-filemanager /usr/bin/hearth-settings /usr/bin/hearth-wallpaper
# Server mode (docs/SERVER-MODE.md): its helper and its labwc's autostart (the session runs them only when the owner turned
# Server mode on; nothing here is enabled or started).
chmod 755 /usr/share/nimbus/desktop/shell/hearth-server-mode /usr/share/nimbus/desktop/shell/hearth-colibri /usr/share/nimbus/desktop/server/labwc/autostart
# hearth-debbox (.deb files through Hearth's Debian box) for terminal users too, and the Install Package window's
# launcher (the .deb handler).
chmod 755 /usr/share/nimbus/desktop/shell/hearth-debbox /usr/share/nimbus/desktop/shell/hearth-flatpak /usr/bin/hearth-install-package
ln -sfn /usr/share/nimbus/desktop/shell/hearth-debbox /usr/bin/hearth-debbox
# hearth-ai-check as a command (the owner, Nov 24, 2026: he had to type python3 /usr/share/nimbus/desktop/shell/hearth-ai-check
# status): which AI answers, Describe it's pick, speeds. Read only unless Settings changes a pick through it.
chmod 755 /usr/share/nimbus/desktop/shell/hearth-ai-check
ln -sfn /usr/share/nimbus/desktop/shell/hearth-ai-check /usr/bin/hearth-ai-check
# Screens and screenshots on both of Mantel's compositors (1.14, docs/SCREENS.md): hearth-screens (Settings › Display,
# restore at start) and hearth-screen-power (screen off when idle). Under KWin they use kscreen-doctor (libkscreen-bin:
# KWin's output management and DPMS) and KWin's D-Bus. KWin answers its screenshot interface only for a program whose
# .desktop file lists it, found by the program's executable: hearth-screens takes its screenshots through the small
# helper hearth-kwin-cast (hearth-kwin-cast.desktop), which answers only hearth-portal and hearth-screens. (1.14
# before this trusted a copy of Python, hearth-shot-python: any script it ran could take screenshots; it's gone.)
optional libkscreen-bin libkf6config-bin   # kscreen-doctor; kwriteconfig6 (KWin's Night Light and tearing settings, told to KWin)
chmod 755 /usr/share/nimbus/desktop/shell/hearth-screens /usr/share/nimbus/desktop/shell/hearth-screen-power /usr/bin/hearth-screenshot
rm -f /usr/libexec/nimbus/hearth-shot-python /usr/share/applications/hearth-screenshot.desktop
# Online accounts (docs/ONLINE-ACCOUNTS.md): `hearth-accounts` for Hearth's apps (list, token, events, mount). Nothing
# runs by itself; Google/Microsoft stay off until the owner's client ids are in /etc/hearth/online-accounts.json.
if [ -f /usr/share/nimbus/desktop/shell/hearth_accounts.py ]; then
  chmod 755 /usr/share/nimbus/desktop/shell/hearth_accounts.py
  ln -sfn /usr/share/nimbus/desktop/shell/hearth_accounts.py /usr/bin/hearth-accounts
fi
# Hearth OS's player count (desktop/shell/hearth-counter): the anonymous "I'm here" the Hearth app sent while it ran,
# 20 seconds after signing in and every 10 minutes, in Steam Game Mode and Desktop Mode alike. Off in Settings › About ›
# Privacy (countMe in desktop.json). docs/SETTINGS-MOVE.md.
chmod 755 /usr/share/nimbus/desktop/shell/hearth-counter
install -d /usr/lib/systemd/user/timers.target.wants
cat > /usr/lib/systemd/user/hearth-counter.service <<'UNIT'
[Unit]
Description=Hearth OS player count (anonymous; off in Settings › About › Privacy)

[Service]
Type=oneshot
ExecStart=/usr/bin/python3 /usr/share/nimbus/desktop/shell/hearth-counter ping
TimeoutStartSec=30
UNIT
cat > /usr/lib/systemd/user/hearth-counter.timer <<'UNIT'
[Unit]
Description=Hearth OS player count, every 10 minutes while you're signed in

[Timer]
OnActiveSec=20s
OnUnitActiveSec=10min
AccuracySec=30s

[Install]
WantedBy=timers.target
UNIT
ln -sf ../hearth-counter.timer /usr/lib/systemd/user/timers.target.wants/hearth-counter.timer
# Hearth Files' "Connect automatically" (hearth_netshares.py, docs/HEARTH-LINK.md): the shared folders you picked are
# opened in the background 30 seconds after signing in (Steam Game Mode and Desktop Mode alike) and every 3 minutes
# after, so a device that was asleep is picked up when it wakes. With none picked it ends at once. It's a user timer of
# its own: nothing in signing in, Game Mode or Steam waits for it, and its trouble stays its own.
cat > /usr/lib/systemd/user/hearth-files-autoconnect.service <<'UNIT'
[Unit]
Description=Hearth Files: open the shared folders that connect by themselves

[Service]
Type=oneshot
ExecStart=/usr/bin/python3 /usr/share/nimbus/desktop/shell/hearth-files net-autoconnect
TimeoutStartSec=90
Nice=10
UNIT
cat > /usr/lib/systemd/user/hearth-files-autoconnect.timer <<'UNIT'
[Unit]
Description=Hearth Files: connect shared folders by themselves while you're signed in

[Timer]
OnActiveSec=30s
OnUnitActiveSec=3min
AccuracySec=30s

[Install]
WantedBy=timers.target
UNIT
ln -sf ../hearth-files-autoconnect.timer /usr/lib/systemd/user/timers.target.wants/hearth-files-autoconnect.timer
# Hearth Input (controller layouts for games; python3-evdev and the uinput rule are already in the image).
if [ -f /usr/share/nimbus/desktop/shell/hearth-input ]; then chmod 755 /usr/share/nimbus/desktop/shell/hearth-input; fi
chmod 755 /usr/libexec/nimbus/*
echo "${NIMBUS_VERSION:-0.0.0}" > /usr/share/nimbus/version
# Quick Access over games: Handheld Daemon shows an overlay app over games (its QAM button) and holds the controllers
# for it. Here that app is Hearth's own Quick Access (desktop/shell/hearth-overlay: hosts/linux/src/overlay in Hearth
# Browser's Electron), installed as hhd-ui, and HHD_OVERLAY points at it so it wins over any other hhd-ui.
rm -f /usr/bin/hhd-ui.AppImage /usr/bin/hhd-ui-dbg
chmod 755 /usr/share/nimbus/desktop/shell/hearth-overlay
ln -sfn /usr/share/nimbus/desktop/shell/hearth-overlay /usr/bin/hhd-ui
mkdir -p /usr/lib/systemd/system/hhd.service.d
cat > /usr/lib/systemd/system/hhd.service.d/zz-hearth-overlay.conf <<'CONF'
# Hearth: Handheld Daemon's overlay app is Hearth's Quick Access (see os-bases/*/build.sh).
[Service]
Environment=HHD_OVERLAY=/usr/share/nimbus/desktop/shell/hearth-overlay
CONF
# Which Hearth this is (the Bazzite build has /usr/share/ublue-os/image-info.json for the same; the CachyOS build
# writes this same file).
cat > /usr/share/nimbus/image-info.json <<INFO
{"image-name": "hearth-peppermint", "image-ref": "ghcr.io/dragongamer9/hearth-peppermint", "image-tag": "testing", "base": "peppermint", "base-detail": "Debian 13 trixie", "kernel": "${KVER}", "nvidia": ${NVIDIA}, "version": "${NIMBUS_VERSION:-0.0.0}"}
INFO

# The Hearth app itself: the archived Game Mode in a window. Kept for what opens it at one page (Mantel's Settings,
# store sign-ins, Steam shortcuts of Hearth's games) but hidden from menus (docs/SETTINGS-MOVE.md).
cat > /usr/share/applications/nimbus.desktop <<DESKTOP
[Desktop Entry]
Name=Hearth
Comment=Controller-first game library
Exec=/usr/bin/nimbus --windowed
Icon=hearth
Type=Application
Categories=Game;
NoDisplay=true
DESKTOP

# ------------------------------------------------------------------ Hearth Settings and the Hearth look
# (the same as os/build_files/build.sh, except the file dialogs: no Plasma here, so GTK's)
cat > /usr/share/applications/hearth-files.desktop <<DESKTOP
[Desktop Entry]
Name=Files
GenericName=File Manager
Comment=Browse, copy and move your files, games, USB drives and SD cards
Exec=/usr/bin/hearth-filemanager %U
Icon=hearth-files
Type=Application
Categories=System;FileManager;Utility;
MimeType=inode/directory;x-directory/normal;application/zip;application/x-tar;application/x-compressed-tar;application/x-xz-compressed-tar;application/x-bzip2-compressed-tar;application/x-zstd-compressed-tar;application/gzip;application/x-gzip;application/x-xz;application/x-bzip2;application/zstd;application/x-7z-compressed;application/vnd.rar;application/x-rar;
Keywords=files;folder;explorer;browse;usb;sd;card;copy;move;
OnlyShowIn=Nimbus;
DESKTOP
# Folders open in Hearth Files in Desktop Mode (XDG_CURRENT_DESKTOP=Nimbus), and archives (it unpacks them): Hearth's
# default apps, below.
# ---- Hearth Text (hosts/hearth-text): Hearth OS's text editor, built by CI next to the Hearth app (base-*.yml) and
# carried in os/nimbus-app. Its menu entry (hearth-text.desktop, icon hearth-text from the Hearth icon set) comes from
# os/system_files. In Desktop
# Mode it opens text files, scripts, settings files and logs (its MimeType: Hearth's default apps, below), and Hearth
# Files opens text-like files without an app in it.
if [ -x /ctx/nimbus-app/hearth-text ]; then
  install -Dm755 /ctx/nimbus-app/hearth-text /usr/bin/hearth-text
  # An editor that can't start is worse than none: then text files open in whatever else is installed.
  if ldd /usr/bin/hearth-text | grep 'not found'; then
    echo "::warning title=Hearth Text::it needs libraries this image doesn't have, so it's left out: $(ldd /usr/bin/hearth-text | grep 'not found' | tr -s ' \t' ' ' | tr '\n' '|' | cut -c1-400)"
    rm -f /usr/bin/hearth-text
  fi
else
  echo "::warning title=Hearth Text::the Hearth app's build didn't carry hearth-text (os/nimbus-app), so the image has no Hearth Text"
fi
if [ -x /usr/bin/hearth-text ]; then
  command -v update-desktop-database >/dev/null && update-desktop-database -q /usr/share/applications || true
fi
# ---- end of Hearth Text
# ---- Hearth's pure-Rust apps (1.18, Debian again; base-peppermint.yml builds them in trixie): the ones the Fedora
# edition had (Settings, Files, Task Manager, Store, Resource monitor, System Restore, Reliability history, Capture,
# Notes, Server, the file chooser, the controller, Ideas) and hearth-layout. Each program in /usr/libexec/hearth/apps,
# and /usr/bin/<name> the Store's two-line start: the Hearth Store's newer copy only when one is installed (hearth-part
# checks it's for this Hearth OS and hasn't failed), else the built-in one. Mantel's own apps keep their names; these
# are the -app ones Mantel in Rust and the Store open. One that wasn't built or can't start is left out.
# Only the apps that were in Hearth OS 1.18 are built in (the owner, Nov 27: "just because we add apps don't make them
# built in or installed by default"). Every app made since is a Store app: not in the image, you Get it from the Hearth
# Store (its Store copy in your home folder, with its menu entry). hosts/linux/test/test_store_only_apps.py fails when an
# app is added here, or listed as built in, without being on its list of built-in apps.
STORE_ONLY_APPS="hearth-retro-app hearth-retro-to-steam-app hearth-studio-app hearth-beat-maker-app hearth-game-fixer hearth-proton-manager hearth-overlay hearth-bottles hearth-3d hearth-lights-app hearth-remap-app hearth-mouse-app hearth-shield-app hearth-listen-app hearth-imagine-app hearth-passwords-app hearth-cloud-app hearth-home-app hearth-forge-app hearth-cleanup-app hearth-memory-app"
for b in hearth-task-manager hearth-system-restore hearth-reliability-history hearth-settings-app hearth-files-app hearth-file-chooser hearth-capture-app hearth-pad-host hearth-store-app hearth-server-app hearth-resmon-app hearth-notes-app hearth-ideas-app hearth-layout; do
  [ -x "/ctx/nimbus-app/hearth-ui/$b" ] || { echo "warning: $b wasn't built, so this image goes without it"; continue; }
  # (Mantel's own command of the same name, if there is one, stays: the Rust one is used only where nothing else is.)
  [ -e "/usr/bin/$b" ] && { echo "note: /usr/bin/$b is already Mantel's; the Rust one goes to /usr/libexec/hearth/apps only"; install -Dm755 "/ctx/nimbus-app/hearth-ui/$b" "/usr/libexec/hearth/apps/$b"; continue; }
  install -Dm755 "/ctx/nimbus-app/hearth-ui/$b" "/usr/libexec/hearth/apps/$b"
  if [ "$(ldd "/usr/libexec/hearth/apps/$b" 2>&1 | grep -c 'not found' || true)" != 0 ]; then
    echo "::warning title=Hearth's pure-Rust apps::$b can't start here (missing $(ldd /usr/libexec/hearth/apps/$b | grep 'not found' | awk '{print $1}' | tr '\n' ' ')), left out"
    rm -f "/usr/libexec/hearth/apps/$b"
    continue
  fi
  printf '#!/bin/sh\n# Hearth %s: the Hearth Store'"'"'s newer copy when one is installed (hearth-part), else the built-in program.\n[ -n "$HOME" ] && [ -e "$HOME/.local/share/hearth/parts/%s/part.json" ] && [ -x /usr/libexec/hearth/hearth-part ] && exec /usr/libexec/hearth/hearth-part run %s /usr/libexec/hearth/apps/%s "$@"\nexec /usr/libexec/hearth/apps/%s "$@"\n' "$b" "$b" "$b" "$b" "$b" > "/usr/bin/$b"
  chmod 755 "/usr/bin/$b"
  sh -n "/usr/bin/$b"
done
echo "::notice title=Hearth's pure-Rust apps::$(ls /usr/libexec/hearth/apps 2>/dev/null | tr '\n' ' ')"
# The Hearth Store on Debian (1.18; it was only in the Fedora image before): its list of apps, menu entry, icon and the
# daily-check user timer come from os/system_files; the timer is turned on only when the app is here (it only reads
# release pages and writes the Store's cache). Without the app, its entry and units go.
if [ -x /usr/bin/hearth-store-app ]; then
  python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); assert d["apps"], "no apps"' /usr/share/hearth/store/catalog.json \
    || { echo "::error title=Hearth Store::its list of apps (catalog.json) can't be read"; exit 1; }
  install -d /usr/lib/systemd/user/timers.target.wants
  ln -sf ../hearth-store-check.timer /usr/lib/systemd/user/timers.target.wants/hearth-store-check.timer
  echo "::notice title=Hearth Store::$(python3 -c 'import json; d=json.load(open("/usr/share/hearth/store/catalog.json")); print("%d apps in its list (serial %d)" % (len(d["apps"]), d.get("serial", 0)))')"
else
  rm -f /usr/share/applications/hearth-store.desktop /usr/lib/systemd/user/hearth-store-check.service /usr/lib/systemd/user/hearth-store-check.timer
fi
[ -x /usr/bin/hearth-notes-app ] || rm -f /usr/share/applications/hearth-notes.desktop
# Open-source apps in Rust (feature/open-source-apps; docs/mockups/checklists/open-source-*.md): Hearth Retro, Retro to
# Steam, Hearth Studio and Hearth Beat Maker, built in like Hearth's other hearth-ui apps (Built in, in the Store); each
# finds the open-source project it's built on and offers to install it from Flathub for you. No service, no timer.
# Not built: its entry goes too.
for app in retro:hearth-retro-app retro-to-steam:hearth-retro-to-steam-app studio:hearth-studio-app beat-maker:hearth-beat-maker-app; do
  [ -x "/usr/bin/${app#*:}" ] || rm -f "/usr/share/applications/hearth-${app%%:*}.desktop"
done
# The open-source apps (docs/mockups/open-source-apps): their menu entries only when the app was built.
for oss in listen imagine passwords cloud home; do
  [ -x "/usr/bin/hearth-$oss-app" ] || rm -f "/usr/share/applications/hearth-$oss.desktop"
done
# Hearth Forge (docs/mockups/checklists/hearth-forge.md): private, so its menu entry is hidden for everyone
# (NoDisplay); the owner opens it from the Store's private list. No service in the image: the app writes its own user
# service only when he sets it up on his Nvidia PC. Not built: its entry goes too.
[ -x /usr/bin/hearth-forge-app ] || rm -f /usr/share/applications/hearth-forge.desktop
# Store apps (STORE_ONLY_APPS above): none of their menu entries is in the image; each comes with its Store copy.
for b in $STORE_ONLY_APPS; do
  [ -e "/usr/bin/$b" ] && { echo "::error title=Store apps::$b is in the image but it's a Store app"; exit 1; }
  grep -lsE "^Exec=(/usr/bin/)?$b( |\$)" /usr/share/applications/*.desktop | xargs -r rm -f
done

# ---- Logitech G15 (hearth-g15, docs/G15.md): the keyboard's user service and command line, and its app (hearth-g15-app,
# menu entry hearth-g15-app.desktop from os/system_files), built by CI next to the
# Hearth app (base-peppermint.yml) and carried in os/nimbus-app. Its udev rule (70-hearth-g15.rules), user unit
# (hearth-g15.service: nothing waits for it, skipped without a G15) and sign-in entry come from os/system_files.
if [ -x /ctx/nimbus-app/hearth-g15 ]; then
  for b in hearth-g15 hearth-g15-app; do
    [ -x "/ctx/nimbus-app/$b" ] || continue
    install -Dm755 "/ctx/nimbus-app/$b" "/usr/bin/$b"
    if ldd "/usr/bin/$b" | grep 'not found'; then
      echo "::warning title=$b::it needs libraries this image doesn't have, so it's left out"
      rm -f "/usr/bin/$b"
    fi
  done
else
  echo "::warning title=hearth-g15::the Hearth app's build didn't carry hearth-g15 (os/nimbus-app), so this image has no G15 support"
fi
# ---- end of hearth-g15
# ---- Family and friends with Moonlight (hearth-family-app, docs/HEARTH-LINK.md): the question, the notice with Stop
# sharing now and the list of PCs that let this one connect, built by CI next to the Hearth app (base-peppermint.yml).
# Without it Hearth Link asks and tells with notifications (Allow / Deny, Stop sharing now).
if [ -x /ctx/nimbus-app/hearth-family-app ]; then
  install -Dm755 /ctx/nimbus-app/hearth-family-app /usr/bin/hearth-family-app
  if ldd /usr/bin/hearth-family-app | grep 'not found'; then
    echo "::warning title=hearth-family-app::it needs libraries this image doesn't have, so it's left out"
    rm -f /usr/bin/hearth-family-app
  fi
else
  echo "::warning title=hearth-family-app::the Hearth app's build didn't carry it, so Family and friends asks with notifications"
fi
# ---- end of hearth-family-app
cat > /usr/share/applications/hearth-tasks.desktop <<DESKTOP
[Desktop Entry]
Name=Task Manager
Comment=See what's running, close apps that stopped responding, and check performance
Exec=quickshell ipc -p /usr/share/nimbus/desktop/shell call tasks open
Icon=hearth-tasks
Type=Application
Categories=System;Monitor;
Keywords=task;process;end;kill;cpu;memory;gpu;performance;startup;
OnlyShowIn=Nimbus;
DESKTOP
cat > /usr/share/applications/hearth-settings.desktop <<DESKTOP
[Desktop Entry]
Name=Hearth Settings
Comment=Wi-Fi, Bluetooth, sound, display, controllers, accounts and updates
Exec=/usr/bin/hearth-settings
Icon=hearth-settings
Type=Application
Categories=Settings;
Keywords=wifi;bluetooth;sound;display;controller;update;
DESKTOP
# (Hearth's own app store, Apps / hearth-apps.desktop, is archived: Bazaar is the app store, installed for everyone by
# hearth-flatpak-setup. docs/ARCHIVED.md)
cat > /usr/share/applications/hearth-browser.desktop <<DESKTOP
[Desktop Entry]
Name=Hearth Browser
GenericName=Web Browser
Comment=Browse the web: Firefox with Hearth's settings
Exec=/usr/bin/hearth-browser %U
Icon=hearth-browser
Type=Application
Categories=Network;WebBrowser;
MimeType=text/html;application/xhtml+xml;x-scheme-handler/http;x-scheme-handler/https;
StartupWMClass=hearth-browser
StartupNotify=true
Actions=new-window;private-window;
Keywords=web;internet;browser;firefox;

[Desktop Action new-window]
Name=New window
Exec=/usr/bin/hearth-browser

[Desktop Action private-window]
Name=New private window
Exec=/usr/bin/hearth-browser --private-window
DESKTOP
# ------------------------------------------------------------------ Hearth Browser (Firefox)
# Hearth Browser is Mozilla's Firefox, unchanged, with Hearth's settings (os/system_files/usr/share/hearth-browser):
# install-firefox puts the newest release, checked against Mozilla's signed SHA256SUMS, in
# /usr/lib/hearth-browser/firefox and adds Hearth's parts (policies, look, start page, on-screen keyboard). It updates
# with the image (Firefox's own updater is off). /usr/bin/hearth-browser starts it with its own profile. The Electron
# build in /usr/lib/hearth-browser stays: it's the Quick Access overlay app (hearth-overlay).
python3 /usr/share/hearth-browser/install-firefox /usr/lib/hearth-browser/firefox

# Firefox's own libraries come with it; the system ones it links (GTK 3, X11, D-Bus...) must be in the image. Any
# still missing are looked up by file name and installed, so a new Firefox needing one more never ships broken.
ff_missing() { LD_LIBRARY_PATH=/usr/lib/hearth-browser/firefox ldd /usr/lib/hearth-browser/firefox/libxul.so /usr/lib/hearth-browser/firefox/firefox 2>/dev/null | awk '/not found/{print $1}' | sort -u; }   # Firefox's own libraries sit next to it
"${APT[@]}" libgtk-3-0t64 libdbus-glib-1-2 libx11-xcb1 libxcomposite1 libxdamage1 libxrandr2 libxtst6 libxt6t64 libasound2t64 || "${APT[@]}" libgtk-3-0 libdbus-glib-1-2 libx11-xcb1 libxcomposite1 libxdamage1 libxrandr2 libxtst6 libxt6 libasound2 || true
[ -z "$(ff_missing)" ] || echo "warning: Hearth Browser's Firefox is still missing: $(ff_missing | tr '\n' ' ')"
chmod 755 /usr/bin/hearth-browser /usr/share/hearth-browser/install-firefox
# Links open in it in Desktop Mode and Game Mode (XDG_CURRENT_DESKTOP=Nimbus), unless you pick another browser
# (Hearth's default apps, below). .deb files open in Install Package (Hearth's Debian box) the same way: its MimeType.

# ------------------------------------------------------------------ Hearth Player and Hearth Calculator
# ---- hosts/hearth-player and hosts/hearth-calculator, built by CI with the app (base-peppermint.yml) and carried in
# os/nimbus-app; their menu entries are os/system_files' hearth-player.desktop and hearth-calculator.desktop.
# The player plays through WebKitGTK (GStreamer: gstreamer1.0-libav is Debian's full FFmpeg) and edits with ffmpeg
# (Debian's has libx264, libx265 and every common decoder). What ended up in is in /usr/share/nimbus/media-codecs.txt.
"${APT[@]}" ffmpeg gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-libav gstreamer1.0-tools
optional gstreamer1.0-plugins-bad gstreamer1.0-plugins-ugly gstreamer1.0-vaapi
for app in hearth-player hearth-calculator; do
  if [ -x "/ctx/nimbus-app/$app" ]; then
    install -Dm755 "/ctx/nimbus-app/$app" "/usr/bin/$app"
    # An app that can't start is worse than none (its menu entry hides itself without it: TryExec).
    if ldd "/usr/bin/$app" | grep 'not found'; then echo "warning: $app needs libraries this image doesn't have (above); left out"; rm -f "/usr/bin/$app"; fi
  else
    echo "warning: $app wasn't built for this image"
  fi
done
# Videos, music and playlists open in Hearth Player: every type in hearth-player.desktop (os/system_files) is made
# its default with the other Hearth apps' (Hearth's default apps, below).
update-desktop-database /usr/share/applications 2>/dev/null || true
gtk-update-icon-cache -f -t /usr/share/icons/hicolor 2>/dev/null || true
# What plays and what edits: in the build log and in the image.
{
  echo "Hearth Player media support, $(date -u +%F)"
  echo "ffmpeg: $(ffmpeg -hide_banner -version 2>/dev/null | head -1 || echo missing)"
  echo "--- ffmpeg decoders"
  ffmpeg -hide_banner -decoders 2>/dev/null | awk '{print $2}' | grep -xE 'h264|hevc|av1|libdav1d|vp8|vp9|libvpx-vp9|mpeg2video|mpeg4|aac|mp3|mp3float|flac|opus|libopus|vorbis|ac3|eac3|dca|truehd|alac|wmav2|subrip|ass|mov_text' | tr '\n' ' ' || true
  echo; echo "--- ffmpeg encoders"
  ffmpeg -hide_banner -encoders 2>/dev/null | awk '{print $2}' | grep -xE 'libx264|libopenh264|libx265|h264_vaapi|hevc_vaapi|libsvtav1|libaom-av1|libvpx-vp9|libvpx|mpeg4|aac|libfdk_aac|libmp3lame|libopus|libvorbis|flac|pcm_s16le|wavpack|wmav2' | tr '\n' ' ' || true
  echo; echo "--- GStreamer (what WebKitGTK plays with)"
  for e in avdec_h264 avdec_h265 avdec_av1 openh264dec dav1ddec vp9dec vah264dec vah265dec avdec_aac faad avdec_mp3 mpg123audiodec flacdec opusdec vorbisdec avdec_ac3 matroskademux qtdemux webmmux; do
    if gst-inspect-1.0 --exists "$e" 2>/dev/null; then echo "$e yes"; else echo "$e no"; fi
  done | tr '\n' ' ' || true
  echo
} | tee /usr/share/nimbus/media-codecs.txt || true
# The same as a notice on the CI run (the image build's output reaches the workflow).
echo "::notice title=Hearth Player codecs::$(tr '\n' ' ' < /usr/share/nimbus/media-codecs.txt | cut -c1-3500)" || true
# ---- end of Hearth Player and Hearth Calculator


# ------------------------------------------------------------------ Hearth Photos and Hearth Documents
# (hosts/hearth-photos, hosts/hearth-documents) Hearth's picture viewer/editor and its reader for PDFs, e-books (EPUB)
# and comic books (CBZ), built by CI with the app (base-peppermint.yml) and carried in os/nimbus-app (their icons,
# hearth-photos and hearth-documents, come with the Hearth icon set above).
# Their menu entries and file types are set here, and they're the default apps for pictures and documents (Hearth's
# default apps, after the last app).
# libheif's tools let Photos open HEIC pictures from phones; wl-clipboard is how it copies a picture.
"${APT[@]}" libheif-examples libheif-plugin-libde265 wl-clipboard || true
for app in hearth-photos hearth-documents; do
  if [ -x "/ctx/nimbus-app/$app" ]; then
    install -Dm755 "/ctx/nimbus-app/$app" "/usr/bin/$app"
    if ldd "/usr/bin/$app" | grep "not found"; then echo "warning: $app is missing the libraries above"; fi
  fi
done
HEARTH_PICTURE_TYPES="image/jpeg;image/png;image/gif;image/webp;image/bmp;image/x-bmp;image/x-ms-bmp;image/tiff;image/svg+xml;image/avif;image/heic;image/heif;image/jxl;image/x-icon;image/vnd.microsoft.icon;image/apng;"
HEARTH_DOCUMENT_TYPES="application/pdf;application/x-pdf;application/epub+zip;application/vnd.comicbook+zip;application/x-cbz;"
if [ -x /usr/bin/hearth-photos ]; then
  cat > /usr/share/applications/hearth-photos.desktop <<DESKTOP
[Desktop Entry]
Name=Photos
GenericName=Picture Viewer
Comment=Look through your pictures, and crop, straighten or brighten them
Exec=/usr/bin/hearth-photos %U
TryExec=/usr/bin/hearth-photos
Icon=hearth-photos
Type=Application
Categories=Graphics;Viewer;RasterGraphics;2DGraphics;Photography;
MimeType=${HEARTH_PICTURE_TYPES}
Keywords=photo;picture;image;viewer;gallery;slideshow;crop;rotate;edit;
StartupNotify=true
StartupWMClass=hearth-photos
Actions=slideshow;

[Desktop Action slideshow]
Name=Slideshow of your Pictures
Exec=/usr/bin/hearth-photos --slideshow
DESKTOP
fi
if [ -x /usr/bin/hearth-documents ]; then
  cat > /usr/share/applications/hearth-documents.desktop <<DESKTOP
[Desktop Entry]
Name=Documents
GenericName=Document Viewer
Comment=Read PDFs, e-books and comic books
Exec=/usr/bin/hearth-documents %U
TryExec=/usr/bin/hearth-documents
Icon=hearth-documents
Type=Application
Categories=Office;Viewer;Graphics;
MimeType=${HEARTH_DOCUMENT_TYPES}
Keywords=pdf;document;viewer;reader;ebook;epub;book;comic;cbz;
StartupNotify=true
StartupWMClass=hearth-documents
DESKTOP
fi
# They're the defaults for those types with the other Hearth apps (Hearth's default apps, below).
gtk-update-icon-cache -q -f /usr/share/icons/hicolor 2>/dev/null || true
update-desktop-database -q /usr/share/applications 2>/dev/null || true
# ---- end of Hearth Photos and Hearth Documents
install -Dm644 /usr/share/nimbus/desktop/theme/Hearth.colors /usr/share/color-schemes/Hearth.colors
declare -A WALL=([fireside]="Fireside" [embers]="Embers" [ridge]="Dusk Ridge" [mark]="The Mark" [kiln]="Kiln"
  [cat]="Hearth Cat" [cabin]="Night Cabin" [lanterns]="Lanterns" [bloom]="Ember Bloom" [peaks]="Low Poly Peaks"
  [forge]="Forge Grid" [topo]="Cinder Topo" [fox]="Fox Moon")
for id in "${!WALL[@]}"; do
  install -Dm644 "/ctx/wallpapers/hearth-$id.jpg" "/usr/share/backgrounds/hearth/hearth-$id.jpg"
done
mkdir -p /usr/share/xdg-desktop-portal
cat > /usr/share/xdg-desktop-portal/nimbus-portals.conf <<PORTALS
[preferred]
default=gtk
org.freedesktop.impl.portal.ScreenCast=wlr
org.freedesktop.impl.portal.Screenshot=wlr
org.freedesktop.impl.portal.FileChooser=hearth
PORTALS
# ---- Hearth Files: every app's file chooser, and the file manager apps open (desktop/shell/hearth-portal, picker.qml)
# Open / Save dialogs: xdg-desktop-portal's FileChooser is Hearth's in Hearth's session (above; XDG_CURRENT_DESKTOP is
# Nimbus in both modes), the rest stays on the backends it had. hearth.portal and the D-Bus service files come from
# os/system_files. nimbus-session asks GTK and Qt apps to use the portal; Hearth Browser's prefs ask Firefox.
# Folders: Hearth Files is the default in every desktop's list as well as Desktop Mode's (hearth-filemanager hands
# them to Thunar outside Hearth's session), and "Show in folder" (org.freedesktop.FileManager1) is
# held by Hearth's session, so no other file manager in this image takes over.
# (hearth-system defaults-system writes them with Hearth's other default apps, after the last app: EVERY_DESKTOP_TOO.)
# The backend is Python with GLib's D-Bus (python3-gi, above); Qt apps' portal dialogs need the xdgdesktopportal
# platform theme, and the picker in Game Mode (gamescope) Qt's X11 platform plugin.
optional qt6-qpa-plugins qt6-xdgdesktopportal-platformtheme qt5-xdgdesktopportal-platformtheme
chmod 755 /usr/share/nimbus/desktop/shell/hearth-portal
# Firefox from the distribution, if there is one, also uses the portal (Hearth Browser has it in its own prefs).
for d in /usr/lib64/firefox /usr/lib/firefox /usr/lib/firefox-esr; do
  if [ -d "$d" ]; then install -Dm644 /usr/share/hearth-browser/firefox/defaults/pref/hearth-portal.js "$d/defaults/pref/hearth-portal.js"; fi
done
command -v update-desktop-database >/dev/null && update-desktop-database -q /usr/share/applications || true
# ---- end of Hearth Files as the file chooser

# ---- Mantel on KWin: typing, the lock screen, screen sharing (docs/KWIN-INPUT.md)
# hearth-kwin-im and hearth-kwin-cast come from the builder (/usr/libexec/hearth), their .desktop files (which KWin
# reads to give them its input-method and screencast protocols) from os/system_files. hearth-type (the on-screen
# keyboard's, clipboard paste's and the magnifier's typing on KWin) needs python3-evdev and /dev/uinput (installed
# for hearth-pad). KWin's own screen locker locks Mantel on KWin (fail-safe), showing Hearth's lock screen: the
# Plasma shell package org.hearth.mantel-lock (desktop/kwin-lock; only a lock screen, KWin's locker
# reads lockscreen/LockScreen.qml from a Plasma/Shell package with X-Plasma-APIVersion 2; the KWin session sets
# PLASMA_DEFAULT_SHELL=org.hearth.mantel-lock so it picks this one). On labwc nothing changes:
# wtype, Lock.qml's ext-session-lock and xdg-desktop-portal-wlr, as before.
test -x /usr/libexec/hearth/hearth-kwin-im && test -x /usr/libexec/hearth/hearth-kwin-cast
chmod 755 /usr/share/nimbus/desktop/shell/hearth-type
# KWin's screen locker, the package type it reads Hearth's lock screen as, and the lock screen itself (shell and
# no look-and-feel copy): desktop/kwin-lock/install.sh, the same steps kwin-input.yml checks. Fails the build if any
# is missing (a lock screen that can't show would be a lockout).
bash /usr/share/nimbus/desktop/kwin-lock/install.sh /usr/share/nimbus/desktop/kwin-lock
chmod 755 /usr/share/nimbus/desktop/shell/hearth-lockcheck
# The lock screen must be complete where the greeter looks (never a lock that can't show its screen: red flag 2).
# With the greeter's own test run (off screen): it must load Hearth's lock screen, or the image isn't built.
PLASMA_DEFAULT_SHELL=org.hearth.mantel-lock XDG_RUNTIME_DIR=/tmp python3 /usr/share/nimbus/desktop/shell/hearth-lockcheck --as-kwin
rm -rf /usr/share/nimbus/desktop/kwin-helpers
# For Hearth's KWin session (XDG_CURRENT_DESKTOP=Hearth:KDE): Hearth Files, and Hearth's screen sharing and
# screenshots (hearth-portal + hearth_screencast.py); the rest as on labwc.
cat > /usr/share/xdg-desktop-portal/hearth-portals.conf <<PORTALS
[preferred]
default=gtk
org.freedesktop.impl.portal.FileChooser=hearth
org.freedesktop.impl.portal.ScreenCast=hearth
org.freedesktop.impl.portal.Screenshot=hearth
org.freedesktop.impl.portal.Access=hearth
org.freedesktop.impl.portal.RemoteDesktop=hearth
PORTALS
# ---- end of Mantel on KWin: typing, the lock screen, screen sharing

# ------------------------------------------------------------------ Hearth Contacts and Hearth Maps (hosts/hearth-contacts, hosts/hearth-maps)
# Built with the app (base-peppermint.yml) and carried in os/nimbus-app; their icons (Icon=hearth-contacts, hearth-maps)
# come with Hearth's icon set above.
# Contacts opens .vcf files and keeps CardDAV passwords in GNOME Keyring (Hearth's session starts it); Maps opens
# geo: links and asks GeoClue for "Where am I" only when that button is pressed (docs/HEARTH-MAPS.md).
"${APT[@]}" geoclue-2.0 libsecret-1-0 || true
install -d /usr/share/applications
for app in hearth-contacts hearth-maps; do
  [ -x "/ctx/nimbus-app/$app" ] || { echo "warning: $app wasn't built, so this image goes without it"; continue; }
  install -Dm755 "/ctx/nimbus-app/$app" "/usr/bin/$app"
  if ldd "/usr/bin/$app" | grep "not found"; then echo "warning: $app is missing the libraries above"; fi
done
if [ -x /usr/bin/hearth-contacts ]; then
  cat > /usr/share/applications/hearth-contacts.desktop <<DESKTOP
[Desktop Entry]
Name=Contacts
GenericName=Address Book
Comment=Names, numbers, emails and addresses, kept in step with Nextcloud, iCloud or Fastmail if you like
Exec=/usr/bin/hearth-contacts %f
Icon=hearth-contacts
Type=Application
Categories=Office;ContactManagement;
MimeType=text/vcard;text/x-vcard;text/directory;
Keywords=contacts;address;book;people;phone;email;vcard;vcf;carddav;
StartupWMClass=hearth-contacts
DESKTOP
  # .vcf files open in it (Hearth's default apps, below).
fi
if [ -x /usr/bin/hearth-maps ]; then
  cat > /usr/share/applications/hearth-maps.desktop <<DESKTOP
[Desktop Entry]
Name=Maps
GenericName=Maps
Comment=OpenStreetMap maps: find places and get directions
Exec=/usr/bin/hearth-maps %u
Icon=hearth-maps
Type=Application
Categories=Utility;Maps;
MimeType=x-scheme-handler/geo;
Keywords=map;maps;openstreetmap;osm;directions;route;navigation;places;geo;location;
StartupWMClass=hearth-maps
DESKTOP
  # GeoClue may tell Hearth Maps the location without asking an agent (Hearth's session has none). Maps only asks
  # when the person presses Where am I, and GeoClue still decides where the location comes from.
  install -d /etc/geoclue/conf.d
  printf '[hearth-maps]\nallowed=true\nsystem=false\nusers=\n' > /etc/geoclue/conf.d/90-hearth-maps.conf
fi
update-desktop-database -q /usr/share/applications 2>/dev/null || true
# ---- end of Hearth Contacts and Hearth Maps

# ------------------------------------------------------------------ Discord (desktop/shell/hearth-discord, docs/DISCORD.md)
# Since 1.6 Discord replaces Hearth Friends (Matrix, archived in archive/hosts/hearth-friends: no binary and no user
# service any more; a leftover default.target.wants link from an older image points at nothing and systemd skips it, so
# the session starts the same). Nothing of Discord is installed here: the owner picks the app (Flathub), the web window
# or Dorion himself. Invite links a friend pastes in Discord (hearthos.fun/join → hearth://join/...) open Hearth's
# helper, which finds the game or starts Play together. libsecret stays (other apps use the keyring; it was here before).
"${APT[@]}" libsecret-1-0 || true
if [ -f /usr/share/nimbus/desktop/shell/hearth-discord ]; then chmod 755 /usr/share/nimbus/desktop/shell/hearth-discord; fi
cat > /usr/share/applications/hearth-join.desktop <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Hearth (game invites)
NoDisplay=true
Exec=python3 /usr/share/nimbus/desktop/shell/hearth-discord join --link %u
MimeType=x-scheme-handler/hearth;
DESKTOP
update-desktop-database -q /usr/share/applications 2>/dev/null || true
# ---- end of Discord
# ---- Hearth Office (hosts/hearth-office): Write, Sheets and Slides, built by CI with the app (base-peppermint.yml) and
# carried in os/nimbus-app/office. office/install.sh puts in the program (hearth-write, hearth-sheets and
# hearth-slides are links to it), the menu entries and the .hslides file type (the icons are in Hearth's icon set); they're
# the default apps for office files with the others (Hearth's default apps, below). Fonts with
# the same sizes as Office's (Calibri, Cambria, Arial, Times New Roman), so documents keep their layout.
"${APT[@]}" fonts-crosextra-carlito fonts-crosextra-caladea fonts-liberation2 || true
if [ -x /ctx/nimbus-app/office/hearth-office ]; then sh /ctx/nimbus-app/office/install.sh
else echo "Hearth Office wasn't built; this image goes without it"; fi
# ---- end of Hearth Office

# ------------------------------------------------------------------ Hearth's KDE apps (hosts/hearth-kde, docs/KDE-APPS.md)
# Hearth Terminal (Konsole), Hearth Text (Kate), Reader (Okular), Capture (Spectacle) and Hearth Calculator (KCalc), the
# base's own KDE packages with Hearth's names, icons and colors; Hearth Files built from Dolphin and kio-hearth (hearth:/
# in every KDE app) from CI's build inside this base (os/nimbus-app/hearth-kde.tar), only when they built, passed their
# tests and start here (otherwise the old Hearth Files stays the file manager). The old Terminal, Text Editor and
# Calculator stay installed as "… (classic)". Never stops the image build.
bash /ctx/hearth-kde/install.sh /ctx/nimbus-app/hearth-kde.tar || echo "warning: Hearth's KDE apps didn't install"

# ------------------------------------------------------------------ Hearth's default apps
# Every Hearth app in the image is the default for the files and links it opens (its .desktop file's MimeType), in
# Desktop Mode's and Game Mode's list (/etc/xdg/nimbus-mimeapps.list, XDG_CURRENT_DESKTOP=Nimbus: it comes before
# every list the base's own apps bring) and in every desktop's (/usr/share/applications/mimeapps.list). One place,
# written once every app is in: hearth-system defaults-system (desktop/shell), which also picks between two Hearth
# apps for the same type (Photos before Paint, Text before Write, Sheets for CSV). Settings › Default apps saves
# your own choices in ~/.config/mimeapps.list, which comes first; nimbus-session takes Hearth apps that aren't
# installed any more out of it at each sign-in.
mkdir -p /etc/xdg
python3 /usr/share/nimbus/desktop/shell/hearth-system defaults-system / | tee /tmp/hearth-defaults.json
echo "::notice title=Hearth's default apps::$(cat /tmp/hearth-defaults.json)" || true
# Lists the base brings that Hearth's session would read after its own (shown, not changed).
echo "Other default-app lists in the image: $(ls /etc/xdg/*mimeapps.list /usr/share/applications/*mimeapps.list 2>/dev/null | tr '\n' ' ')"
update-desktop-database -q /usr/share/applications 2>/dev/null || true

# ------------------------------------------------------------------ one app of each kind per desktop (docs/APP-KINDS.md)
# >>> app kinds (feature/app-per-desktop)
# The table /usr/share/hearth/app-kinds.json says which app each desktop shows for each kind (Hearth Classic: Hearth's
# own; Hearth Plasma: the KDE-based ones; apps with no other of their kind everywhere). hearth-app-kinds writes copies
# of the menu entries with OnlyShowIn/NotShowIn into /usr/share/hearth/app-kinds/applications (nimbus-session puts it
# first in XDG_DATA_DIRS, so the packages' own files are never edited), each desktop's default apps
# (/etc/xdg/<desktop>-mimeapps.list), and stops the build if a desktop would show two apps of one kind or none
# where one is needed. Runs after Hearth's default apps (above), once every app is in.
python3 /usr/libexec/hearth-app-kinds apply --root / > /tmp/hearth-app-kinds.json || { cat /tmp/hearth-app-kinds.json; echo "::error title=app kinds::a desktop would show two apps of one kind, or none (above)"; exit 1; }
echo "::notice title=One app of each kind::$(python3 -c 'import json; d=json.load(open("/tmp/hearth-app-kinds.json")); print("; ".join("%s: %s" % (k, ", ".join("%s=%s" % (a, b) for a, b in sorted(v["apps"].items()) if b)) for k, v in d["desktops"].items() if v["present"]))' 2>/dev/null)" || true
chmod 755 /usr/libexec/hearth-app-kinds
# Writable Peppermint: apt brings new or updated menu entries, so the copies are written again after every apt run
# (never fails apt; an app you install yourself isn't hidden: --refresh).
mkdir -p /etc/apt/apt.conf.d
cat > /etc/apt/apt.conf.d/80-hearth-app-kinds <<'APT'
DPkg::Post-Invoke { "if [ -x /usr/libexec/hearth-app-kinds ]; then /usr/libexec/hearth-app-kinds apply --refresh >/dev/null 2>&1 || true; fi"; };
APT
# <<< app kinds

# ------------------------------------------------------------------ Beacon (BFME, Age of the Ring, LOTR: Conquest...)
# Beacon's release package: `beacon`, the tool Hearth's library talks to (hosts/hearth-core/src/beacon.rs), and
# `beacon-app`, its window (beacon.desktop: in Mantel's launcher and pinned to its taskbar). See docs/BEACON.md.
# Optional: when there's no release to download yet, the build says so and carries on.
BEACON_URL=https://github.com/Hearth-Organization/beacon/releases/latest/download
if [ "$(uname -m)" = x86_64 ] && curl -fsSL --retry 3 -o /tmp/beacon_amd64.deb "$BEACON_URL/beacon_amd64.deb" \
   && "${APT[@]}" /tmp/beacon_amd64.deb; then
  echo "Beacon installed"
else
  echo "warning: couldn't install Beacon from $BEACON_URL (no release yet?); Hearth works without it"
fi
rm -f /tmp/beacon_amd64.deb

# ------------------------------------------------------------------ LACT: graphics card tuning (1.11)
# github.com/ilya-zlobintsev/LACT (MIT): fan curves, power limits and undervolting for Nvidia, AMD and Intel, opened from
# Task Manager › Performance › GPU › Tuning. Its daemon (lactd) is installed but NOT enabled: nothing about the card
# changes, and nothing extra starts, until you open GPU tuning and turn it on there. Pinned release; optional.
LACT_VER=0.10.1
LACT_DEB="lact-${LACT_VER}-0.amd64.debian-13.deb"
if [ "$(uname -m)" = x86_64 ] && curl -fsSL --retry 3 -o "/tmp/$LACT_DEB" "https://github.com/ilya-zlobintsev/LACT/releases/download/v${LACT_VER}/$LACT_DEB" \
   && "${APT[@]}" "/tmp/$LACT_DEB"; then
  systemctl disable lactd.service 2>/dev/null || true
  echo "LACT $LACT_VER installed (lactd off until you turn tuning on)"
else
  echo "warning: couldn't install LACT $LACT_VER; GPU tuning stays unavailable"
fi
rm -f "/tmp/$LACT_DEB"
# ------------------------------------------------------------------ the open-source apps' projects (Hearth Lights, Remap, Mouse)
# What Hearth's open-source apps drive (docs/mockups/open-source-apps): OpenRGB (Hearth Lights; its udev rules let the
# person at the PC reach the lights), Input Remapper (Hearth Remap) and libratbag's ratbagd (Hearth Mouse). None of their
# services is on at start-up: ratbagd starts when Hearth Mouse asks D-Bus for it, input-remapper only once Hearth Remap
# turns it on (the person's OK), OpenRGB's server only as the user service hearth-openrgb.service. A package that isn't
# there only leaves its app saying so; it never stops the build.
for x in openrgb input-remapper ratbagd; do pkg_cost "$x"; done
optional openrgb input-remapper ratbagd
for s in openrgb.service input-remapper.service input-remapper-autoload.service; do systemctl disable "$s" 2>/dev/null || true; done
echo "::notice title=open-source apps' projects::$(for x in openrgb input-remapper ratbagd; do dpkg -s "$x" >/dev/null 2>&1 && printf '%s ' "$x" || printf 'no-%s ' "$x"; done)"

# ------------------------------------------------------------------ Ludusavi: every game's saves (1.11)
# github.com/mtkennerly/ludusavi (MIT), pinned: Settings › Gaming › Saved games (hearth-saves) backs them up into
# ~/Saved Games/Backups and puts them back. Only when you press it. Optional.
LUDU_VER=0.31.0
if [ "$(uname -m)" = x86_64 ] && curl -fsSL --retry 3 -o /tmp/ludusavi.tar.gz "https://github.com/mtkennerly/ludusavi/releases/download/v${LUDU_VER}/ludusavi-v${LUDU_VER}-linux.tar.gz" \
   && mkdir -p /tmp/ludusavi && tar -xzf /tmp/ludusavi.tar.gz -C /tmp/ludusavi && install -Dm755 /tmp/ludusavi/ludusavi /usr/bin/ludusavi; then
  echo "Ludusavi $LUDU_VER installed"
else
  echo "warning: couldn't install Ludusavi $LUDU_VER; Saved games stays unavailable"
fi
rm -rf /tmp/ludusavi /tmp/ludusavi.tar.gz

# ------------------------------------------------------------------ Xodus Nexus (Xbox PC and PC Game Pass games)
# Shipped like Beacon: the AppImage in /usr/lib/xodus-nexus (with its version), `xodus-nexus` to start it (the same
# script hosts/hearth-core/src/xodus.rs writes for a copy it downloads) and xodus-nexus.desktop (in Mantel's launcher
# and pinned to its taskbar). Hearth's library shows it under Xbox PC; a newer release is offered in Settings and goes
# in the user's own data folder, since the image is read-only. Nexus is an independent project built on Xodus
# (github.com/domsvoboda/xodus-nexus), not made by Microsoft. It publishes only an AppImage, so its download address
# comes from the latest release's asset list. Optional: without a release to download, the build says so and carries on.
XODUS_API=https://api.github.com/repos/domsvoboda/xodus-nexus/releases/latest
xodus_json="$(curl -fsSL --retry 3 "$XODUS_API" 2>/dev/null || true)"
XODUS_URL="$(printf '%s' "$xodus_json" | python3 -c 'import json, sys; a=[x for x in json.load(sys.stdin).get("assets", []) if x["name"].lower().endswith(".appimage") and ("x86_64" in x["name"].lower() or "amd64" in x["name"].lower())]; print(a[0]["browser_download_url"] if a else "")' 2>/dev/null || true)"
XODUS_VER="$(printf '%s' "$xodus_json" | python3 -c 'import json, sys; print(json.load(sys.stdin).get("tag_name", "").lstrip("v"))' 2>/dev/null || true)"
if [ "$(uname -m)" = x86_64 ] && [ -n "$XODUS_URL" ] && install -d /usr/lib/xodus-nexus \
   && curl -fsSL --retry 3 -o /usr/lib/xodus-nexus/Xodus-Nexus.AppImage "$XODUS_URL"; then
  chmod 755 /usr/lib/xodus-nexus/Xodus-Nexus.AppImage
  printf '%s\n' "$XODUS_VER" > /usr/lib/xodus-nexus/version
  cat > /usr/bin/xodus-nexus <<'EOF'
#!/bin/sh
# Starts Xodus Nexus (shipped with Hearth OS; Hearth's library runs this).
# AppImages need FUSE; without it, unpack and run instead.
if ! command -v fusermount >/dev/null 2>&1 && ! command -v fusermount3 >/dev/null 2>&1; then export APPIMAGE_EXTRACT_AND_RUN=1; fi
# WebKit's newer GPU path draws a black window on some Nvidia drivers.
export WEBKIT_DISABLE_DMABUF_RENDERER="${WEBKIT_DISABLE_DMABUF_RENDERER:-1}"
# Sign-in pages open in your default browser (Hearth Browser unless you picked another), not whichever it finds first.
export BROWSER="${BROWSER:-xdg-open}"
exec /usr/lib/xodus-nexus/Xodus-Nexus.AppImage "$@"
EOF
  chmod 755 /usr/bin/xodus-nexus
  cat > /usr/share/applications/xodus-nexus.desktop <<'EOF'
[Desktop Entry]
Type=Application
Name=Xodus Nexus
GenericName=Xbox PC games
Comment=Xbox PC and PC Game Pass games (an independent launcher, not made by Microsoft)
Exec=xodus-nexus %U
Icon=applications-games
Terminal=false
Categories=Game;
EOF
  echo "Xodus Nexus ${XODUS_VER:-?} installed"
else
  rm -rf /usr/lib/xodus-nexus
  echo "warning: couldn't install Xodus Nexus from $XODUS_API (no release with an AppImage?); Hearth works without it"
fi

# ------------------------------------------------------------------ Faugus Launcher (Battle.net and other Windows launchers)
# Library › Stores › Battle.net sets Battle.net up through Faugus Launcher (hosts/hearth-core/src/battlenet.rs), which
# runs Windows launchers with umu-launcher and Proton (github.com/Faugus/faugus-launcher). Its README's Debian way: the
# .deb from its latest release (one package for every architecture; its dependencies are Debian's). Optional: without
# it, Hearth sets Battle.net up with its own Proton setup.
FAUGUS_API=https://api.github.com/repos/Faugus/faugus-launcher/releases/latest
FAUGUS_DEB="$(curl -fsSL --retry 3 "$FAUGUS_API" 2>/dev/null | python3 -c 'import json, sys; a=[x for x in json.load(sys.stdin).get("assets", []) if x["name"].endswith("_all.deb")]; print(a[0]["browser_download_url"] if a else "")' 2>/dev/null || true)"
if [ -n "$FAUGUS_DEB" ] && curl -fsSL --retry 3 -o /tmp/faugus-launcher_all.deb "$FAUGUS_DEB" \
   && "${APT[@]}" /tmp/faugus-launcher_all.deb; then
  echo "Faugus Launcher installed ($FAUGUS_DEB)"
else
  dpkg -s faugus-launcher >/dev/null 2>&1 && ! command -v faugus-launcher >/dev/null 2>&1 && apt-get -y purge faugus-launcher || true
  apt-get -y -f install >/dev/null 2>&1 || true
  echo "warning: couldn't install Faugus Launcher from ${FAUGUS_DEB:-$FAUGUS_API}; Battle.net uses Hearth's own setup instead"
fi
rm -f /tmp/faugus-launcher_all.deb

# ------------------------------------------------------------------ Hearth Games' engines: gogdl (GOG) and legendary (Epic)
# Hearth Games (docs/HEARTH-GAMES.md) and Hearth's library install GOG games with gogdl and Epic games with legendary,
# the open-source tools Heroic uses. The same pinned releases as hosts/hearth-core/src/tools.rs (GOGDL, LEGENDARY),
# checked against the same SHA-256 (test_hearth_gamestore.py keeps them equal), in /usr/lib/hearth/tools: the first
# install needs no download of the tool. Optional: without them Hearth downloads them on first use, as before.
hearth_tool() {   # file, url, sha256
  local tmp="/tmp/hearth-tool-$1"
  if curl -fsSL --retry 3 -o "$tmp" "$2" && echo "$3  $tmp" | sha256sum -c - >/dev/null; then
    install -Dm755 "$tmp" "/usr/lib/hearth/tools/$1" && echo "$1 put in the image ($2)"
  else
    echo "warning: couldn't get $1 ($2), or its checksum didn't match; Hearth downloads it on first use instead"
  fi
  rm -f "$tmp"
}
hearth_tool gogdl https://github.com/Heroic-Games-Launcher/heroic-gogdl/releases/download/v1.3.0/gogdl_linux_x86_64 cba013d42767c808237c437335ab1d56f58405d07e8f37b3324d264ea5c49655
hearth_tool legendary https://github.com/legendary-gl/legendary/releases/download/0.21.1/legendary_linux_x64 dbed33bbe96031e65858233e4badf0a1d401bb6cb0cc995d1237cf3a0c826a45
# 1.13 (Hearth Games stage two): nile for Amazon Games (tools.rs NILE).
hearth_tool nile https://github.com/imLinguin/nile/releases/download/v1.2.0/nile_linux_x86_64 d73519514df9d52c50c6feec629373cc3a0d9504e087b6c7372a8ca8a95e7bfe

# ------------------------------------------------------------------ GE-Proton, built in (docs/WINDOWS-APPS.md)
# The newest GE-Proton we could check, in the image, so Windows apps and Hearth Games' Windows games start offline. Only
# this one version: older ones are downloaded only when the Proton detector needs one, after you say yes. Pinned with
# its SHA-256 (the same version as "builtin" in /usr/share/hearth/proton-rules.json; test_hearth_winapps.py keeps
# them equal). Unpacked to /usr/share/hearth/proton and linked into Steam's system folder for compatibility tools, so
# Steam lists it too; nothing in your Steam settings is changed. About 1.4 GB unpacked (about 530 MB to download).
# A download or checksum failure stops the build: an image without it would quietly need the internet.
GE_PROTON=GE-Proton11-3
GE_PROTON_SHA256=861c2edc8d40d051fb1e7a692deb953be52bd339c46d90f2b7dde50ddad91266
if ! curl -fsSL --retry 5 --retry-delay 10 -o /tmp/ge-proton.tar.gz \
     "https://github.com/GloriousEggroll/proton-ge-custom/releases/download/$GE_PROTON/$GE_PROTON.tar.gz"; then
  echo "::error title=GE-Proton::couldn't download $GE_PROTON"; exit 1
fi
if ! echo "$GE_PROTON_SHA256  /tmp/ge-proton.tar.gz" | sha256sum -c -; then
  echo "::error title=GE-Proton::$GE_PROTON's checksum didn't match the pinned one"; exit 1
fi
mkdir -p /usr/share/hearth/proton /usr/share/steam/compatibilitytools.d
tar -xzf /tmp/ge-proton.tar.gz -C /usr/share/hearth/proton
rm -f /tmp/ge-proton.tar.gz
test -f "/usr/share/hearth/proton/$GE_PROTON/proton" || { echo "::error title=GE-Proton::$GE_PROTON has no proton script"; exit 1; }
ln -sfn "/usr/share/hearth/proton/$GE_PROTON" "/usr/share/steam/compatibilitytools.d/$GE_PROTON"
# hearth-proton-run (os/system_files, desktop/shell/hearth_proton_run.py) starts every Windows game and program with it,
# offline and without Steam (owner's red flag): it must find this GE-Proton with nothing picked, or the build stops.
if [ "$(HOME=/nonexistent /usr/bin/hearth-proton-run --print-proton | cut -f1)" != "$GE_PROTON" ]; then
  echo "::error title=GE-Proton::hearth-proton-run doesn't pick the built-in $GE_PROTON: $(HOME=/nonexistent /usr/bin/hearth-proton-run --print-proton 2>&1)"; exit 1
fi
echo "::notice title=GE-Proton::$GE_PROTON built in ($(du -sh "/usr/share/hearth/proton/$GE_PROTON" | cut -f1) unpacked)"
# icoutils: Windows apps' menu entries get the program's own icon (wrestool, icotool). Optional.
"${APT[@]}" icoutils || echo "warning: couldn't install icoutils; Windows apps get Hearth's icon instead of their own"

# ------------------------------------------------------------------ Minigalaxy (GOG)
# Minigalaxy (github.com/sharkwouter/minigalaxy, GPL), the simple open-source GOG client, from Debian's own repositories.
# Hearth Sync (docs/HEARTH-SYNC.md) adds the games it installs to Steam's library. Optional: skipped with a warning.
if have_pkg minigalaxy && "${APT[@]}" minigalaxy; then
  echo "Minigalaxy installed"
else
  echo "warning: couldn't install Minigalaxy from Debian's repositories; Hearth works without it"
fi

# ------------------------------------------------------------------ Sunshine (Multi-seat's streamed players, Remote play)
# Settings › Multi-seat can stream an extra player's own Game Mode to Moonlight on a TV, phone, tablet or laptop (one
# Sunshine per streamed player, see docs/MULTI-SEAT.md); Settings › Remote play uses it too. The archive's package
# when there is one, else the .deb LizardByte builds for this release (sunshine_<version>-1+<distro><version>_amd64.deb).
# Optional: without it Hearth says streaming isn't available.
sunshine_deb() {
  local want url
  # LizardByte names its Debian packages by codename (sunshine_<version>-1+debiantrixie_amd64.deb: the release field is
  # "1+<distro><docker tag>", and Debian's tags are codenames), Ubuntu's by number (+ubuntu26.04). Only "debian13" was
  # looked for, so Peppermint never found its package.
  want="$(. /etc/os-release && echo "${ID}${VERSION_ID}")"
  want2="$(. /etc/os-release && if [ -n "${VERSION_CODENAME:-}" ]; then echo "${ID}${VERSION_CODENAME}"; fi)"
  url="$(curl -fsSL --retry 3 https://api.github.com/repos/LizardByte/Sunshine/releases/latest \
    | python3 -c 'import json, re, sys; ws = [re.escape(w) for w in sys.argv[1:] if w]; assets = json.load(sys.stdin).get("assets", []); print(next((a["browser_download_url"] for w in ws for a in assets if re.search(w + r"_amd64\.deb$", a["name"]) or re.search(w + r".*amd64\.deb$", a["name"].replace("-", ""))), ""))' "$want" "$want2")" || return 1
  [ -n "$url" ] || return 1
  curl -fsSL --retry 3 -o /tmp/sunshine.deb "$url" && "${APT[@]}" /tmp/sunshine.deb
}
if [ "$(uname -m)" = x86_64 ] && { { have_pkg sunshine && "${APT[@]}" sunshine; } || sunshine_deb; }; then
  echo "Sunshine installed"
else
  echo "warning: couldn't install Sunshine; streamed multi-seat players and Remote play show as unavailable"
  OPTIONAL_MISSING+=("sunshine")
fi
rm -f /tmp/sunshine.deb
# Sunshine grabs the screen through KMS (Game Mode's gamescope too, and Desktop Mode before labwc is up): LizardByte's
# postinst gives it cap_sys_admin (and cap_sys_nice) with setcap, which a container build can miss. Optional.
if command -v sunshine >/dev/null 2>&1 && command -v setcap >/dev/null 2>&1; then
  sun_bin="$(readlink -f "$(command -v sunshine)")"
  getcap "$sun_bin" 2>/dev/null | grep -q cap_sys_admin || setcap cap_sys_admin,cap_sys_nice+p "$sun_bin" || echo "warning: couldn't give Sunshine its screen-capture capability"
fi
# Use this PC from anywhere (Settings › Remote play, docs/REMOTE-DESKTOP.md): its Mantel helper, and the boot unit that
# loads its Tailscale-only rule. Off in the image: the owner's switch enables the unit; Sunshine stays off too.
chmod 755 /usr/share/nimbus/desktop/shell/hearth-remote-desktop 2>/dev/null || true
systemctl disable hearth-remote-desktop-firewall.service 2>/dev/null || true
if [ "$(systemctl is-enabled hearth-remote-desktop-firewall.service 2>/dev/null)" = enabled ] || ls /etc/systemd/system/*.wants/hearth-remote-desktop-firewall.service >/dev/null 2>&1; then
  echo "::error::hearth-remote-desktop-firewall.service is on in the image: Use this PC from anywhere stays off until the owner turns it on"; exit 1
fi
for u in sunshine.service app-dev.lizardbyte.app.Sunshine.service; do
  systemctl --global disable "$u" 2>/dev/null || true
  if [ "$(systemctl --global is-enabled "$u" 2>/dev/null)" = enabled ]; then echo "::error::$u (Sunshine) is on in the image: it stays off until the owner turns it on"; exit 1; fi
done
if [ -e /etc/hearth/remote-desktop.nft ]; then echo "::error::a remote desktop firewall rule is in the image"; exit 1; fi
# Settings › Remote desktop (hearth-vnc, a VNC server through the desktop's screen-sharing portal) and the Recorder
# panel (hearth-record): GStreamer's PipeWire plugin (above, with the recorder apps), openssl for this PC's own
# certificate, secret-tool for the password in the keyring, python3-evdev for the virtual keyboard and mouse where the
# portal can't type (labwc). hearth-vnc.service has no [Install]: off in the image, started only by its switch.
optional openssl libsecret-tools python3-evdev gstreamer1.0-pipewire
chmod 755 /usr/share/nimbus/desktop/shell/hearth-vnc /usr/share/nimbus/desktop/shell/hearth-record 2>/dev/null || true
systemctl --global disable hearth-vnc.service 2>/dev/null || true
if [ "$(systemctl --global is-enabled hearth-vnc.service 2>/dev/null)" = enabled ]; then echo "::error::hearth-vnc.service (Remote desktop) is on in the image: it stays off until the owner turns it on"; exit 1; fi
# The streamed players' address as a QR code in Settings (optional), and the udev helper that gives each streamed
# player their own virtual controllers (copied in with system_files; executable to be sure).
optional qrencode
chmod 755 /usr/libexec/nimbus/hearth-seat-input 2>/dev/null || true

# ------------------------------------------------------------------ 1.14: network, sign-in and vaults (docs/FINGERPRINT.md)
# NetworkManager's VPN plugins for Settings › VPN's "Set up a VPN by hand" (each kind shows only when its plugin is here),
# fprintd for fingerprints, CryFS as the second kind of vault (gocryptfs is required above). All optional: a missing
# one only hides that choice.
optional network-manager-strongswan network-manager-l2tp network-manager-pptp network-manager-openconnect \
  network-manager-sstp network-manager-fortisslvpn fprintd libpam-fprintd cryfs
# NetworkManager starts its own IPsec and L2TP daemons when a VPN connects: the system-wide ones the plugins bring stay
# off, so nothing listens on the network at start.
systemctl disable strongswan-starter.service strongswan.service ipsec.service xl2tpd.service 2>/dev/null || true
# RED FLAG: a fingerprint is never the only way in. libpam-fprintd's own pam-auth-update profile would put the reader in
# front of EVERY password (login, sudo, SDDM): take it out, so common-auth stays password-only, and use Hearth's
# guarded setup instead (hearth-fingerprint-pam: the lock screen's own service next to the password, and one
# never-blocking block in polkit-1; turned on per person in Settings). Checked again here and in fingerprint-pam.yml.
if [ -e /usr/share/pam-configs/fprintd ] && command -v pam-auth-update >/dev/null; then
  # --disable, not --remove: it stays "seen" and off, so a later pam-auth-update (another package) never puts it back.
  DEBIAN_FRONTEND=noninteractive pam-auth-update --package --disable fprintd || echo "::warning::pam-auth-update couldn't turn fprintd's profile off"
fi
if grep -qs pam_fprintd /etc/pam.d/common-auth; then
  echo "::error::common-auth asks for a fingerprint: that would put the reader in front of every password"; exit 1
fi
FP=/usr/libexec/nimbus/hearth-fingerprint-pam
if [ -x "$FP" ] && [ -e /usr/lib/x86_64-linux-gnu/security/pam_fprintd.so -o -e /lib/x86_64-linux-gnu/security/pam_fprintd.so ]; then
  if python3 "$FP" install && python3 "$FP" check; then echo "fingerprint: polkit-1 and kde-fingerprint set up (off for everyone until turned on)"
  else echo "::warning::fingerprint: setup didn't check out, taken out again (passwords only)"; python3 "$FP" uninstall || true; fi
else
  echo "fingerprint: fprintd's PAM module isn't here, so no fingerprint setup (passwords only)"
fi
# GnuPG's passphrase prompt in Hearth's look (pinentry-hearth: the classic pinentry when Mantel isn't there).
if update-alternatives --query pinentry >/dev/null 2>&1; then
  update-alternatives --install /usr/bin/pinentry pinentry /usr/libexec/nimbus/pinentry-hearth 95 || echo "::warning::pinentry-hearth wasn't made the pinentry"
fi

# ------------------------------------------------------------------ system settings Bazzite/Fedora came with
# Hearth's administrators group (the installer puts the first account in it; the polkit rules use it). In
# /etc/group now (the installer adds the account against the image's /etc) and in sysusers.d for later.
getent group wheel >/dev/null || groupadd -r wheel
getent group netdev >/dev/null || groupadd -r netdev   # Wi-Fi and network changes (49-hearth-network.rules, hearth-groups)
# Settings › Region & language (1.14) offers the languages and formats made here (/usr is read-only afterwards, so
# none can be added on the device): English first, then the most used ones. A missing line is only skipped.
for l in en_US en_GB en_CA en_AU en_IE en_NZ en_IN en_ZA de_DE de_AT de_CH fr_FR fr_CA fr_BE fr_CH es_ES es_MX es_AR \
         es_US it_IT pt_PT pt_BR nl_NL nl_BE sv_SE da_DK nb_NO fi_FI pl_PL cs_CZ sk_SK hu_HU ro_RO bg_BG el_GR \
         ru_RU uk_UA tr_TR he_IL ar_EG ar_SA ja_JP ko_KR zh_CN zh_TW zh_HK th_TH vi_VN id_ID ms_MY hi_IN; do
  sed -i "s/^#\s*\($l.UTF-8 UTF-8\)/\1/" /etc/locale.gen
done
locale-gen
echo 'LANG=en_US.UTF-8' > /etc/locale.conf
echo 'LANG=en_US.UTF-8' > /etc/default/locale
# Flathub for system apps (Hearth's updates update them).
mkdir -p /etc/flatpak/remotes.d
curl -fsSL --retry 3 -o /etc/flatpak/remotes.d/flathub.flatpakrepo https://dl.flathub.org/repo/flathub.flatpakrepo || \
  echo "warning: couldn't fetch Flathub's remote file"
systemctl mask systemd-firstboot.service
# Debian's network config tool isn't used: NetworkManager manages every device.
rm -f /etc/network/interfaces

# ------------------------------------------------------------------ power button
systemctl --global disable steamos-powerbuttond.service 2>/dev/null || true
# When the device last woke up (/run/hearth-resumed) and each sleep in the journal (hearth-sleep): the press that
# woke it is then not taken as a new one (os/system_files).
chmod 755 /usr/lib/systemd/system-sleep/hearth-resumed

# ------------------------------------------------------------------ services
systemctl enable NetworkManager.service bluetooth.service systemd-resolved.service systemd-timesyncd.service \
  fstrim.timer bootc-fetch-apply-updates.timer sddm.service
systemctl enable hearth-bls-grub.service hearth-bls-grub-refresh.path
# Memory and swap (1.11, hearth-memory): zram, your swap file and how much memory is kept free, set at every start
# from /etc/hearth/memory.json (recommended values without one), and the memory guard. Neither holds the start up.
chmod 755 /usr/libexec/nimbus/hearth-memory /usr/libexec/nimbus/hearth-hwset /usr/libexec/nimbus/hearth-diskguard
# hearth-diskguard (1.11): frees its 2 GB emergency reserve at start-up when the system drive is nearly full
systemctl enable hearth-memory.service hearth-memguard.service hearth-hwset.service hearth-diskguard.service hearth-gamecores.service hearth-app-rules.service
# Screen power saving (1.14, hearth-screen-psr, Settings › Display): Intel laptops' Panel Self Refresh switched at
# runtime through the driver's own switch (Auto: off on Alder Lake-N / Twin Lake, where it can stall the screen).
# Never a start option or the boot menu; a simple service nothing waits for.
chmod 755 /usr/libexec/nimbus/hearth-screen-psr
systemctl enable hearth-screen-psr.service
# Low battery (1.11): UPower warns at 10%, is critical at 5%, and at 2% shuts the PC down cleanly (no lost files from a
# battery that just dies). Hearth's BatteryWatch.qml says so at 10%, 5% and 3%, and hibernates instead where a
# hibernation has come back before on this PC (/var/lib/hearth/hibernate-proven).
if [ -f /etc/UPower/UPower.conf ]; then
  sed -i -E 's/^#?\s*UsePercentageForPolicy=.*/UsePercentageForPolicy=true/; s/^#?\s*PercentageLow=.*/PercentageLow=10.0/;
    s/^#?\s*PercentageCritical=.*/PercentageCritical=5.0/; s/^#?\s*PercentageAction=.*/PercentageAction=2.0/;
    s/^#?\s*CriticalPowerAction=.*/CriticalPowerAction=PowerOff/' /etc/UPower/UPower.conf
  grep -E '^(UsePercentageForPolicy|PercentageLow|PercentageCritical|PercentageAction|CriticalPowerAction)=' /etc/UPower/UPower.conf
else
  echo "warning: no /etc/UPower/UPower.conf: UPower keeps its own low-battery levels"
fi
chmod 755 /usr/libexec/nimbus/hearth-boot-move   # 1.11: a PC moved from the Fedora edition gets Hearth's own boot menu (only when asked)
# Hearth's terminal speaks C:\ (1.11): dir, copy, del, cd C:\Users… in every interactive bash (Linux commands still work).
grep -q 'hearth/shell/windows-commands.bash' /etc/bash.bashrc 2>/dev/null || \
  printf '\n# Hearth: the common Windows commands and C:\\ paths (HEARTH_WINDOWS_COMMANDS=0 turns them off)\n[ -r /usr/share/hearth/shell/windows-commands.bash ] && . /usr/share/hearth/shell/windows-commands.bash\n' >> /etc/bash.bashrc
systemctl enable hearth-boot-guard.service hearth-boot-guard-refresh.path hearth-boot-good.service hearth-recovery.service  # automatic fallback, Recovery on the device to the previous version
# Writable system (hearth-unlock, docs/BASE-PEPPERMINT.md): each version's own layer over /usr at every start, the
# packages you added put back after an update, a safe start if your changes stop Hearth from starting.
systemctl enable hearth-unlock.service hearth-unlock-units.service hearth-unlock-good.service hearth-unlock-reapply.service hearth-unlock-ldcache.service
# /etc settings that point into the layer (a display manager, a unit, a drop-in) lifted on starts without it.
chmod 755 /usr/lib/systemd/system-generators/hearth-etc-guard
# power-profiles-daemon only runs when HHD is switched off (its drop-in says so); enabled so it can then.
systemctl enable power-profiles-daemon.service 2>/dev/null || true
# Printing starts when something prints (Settings › Printers).
systemctl enable cups.socket 2>/dev/null || true
# SDDM is the display manager (Xfce's packages may have pulled in another).
ln -sf /usr/lib/systemd/system/sddm.service /etc/systemd/system/display-manager.service
if [ -d /etc/X11 ]; then echo /usr/bin/sddm > /etc/X11/default-display-manager; fi

# ------------------------------------------------------------------ boot straight into Hearth
systemctl enable nimbus-autologin.service
# A pre-installed PC (bootc install, no Hearth installer) has no account: a stand-in one for first-time setup, made
# before the autologin (hearth-oem-account; does nothing once there's an account, never a stop).
chmod 755 /usr/libexec/nimbus/hearth-oem-account
systemctl enable hearth-oem-account.service
systemctl --global enable hearth-oem-notice.service   # and tells you once after you sign in, until it's done
systemctl enable hearth-greeter-pad.service
# Hearth's own login screen (1.14, a test): inert unless turned on in Settings (hearth-login-select picks SDDM by
# default and whenever anything is missing; SDDM stays display-manager.service).
chmod 755 /usr/libexec/nimbus/hearth-login-screen /usr/libexec/nimbus/hearth-greeter /usr/libexec/nimbus/hearth-session-start /usr/share/hearth/greeter/greeter-info
systemctl enable hearth-login-select.service hearth-greetd.service
systemctl --global enable hearth-login-notice.service
systemctl enable hearth-boot-first.service
systemctl enable hearth-groups.service        # accounts in video (screen brightness)
systemctl enable hearth-home-repair.service   # home folders' Flatpak/cache folders yours, container id ranges
# Flatpak's system installation set up (and repaired), Flathub in it, Bazaar (the Flathub store) for everyone. Debian
# 13 has no Bazaar package, so it's Flathub's, installed at the first boot that's online (existing installs too).
systemctl enable hearth-flatpak-setup.service
# /etc/hosts maps the device's name (sudo: "unable to resolve host <name>"), at boot and after a rename; glibc's
# myhostname module answers for the name too, whatever /etc/hosts says.
systemctl enable hearth-hosts.service hearth-hosts.path
optional libnss-myhostname
if [ -f /etc/nsswitch.conf ] && ! grep -Eq '^hosts:.*myhostname' /etc/nsswitch.conf && [ -e /usr/lib/x86_64-linux-gnu/libnss_myhostname.so.2 ]; then
  sed -i -E 's/^(hosts:[[:space:]]+files)/\1 myhostname/' /etc/nsswitch.conf
fi
grep '^hosts:' /etc/nsswitch.conf || true
# The first start after moving here from the Bazzite-based Hearth OS: a clean install that keeps your games
# (os/system_files; does nothing without the plan the old system leaves).
systemctl enable hearth-clean-install.service
# 1.13 (docs/SERVER-MODE.md): this device uses your server's ad blocker and game download cache while the server
# answers (does nothing until one is on; never in the way of starting: no ordering, runtime-only network settings).
systemctl enable hearth-dns-client.service

# ------------------------------------------------------------------ name
# /etc/os-release links to /usr/lib/os-release on Debian. ID stays debian (VERSION_CODENAME trixie) so tools
# still know what it is underneath.
sed -i \
  -e 's/^NAME=.*/NAME="Hearth"/' \
  -e 's/^PRETTY_NAME=.*/PRETTY_NAME="Hearth OS (Debian 13)"/' \
  /usr/lib/os-release
grep -q '^VARIANT_ID=' /usr/lib/os-release || printf 'VARIANT="Debian edition"\nVARIANT_ID=hearth-peppermint\n' >> /usr/lib/os-release
grep -q '^ID_LIKE=' /usr/lib/os-release || echo 'ID_LIKE=debian' >> /usr/lib/os-release

# ------------------------------------------------------------------ boot loader for Hearth's installer (bootupd)
# bootupd copies the boot loader from /usr/lib/efi/<component>/<version>/EFI (the layout Fedora uses too) onto
# the EFI partition. Debian's signed shim and GRUB (Microsoft → Debian → Debian's kernel: Secure Boot works) go
# in EFI/debian: Debian's signed GRUB has that folder built in as where it finds grub.cfg.
SHIM_VER=$(dpkg-query -W -f '${Version}' shim-signed | tr ':~' '._')
GRUB_VER=$(dpkg-query -W -f '${Version}' grub-efi-amd64-signed | tr ':~' '._')
pick() { local f; for f in "$@"; do [ -f "$f" ] && { echo "$f"; return 0; }; done; return 1; }
SHIM=$(pick /usr/lib/shim/shimx64.efi.signed /usr/lib/shim/shimx64.efi.signed.latest) || { echo "no signed shim"; exit 1; }
MOK=$(pick /usr/lib/shim/mmx64.efi.signed /usr/lib/shim/mmx64.efi) || MOK=
FB=$(pick /usr/lib/shim/fbx64.efi.signed /usr/lib/shim/fbx64.efi) || FB=
GRUBEFI=$(pick /usr/lib/grub/x86_64-efi-signed/grubx64.efi.signed) || { echo "no signed GRUB"; exit 1; }
S="/usr/lib/efi/shim/$SHIM_VER/EFI"
G="/usr/lib/efi/grub2/$GRUB_VER/EFI"
install -Dm644 "$SHIM" "$S/debian/shimx64.efi"
install -Dm644 "$SHIM" "$S/BOOT/BOOTX64.EFI"
if [ -n "$MOK" ]; then install -Dm644 "$MOK" "$S/debian/mmx64.efi"; install -Dm644 "$MOK" "$S/BOOT/mmx64.efi"; fi
if [ -n "$FB" ]; then install -Dm644 "$FB" "$S/BOOT/fbx64.efi"; fi
if [ -f /usr/lib/shim/BOOTX64.CSV ]; then
  install -Dm644 /usr/lib/shim/BOOTX64.CSV "$S/debian/BOOTX64.CSV"
else
  # The fallback loader's list of what to start: "shimx64.efi,<label>,,<comment>" in UTF-16.
  printf 'shimx64.efi,Hearth OS,,Hearth OS\n' | iconv -t UTF-16 > "$S/debian/BOOTX64.CSV"
fi
install -Dm644 "$GRUBEFI" "$G/debian/grubx64.efi"
find /usr/lib/efi -type f | sort
bootupctl backend generate-update-metadata /
ls -la /usr/lib/bootupd/updates/

# ------------------------------------------------------------------ boot splash and initramfs
plymouth-set-default-theme hearth
# (The default stays hearth: the presets added later, hearth-aurora, hearth-starlight and hearth-orbit, are only used
# when someone picks one in Settings.)
# Boot splash presets (Settings › Boot & startup, hearth-boot-look): every preset goes into the initramfs, so choosing
# one only adds plymouth.splash=<preset> to the boot menu's entries (hearth-bls-grub) and nothing is ever rebuilt on
# the device. Plymouth's own dracut module brings only the default theme; this lists the others' files.
chmod 755 /usr/libexec/nimbus/hearth-boot-look
mkdir -p /usr/lib/dracut/dracut.conf.d
{
  echo "# Written by os-bases/peppermint/build.sh: Hearth's boot splash presets in the initramfs (hearth-boot-look)."
  printf 'install_items+=" %s "\n' "$(find /usr/share/plymouth/themes/hearth-steam /usr/share/plymouth/themes/hearth-minimal \
    /usr/share/plymouth/themes/hearth-aurora /usr/share/plymouth/themes/hearth-starlight /usr/share/plymouth/themes/hearth-orbit \
    -type f 2>/dev/null | sort | tr '\n' ' ')"
} > /usr/lib/dracut/dracut.conf.d/50-hearth-splash.conf
cat /usr/lib/dracut/dracut.conf.d/50-hearth-splash.conf
# GRUB's Hearth theme (hearth-bls-grub copies /usr/share/hearth/grub-theme to /boot): its fonts made from Inter, the
# Steam-style look's font (GRUB reads only its own .pf2 format). Without them GRUB keeps its plain text menu.
GT=/usr/share/hearth/grub-theme
if command -v grub-mkfont >/dev/null; then
  inter() { fc-match -f '%{file}' "Inter:style=$1" 2>/dev/null; }
  reg=$(inter Regular); bold=$(inter Bold)
  case "$reg" in *[Ii]nter*) ;; *) reg=$(fc-match -f '%{file}' 'DejaVu Sans' 2>/dev/null); bold=$(fc-match -f '%{file}' 'DejaVu Sans:style=Bold' 2>/dev/null) ;; esac
  for sz in 18 22; do
    grub-mkfont -n Hearth -s "$sz" -r 0x20-0x7E,0xA0-0x17F,0x2010-0x2027 -o "$GT/hearth-regular-$sz.pf2" "$reg" || echo "warning: no GRUB font Hearth Regular $sz"
  done
  for sz in 22 28; do
    grub-mkfont -n Hearth -s "$sz" -r 0x20-0x7E,0xA0-0x17F,0x2010-0x2027 -o "$GT/hearth-bold-$sz.pf2" "$bold" || echo "warning: no GRUB font Hearth Bold $sz"
  done
  ls -la "$GT"
else
  echo "warning: no grub-mkfont: GRUB's menu stays plain text (the theme needs its fonts)"
fi
ls -d /usr/lib/dracut/modules.d/*ostree >/dev/null 2>&1 || { echo "ostree's dracut module is missing: this image couldn't boot"; exit 1; }
export DRACUT_NO_XATTR=1
dracut --force --kver "$KVER" "/usr/lib/modules/$KVER/initramfs.img"
chmod 0600 "/usr/lib/modules/$KVER/initramfs.img"
lsinitrd "/usr/lib/modules/$KVER/initramfs.img" > /tmp/initramfs-files.txt
grep -q ostree-prepare-root /tmp/initramfs-files.txt || { echo "the initramfs has no ostree-prepare-root"; exit 1; }
grep -q plymouth /tmp/initramfs-files.txt || echo "warning: the initramfs has no boot splash"
for t in hearth hearth-steam hearth-minimal hearth-aurora hearth-starlight hearth-orbit; do
  grep -q "usr/share/plymouth/themes/$t/$t.script" /tmp/initramfs-files.txt || echo "warning: the initramfs has no $t splash preset"
done

# ------------------------------------------------------------------ tidy up
rm -f /usr/sbin/policy-rc.d
# The C compiler and kernel headers stay (DKMS's packages need them installed); everything apt downloaded goes.
apt-get clean
rm -rf /var/lib/apt/lists/* /boot/*
# Smaller updates (1.13): the image was built from Debian frozen to one moment (apt-snapshot.sh in the Containerfile);
# a device's own apt (Writable system) uses Debian's live repositories, with today's security fixes.
if [ -f /usr/share/hearth/apt-live/debian.sources ]; then
  cp /usr/share/hearth/apt-live/debian.sources /usr/share/hearth/apt-live/debian-backports.sources /etc/apt/sources.list.d/
  rm -f /etc/apt/apt.conf.d/80-hearth-snapshot
  grep -q 'deb.debian.org' /etc/apt/sources.list.d/debian.sources
fi
rm -f /etc/dracut.conf.d/00-hearth-build.conf
if [ "${#OPTIONAL_MISSING[@]}" -gt 0 ]; then echo "Not installed (not in the repositories): ${OPTIONAL_MISSING[*]}"; fi

# ------------------------------------------------------------------ system accounts that later images add
# On an image-based system the machine's /etc/passwd and /etc/group are kept across updates (they hold the
# person's account), so an account a newer image's package adds (sddm, a daemon) would never appear there.
# systemd-sysusers creates them at boot from this list (its drop-in in system_files makes it run every boot).
{
  echo "# Written by os-bases/peppermint/build.sh: every system group and account in this image."
  while IFS=: read -r name _ gid _; do
    if [ "$gid" -gt 0 ] && [ "$gid" -lt 1000 ]; then echo "g $name $gid"; fi
  done < /etc/group
  while IFS=: read -r name _ uid gid gecos home shell; do
    if [ "$uid" -gt 0 ] && [ "$uid" -lt 1000 ]; then
      gecos="${gecos%%,*}"; gecos="${gecos//\"/}"
      echo "u $name $uid:$gid \"${gecos:-$name}\" ${home:--} ${shell:--}"
    fi
  done < /etc/passwd
} > /usr/lib/sysusers.d/hearth-image.conf
cat /usr/lib/sysusers.d/hearth-image.conf

# ------------------------------------------------------------------ the bootc layout (bootcrew's debian-bootc)
# /var belongs to the machine: everything packages put there becomes a tmpfiles.d entry (created at boot) and
# the image's /var is left empty. dpkg's database moves to /usr/lib/sysimage/dpkg (linked back from /var/lib/dpkg),
# so the list of installed packages stays with the packages, read-only. /opt contents move to /usr/lib/opt.
mkdir -p /usr/lib/sysimage
# Writable system (hearth-unlock): what the image itself asked apt for (the start of the record of your packages),
# and apt's auto/manual marks moved next to dpkg's database, so each version's marks match its own packages. Then
# apt's and dpkg's hooks and the boot-chain pin (from here on: none of them may run during the build).
mkdir -p /usr/share/hearth /usr/lib/sysimage/apt
apt-mark showmanual | sort -u > /usr/share/hearth/apt-baseline.list
test -s /usr/share/hearth/apt-baseline.list
if [ -f /var/lib/apt/extended_states ]; then cp -a /var/lib/apt/extended_states /usr/lib/sysimage/apt/extended_states; else : > /usr/lib/sysimage/apt/extended_states; fi
# Nothing apt installs may write /boot or the boot menu (bootc owns them): the initramfs and GRUB-menu tools are
# no-ops and the kernel's install hooks are gone (kernels come with each version; the kernel packages are pinned).
for f in /usr/sbin/update-initramfs /usr/sbin/update-grub /usr/sbin/update-grub2 /usr/sbin/grub-mkconfig; do
  if [ -e "$f" ] && ! dpkg-divert --list "$f" | grep -q .; then dpkg-divert --local --rename --divert "$f.hearth-image" --add "$f"; fi
  printf '#!/bin/sh\n# Hearth OS (Peppermint): the initramfs and the boot menu come with each Hearth OS version (bootc).\necho "%s: not used on Hearth OS" >&2\nexit 0\n' "${f##*/}" > "$f"
  chmod 755 "$f"
done
rm -f /etc/kernel/postinst.d/* /etc/kernel/postrm.d/* /etc/kernel/preinst.d/* /etc/kernel/prerm.d/*
ls -la /etc/kernel/*.d 2>/dev/null || true
# The display manager stays Hearth's when a package brings another (gdm3, lightdm): debconf's answer, kept in the
# image and copied to /var/cache/debconf at the first start (tmpfiles, below).
echo "sddm shared/default-x-display-manager select sddm" | debconf-set-selections
# SDDM is still the display manager after everything above (Hearth's own login screen never takes its place).
test "$(readlink /etc/systemd/system/display-manager.service)" = /usr/lib/systemd/system/sddm.service
if [ -f /etc/X11/default-display-manager ]; then grep -qx /usr/bin/sddm /etc/X11/default-display-manager; fi
# Debian's own greetd.service never runs at start-up (it would take a screen from SDDM or Hearth's hearth-greetd):
# turned off if the package turned it on, and the build stops if it still is.
if [ -e /usr/lib/systemd/system/greetd.service ]; then
  systemctl disable greetd.service >/dev/null 2>&1 || true
  if systemctl is-enabled --quiet greetd.service 2>/dev/null; then echo "build: Debian's greetd.service is enabled" >&2; exit 1; fi
fi
mkdir -p /usr/share/hearth/debconf && cp -a /var/cache/debconf/. /usr/share/hearth/debconf/
# The core of the system stays at the image's own versions (apt can't swap them under Hearth: systemd, udev, glibc,
# D-Bus, Mesa), generated from what's installed (systemd-boot is left to the boot-chain pin: never from apt).
{
  echo "# Written by os-bases/peppermint/build.sh: the image's own versions of systemd, glibc, D-Bus and Mesa. apt keeps"
  echo "# them (each Hearth OS version brings its own); a package that needs newer ones can't be installed."
  echo
  dpkg-query -W -f '${binary:Package}\t${Version}\t${source:Package}\n' \
    | awk -F'\t' '$3 ~ /^(systemd|glibc|dbus|dbus-broker|mesa)$/ && $1 !~ /^systemd-boot/ { printf "Package: %s\nPin: version %s\nPin-Priority: 1001\n\n", $1, $2 }'
} > /etc/apt/preferences.d/hearth-image-core
grep -c '^Package:' /etc/apt/preferences.d/hearth-image-core
grep -q '^Package: libc6' /etc/apt/preferences.d/hearth-image-core
grep -q '^Package: systemd$' /etc/apt/preferences.d/hearth-image-core
install -Dm644 /usr/share/hearth/unlock/apt.conf /etc/apt/apt.conf.d/50-hearth-unlock
install -Dm644 /usr/share/hearth/unlock/dpkg.cfg /etc/dpkg/dpkg.cfg.d/hearth-unlock
install -Dm644 /usr/share/hearth/unlock/boot-chain.pref /etc/apt/preferences.d/hearth-boot-chain
chmod 755 /usr/bin/hearth-unlock
python3 -m py_compile /usr/bin/hearth-unlock && rm -rf /usr/bin/__pycache__
# The same marks through the new path (a mismatch would put the image's own packages in the record).
diff <(apt-mark showmanual | sort -u) /usr/share/hearth/apt-baseline.list
mv /var/lib/dpkg /usr/lib/sysimage/dpkg
VARCONF=/usr/lib/tmpfiles.d/hearth-var.conf
: > "$VARCONF"
# Not /var/lib/flatpak: flatpak makes its system installation itself; an empty repo folder made at boot (as up to
# 0.6.0) is one it can't open ("opening repo: openat(config): No such file or directory").
find /var -mindepth 1 -type d \
  ! -path '/var/cache*' ! -path '/var/log*' ! -path '/var/tmp*' ! -path '/var/run*' ! -path '/var/lock*' \
  ! -path '/var/home*' ! -path '/var/roothome*' ! -path '/var/opt*' ! -path '/var/srv*' \
  ! -path '/var/mnt*' ! -path '/var/usrlocal*' ! -path '/var/lib/apt/lists*' ! -path '/var/lib/dkms*' \
  ! -path '/var/lib/flatpak*' \
  -printf 'd /var/%P %m %u %g -\n' | sort >> "$VARCONF"
echo 'L+ /var/lib/dpkg - - - - /usr/lib/sysimage/dpkg' >> "$VARCONF"
# apt's own folders (apt makes the rest), for apt on the unlocked system.
{
  echo 'd /var/lib/apt/lists 0755 root root -'
  echo 'd /var/lib/apt/lists/partial 0700 _apt root -'
  echo 'd /var/cache/apt 0755 root root -'
  echo 'd /var/cache/apt/archives 0755 root root -'
  echo 'd /var/cache/apt/archives/partial 0700 _apt root -'
  echo 'd /var/log/apt 0755 root root -'
  echo 'C /var/cache/debconf - - - - /usr/share/hearth/debconf'
} >> "$VARCONF"
if [ -d /opt ] && [ -n "$(ls -A /opt 2>/dev/null)" ]; then
  mkdir -p /usr/lib/opt
  for d in /opt/*; do
    mv "$d" /usr/lib/opt/
    echo "L+ /var/opt/$(basename "$d") - - - - /usr/lib/opt/$(basename "$d")" >> "$VARCONF"
  done
fi
sed -i 's|^#\?\s*HOME=.*|HOME=/var/home|' /etc/default/useradd
grep -q '^HOME=/var/home' /etc/default/useradd || echo 'HOME=/var/home' >> /etc/default/useradd
echo "uninitialized" > /etc/machine-id
rm -rf /boot /home /root /usr/local /srv /opt /mnt /var
mkdir -p /sysroot /boot /usr/lib/ostree /var
ln -sT sysroot/ostree /ostree
ln -sT var/roothome /root
ln -sT var/srv /srv
ln -sT var/opt /opt
ln -sT var/mnt /mnt
ln -sT var/home /home
ln -sT ../var/usrlocal /usr/local
{
  for dir in opt home srv mnt usrlocal; do echo "d /var/$dir 0755 root root -"; done
  echo "d /var/roothome 0700 root root -"
  echo "d /run/media 0755 root root -"
} > /usr/lib/tmpfiles.d/bootc-base-dirs.conf

# bootc keeps images in podman's storage (imgstorage): without podman, updates and Switch edition fail
# ("podman executable not found in PATH"). Peppermint 0.3.0 shipped without it.
command -v podman >/dev/null || { echo "podman is missing: bootc upgrade and bootc switch need it"; exit 1; }

# ------------------------------------------------------------------ smaller updates (1.13): each file's piece
# The last step: every file marked with the piece it belongs to (os-bases/peppermint/components.py), so the rechunk
# step in base-peppermint.yml gives each Debian package and each Hearth app its own layers and a device downloads only
# what changed. Never fails the build (unmarked files only make updates bigger).
# RED FLAG (docs/FINGERPRINT.md), once more at the very end: common-auth (login, sudo, SDDM) never asks for a
# fingerprint, whatever ran pam-auth-update after the fingerprint setup above.
if grep -qs pam_fprintd /etc/pam.d/common-auth; then
  echo "::error::common-auth asks for a fingerprint at the end of the build: that would put the reader in front of every password"; exit 1
fi
python3 /ctx/components.py / /usr/lib/sysimage/dpkg || echo "components: marking files failed; updates stay big"

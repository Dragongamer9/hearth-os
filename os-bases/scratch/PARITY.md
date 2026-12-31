# Hearth from scratch beside Hearth OS on Debian

What Hearth OS on Debian has or does, and what becomes of it here, so nobody has to remember. The lists at the end are read by
`parity/parity.py` and held against Debian's own build (`os-bases/peppermint`, `os/system_files`, `hearth-admin`, Settings, the Store's
list, `docs/ROADMAP.md`): something new there without a line here fails `hosts/linux/test/test_scratch_parity.py`, and so does a
proof that isn't there. What's really in a built system was looked up in both on Dec 26, 2026 (`parity/look.py`, run 51951562671).

- **works**: as on Debian; the test named tries it in a virtual PC. In the long lists at the end it tries the part, not always each name on its line.
- **differently**: the same thing for a person, done another way.
- **not tried**: it's here, and nothing has tried it yet.
- **missing**: Debian has it, this doesn't, and somebody could miss it.
- **not needed**: why.

Another helper's branch is named where the work is there and not joined yet. **Only a real PC can show** real graphics, Wi-Fi, sleep, controllers,
printers and scanners: none of the owner's PCs has run this yet, so "works" is never said of those parts themselves.

## What a person does

| What | Here | How it is, and what proves it |
| --- | --- | --- |
| Installing from a USB stick, beside Windows too | works | `tests.d/70-install.sh`, `tests.d/72-install-screens.sh` |
| Trying it from the stick | works | `tests.d/72-install-screens.sh` |
| Starting, and going back after a bad update | differently | hearth-boot and two copies of the system, instead of GRUB and bootc: `tests.d/71-updates.sh` |
| Secure Boot | missing | has to be off: nothing here is signed with a key firmware knows. Debian's can stay on |
| Updating the system | missing | `hearth-update` works (`tests.d/71-updates.sh`), but nothing is published yet to update from: the owner's decision |
| Recovery ("put Hearth back, keep my files") | missing | the start menu goes back a version; there's no page that puts everything back |
| Moving a Debian PC over, keeping files and apps | missing | being made by its own helper |
| Signing in, several people, the lock screen, a forgotten password | works | `tests.d/30-session.sh`, `tests.d/32-qt-desktop.sh`; a forgotten password: an administrator sets a new one |
| Mantel on Firebox: bar, app menu, quick settings, notifications, snapping, looks | works | the same Mantel: `tests.d/32-qt-desktop.sh`, `tests.d/34-qt-day.sh` |
| The app menu's search for files | works | the file index wasn't started here: `checks.d/59-hearth-services.sh` |
| Settings | works | the same app; pages below: `tests.d/32-qt-desktop.sh` |
| What Settings asks Hearth's own app: Storage, Library sources, Import, the installer's page | works | Storage and Import: `tests.d/58-programs.sh`; the others come from the same app and weren't each tried |
| Files, USB sticks, drive letters, 7-Zip, thumbnails, vaults | works | `tests.d/34-qt-day.sh`, `checks.d/58-programs.sh` |
| Photos from an iPhone (HEIC) | works | an iPhone's own picture and two others, each beside what libheif makes of it: `tests.d/59-phone-pictures.sh`. For the owner: below |
| Windows PCs' shared folders, and yours for them | works | `checks.d/58-programs.sh` |
| Previous versions of your files, in Files and Settings › Restore points (Btrfs snapshots) | missing | Hearth's own drive is ext4 here (the installer, the updates and going back are written for it), and ext4 can't keep a folder as it was without a second copy of everything. Btrfs for the data partition would bring it back; backups to another drive are there |
| System Restore | differently | your settings go back, as on Debian: copies of small files, no Btrfs in it. The version doesn't go back with them, since a system here doesn't say its number yet; Updates › Go back does that |
| Bringing games and files over from other drives (Import) | works | a Windows drive and a second one, copied and moved: `checks.d/58-programs.sh`; the page opens: `tests.d/58-programs.sh`. Epic, GOG and Lutris games weren't tried |
| Giving another system's room to Hearth | missing | Debian's helper grows Btrfs; here it says no before touching anything (`checks.d/58-programs.sh`) |
| The browser, web video | works | `tests.d/50-apps.sh` |
| Hearth's apps | works | `tests.d/50-apps.sh` opens each |
| Flatpak apps, AppImages | works | `tests.d/50-apps.sh` |
| `.deb` packages | not needed | the owner: "Need to add them all except the packages"; it says what to use instead |
| Steam, Proton, Game Mode and back | works | nobody signs in to Steam in a test, so no game was started from it: `tests.d/40-games.sh`, `tests.d/41-games-mode.sh` |
| Hearth Sync, Link and Music in Steam (Decky) | missing | on hearth/scratch-steam |
| MangoHud's overlay | missing | on hearth/scratch-steam |
| A handheld's microSD card in Steam by itself | not tried | hearth-drives opens it and tells Steam, once Steam runs; being proven on hearth/scratch-steam-2 |
| Nvidia's own driver | works | on a pretended card only: `tests.d/63-nvidia.sh` |
| Recording and sharing the screen with an Nvidia card's encoder | not tried | FFmpeg and GStreamer have it now (`checks.d/58-programs.sh`), and x264 for a PC without one; only a real card can show it |
| Instant replay (gpu-screen-recorder) | not tried | the version Debian's edition has is here and starts (`checks.d/58-programs.sh`); recording takes a real card |
| Playing on another device (PC Remote Play's host) | not tried | the encoders and pieces it needs are here now; the app is one to Get (`apps/STORE.md`). Sunshine isn't here |
| Remote desktop (VNC) | missing | its service is on hearth/scratch-store |
| Send to TV, Hearth Link, sync | not tried | its program and service are here; no two devices were tried together |
| Phone link | works | its service is here now and waits until it's turned on: `checks.d/59-hearth-services.sh`; no phone was tried |
| Wi-Fi, wired, hotspot, WireGuard, Wi-Fi with a name and password | works | with pretend cards: `checks.d/22-services-wifi.sh`, `checks.d/20-services.sh` |
| OpenVPN | works | Settings takes the file and it connects, to a server of the test's own: `checks.d/58-programs.sh` |
| Other work VPNs (L2TP, PPTP, Cisco, SSTP, Fortinet, IPsec) | missing | Settings says so |
| Tailscale | works | an app to Get: `tests.d/52-store.sh`; nobody signs in to it in a test |
| Bluetooth: headphones, controllers, files | works | a pretend card: `checks.d/20-services.sh`. No AAC sound (its license) |
| Sound: speakers, microphone, per app | works | `checks.d/23-services-sound.sh` |
| Printing | works | printers that need no driver, on the network or a cable: `checks.d/24-services-printing.sh`, `checks.d/58-programs.sh` |
| Older scanners that need a driver of their own | works | SANE's 85 drivers, 1,361 kinds of scanner; tried with SANE's own pretend one: `checks.d/58-programs.sh` |
| Printers that need their maker's driver | missing | Debian's edition has none built in either, but a person can add one there with a `.deb`; here nothing can be added |
| Scanning | works | `checks.d/58-programs.sh` |
| Home server, server mode, AI engines | works | its services are here, off until they're turned on, and Podman is one to Get: `tests.d/52-store.sh`, each thing in `apps/HOME-SERVER.md`; a real UPS and a day's use weren't tried |
| Memory settings after a restart, the memory guard | works | they were forgotten at every start: `checks.d/59-hearth-services.sh` |
| Timers: restore points, App history, what you downloaded today, saves, drive health, Claude's updates | works | none of them ran here: `checks.d/59-hearth-services.sh` |
| Sleep, the lid, the power button | works | a virtual PC's sleep: `tests.d/60-devices.sh` |
| Hibernating | not needed | would risk the data partition: `programs/README.md` |
| Brightness, night light, screens and scale | works | `tests.d/32-qt-desktop.sh`; a screen over its cable: only a real one can show |
| Screen colour profiles (ICC) | not needed | Mantel's window manager never used them on Debian either; the page says colord isn't there |
| OpenCL | not needed | Debian's edition doesn't have it either; Info center says so. Flatpak apps bring their own |
| Fingerprints | works | a pretend reader: `checks.d/58-programs.sh` |
| Saved passwords | works | `checks.d/55-keyring.sh` |
| The screen reader | differently | Hearth's own, small: `tests.d/58-programs.sh`. Settings, Files and the Store say nothing to it (nor to Orca on Debian) |
| Magnifier, colour filters, bigger text, sticky keys | works | in Firebox and Mantel, the same |
| Languages and keyboards | works | `checks.d/20-services.sh`; 33 languages' formats here, 47 on Debian |
| Chinese, Japanese and Korean typing | not needed | fcitx5 from Flathub, only on KWin: it doesn't type on Mantel's window manager on Debian either. Worth making for both |
| A game kept to the processor cores chosen for it | not tried | `systemctl set-property AllowedCPUs`: being made on hearth/scratch-steam-2 |
| Making a USB stick for Linux | not tried | the same helper |
| Making a USB stick for Windows | not tried | Windows' big file is split and put together again (`checks.d/58-programs.sh`); no whole stick was made |
| DVDs and CDs | differently | films that aren't locked play; "Add DVD decoding" can't add it here |
| The Logitech G15 | not tried | its service starts when one is plugged in (it wasn't here before); the G-keys need a helper of their own first |
| Remap | works | a pretend controller's button types a key; off until it's turned on: `checks.d/58-programs.sh` |
| Mouse | not tried | its helper starts when it's asked (`checks.d/58-programs.sh`); no gaming mouse was there |
| Lights | missing | OpenRGB can come from Flathub. Lights on a cable inside the PC could work; USB ones need a right that would open keyboards to every program: the owner's decision |
| Tuning the graphics card (LACT) | not tried | its helper is here, off until it's used, and answers the page (`checks.d/58-programs.sh`); no card was there to tune |
| Firmware updates | works | a pretend part's, put in, and cut halfway by a power cut: `tests.d/76-firmware.sh`; no real part's was ever written |
| Send logs | works | `tests.d/64-send-logs.sh` |
| `ssh`, `rsync` in the terminal, `nano`, a phone's files by sshfs | works | `checks.d/58-programs.sh`; `sshd` isn't here, so nobody gets in that way |
| Two people's games side by side | missing | needs its service to open a second screen |
| Several players' own screens (multi-seat) | not needed | archived on Debian |
| Hearth's own Game Mode, KWin, Plasma, GNOME, COSMIC | not needed | archived (`docs/ARCHIVED.md`) |

## From the USB stick

Hearth's own services are for a PC it's installed on. Started from the stick, these stay off, whoever asks (`parity/services.list`, `stick`):
three marks say it's the stick, and any one is enough. `hearth-memory` also refuses to make a swap file there, asked by hand too.

| Off | Why |
| --- | --- |
| `hearth-memory`, `hearth-memguard` | they turn on or make a swap file. Packed memory is there anyway; a program that takes all of it is only stopped by the kernel |
| `hearth-diskguard` | sets 2 GB aside on the drive |
| `fstrim` | tells a drive what's free. Installed, only Hearth's own files' partition is told, never another system's |
| `hearth-disks-health` | asks drives how they are |
| `hearth-saves-auto`, `hearth-restore-points`, `hearth-briefcase-sync` | they write copies, to another drive too |
| `hearth-tidy` | it moves and deletes old files |
| `hearth-files-autoconnect`, `hearth-mods-remount` | they open other PCs' folders, and lay files over a game's |
| Home server: `hearth-home-server-backup`, `hearth-home-server-snapshots`, `hearth-home-server-receive`, `hearth-home-server-power`, `hearth-home-server-wake`, `hearth-home-server-services`, `hearth-home-server-alerts` | they write to drives, and turn the PC off and on by the clock. Changing something in Home server says it needs an installed Hearth OS |
| A UPS (NUT): `nut-driver-enumerator`, `nut-server`, `nut-monitor` | a UPS keeps what it's told, and they turn the PC off |
| `hearth-search`, `hearth-app-history`, `hearth-net-today`, `hearth-claude-update` | they write to the stick all the time, or download |

Left on there: the game cores and a program's limits (only once you choose them), Screen power saving, Phone link (only once it's on), the notice for a disc,
and the player count. None of them writes to a drive. Home server's own drives, and any mirror (Btrfs over several drives), stay
closed too (`tests.d/73-other-systems-drives.sh`). `mdadm` isn't in the system, so a Linux RAID can't be put together at all.

## For the owner to decide

- **HEIC pictures, HEVC and H.264 video, before the first public release.** libheif and libde265 aren't in: FFmpeg reads HEIC itself and
  hearth-handy puts the picture together. FFmpeg is built with its GPL parts (`--enable-gpl --enable-version3`), so as a whole it's
  GPL-3.0-or-later; x264 is GPL-2.0-or-later, and GStreamer's x264 part (gst-plugins-ugly) is LGPL and uses it. Their license texts are kept in
  `/usr/share/licenses` (`checks.d/58-programs.sh`). Those licenses let Hearth ship them, if the source goes with it or is offered. Patents
  are a question of their own: HEVC (reading it is enough) and H.264 (reading and making it) are covered in some countries, whoever's
  program it is, and an open source license doesn't settle that. Hearth OS on Debian installs the same abilities from Debian (`ffmpeg`,
  `libheif-examples`, `libheif-plugin-libde265`, `gstreamer1.0-plugins-ugly`); here Hearth would hand them out itself. The owner's to decide,
  best with somebody who knows the law; they can also be left out, or be something people Get.
- **License texts and the source.** `sources/sources.py` collects both for everything that's fetched and every Rust part, and the build stops
  without them (`parts.d/97-licenses.sh`). People read them in `/usr/share/licenses` (`LIST.txt` first); no page of Settings shows them, on
  Debian neither, so that would need a picture first. `sources.py bundle` makes one folder of all of it and `check` says whether it's whole. The source can go up beside an image, or be promised in writing for three years:
  the owner's to choose with the first publishing. Beside it is simpler, and nobody has to answer a letter.
- **Lights on a USB cable**: OpenRGB needs the right to talk to any such device, a keyboard among them, for every program the person runs. Hearth
  from scratch gives nobody that (`devices/udev`, rule 72). A helper of Hearth's own that only sets lights would be the way.

## Who can get at it today

Looked up on Dec 26, 2026. The project on GitHub is public.

| What | Who can get it |
| --- | --- |
| The recipes, this file, every branch | everybody |
| What a run keeps: the whole system (`scratch-system`, 2 days), what it's built from (`scratch-built`, 14 days: `BUILT` needs it), the start-up files (`hearth-scratch`, 7 days; 178 older copies are there for up to 90), a USB image (14 days) | anybody signed in to GitHub, whoever they are. Nvidia's driver and Proton are inside |
| What a run says (its log and notes) | the short notes everybody, the whole log anybody signed in |
| The pictures and lists of `hearth-scratch-pictures` | only who may write to the project: it's a draft |
| A release, the Store's list | nothing of Hearth from scratch is there |

So copies of it can be had already, though nobody was told of them, and those before `parts.d/97-licenses.sh` don't have every license text.
A public project's runs can't be hidden: whether to keep them for a shorter time, delete the old ones or build in a private project is the owner's decision.

## The owner's PCs

`tests.d/61-parts-covered.sh` holds every part known from the logs he sent against this kernel's drivers. None of it has been started on a real one.

| PC | Here | Its fixes on Debian |
| --- | --- | --- |
| The Nvidia desktop (RTX 5070) | not tried | Nvidia's layer; nouveau when it doesn't come up |
| The other desktop (AM4) | not tried | none of its own |
| The Lenovo laptop (i3-N305) | not tried | Screen power saving off by itself: its service wasn't here, now it is (`parity/services.list`) |
| ROG Xbox Ally | not tried | Handheld Daemon, the wake-up rule, the power button after waking (`hearth-sleep`) |
| Legion Go S | not tried | the controller's driver order (`hearth-legion-go-s.conf`), Wi-Fi (`hearth-mt7921e.conf`) |
| HP x360 Chromebook | not tried | speakers, touchscreen: part 60 |
| His dad's PC (Logitech G15) | not tried | the keyboard's service is here now |

## Every package

Each package `os-bases/peppermint/build.sh` asks for. A line: how it is, what proves it or why, then the names.

- works · `checks.d/20-services.sh` · network-manager wpasupplicant iw bluez bluez-obexd upower udisks2 rtkit power-profiles-daemon systemd-resolved systemd-timesyncd libnss-mdns libnss-myhostname avahi-utils avahi-daemon ca-certificates openssl nftables smartmontools curl wireless-regdb
- works · `checks.d/23-services-sound.sh` · pipewire pipewire-audio pipewire-pulse pipewire-alsa pipewire-bin pulseaudio-utils wireplumber libspa-0.2-bluetooth alsa-utils libasound2 libasound2t64 libpulse0
- works · `checks.d/24-services-printing.sh` · cups cups-filters libcups2t64
- works · `checks.d/30-session.sh` · greetd labwc xwayland polkitd pkexec sudo dbus kmod udev util-linux procps
- works · `checks.d/10-qt.sh` · python3 python3-evdev python3-dbus python3-gi python3-yaml qt6-wayland qt6-svg-plugins qt6-qpa-plugins qt6-image-formats-plugins qml6-module-qtquick qml6-module-qtquick-layouts qml6-module-qtquick-particles qml6-module-qtquick-window qml6-module-qtquick-controls qml6-module-qtquick-templates qml6-module-qtquick-shapes qml6-module-qtquick-effects qml6-module-qtqml-workerscript qml6-module-qtqml-models qml6-module-qtquick-dialogs grim slurp brightnessctl wlr-randr wlsunset wl-clipboard wtype wlopm playerctl foot qrencode librsvg2-common libgdk-pixbuf2.0-bin breeze-icon-theme fontconfig libfontconfig1 libfreetype6 less pciutils locales libgl1 libegl1 libdrm2 libwayland-client0 libwayland-egl1 fonts-inter fonts-noto-core fonts-noto-cjk fonts-noto-color-emoji fonts-dejavu-core fonts-liberation fonts-liberation2 fonts-crosextra-carlito fonts-crosextra-caladea zstd xz-utils gpg gnupg libuuid1
- works · `checks.d/50-apps.sh` · flatpak bubblewrap xdg-desktop-portal xdg-desktop-portal-gtk xdg-desktop-portal-wlr xdg-user-dirs xdg-utils libfuse2t64 fuse3 libwebkit2gtk-4.1-0 gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-libav gstreamer1.0-tools gstreamer1.0-pipewire gstreamer1.0-vaapi libarchive-tools libgtk-3-0 libgtk-3-0t64 libgtk-3-bin libnotify-bin libnotify4 libglib2.0-bin hicolor-icon-theme adwaita-icon-theme wf-recorder libva2 libva-drm2 libatk-bridge2.0-0t64 libatspi2.0-0t64 uidmap libxss1 libxcb-dri3-0 libx11-xcb1 libxcomposite1 libxdamage1 libxrandr2 libxt6 libxt6t64 libxtst6 libcap2
- works · `checks.d/55-keyring.sh` · gnome-keyring libpam-gnome-keyring libsecret-1-0 libsecret-tools
- works · `checks.d/58-programs.sh` · bolt usbutils ipp-usb sane-airscan hunspell-en-us zbar-tools icoutils dmidecode hdparm samba gvfs gvfs-backends gvfs-fuse gocryptfs fprintd libpam-fprintd tesseract-ocr tesseract-ocr-eng poppler-utils git espeak-ng parted mesa-utils 7zip p7zip-full at-spi2-core
- works · `tests.d/40-games.sh` · gamescope mesa-vulkan-drivers libgl1-mesa-dri libglx-mesa0 libegl-mesa0 libgbm1 mesa-va-drivers libvulkan1 vulkan-tools steam-devices
- works · `tests.d/63-nvidia.sh` · nvidia-open nvidia-driver nvidia-kernel-open-dkms nvidia-driver-libs
- works · `tests.d/60-devices.sh` · linux-image-amd64 firmware-linux-free firmware-misc-nonfree firmware-amd-graphics firmware-intel-graphics firmware-iwlwifi firmware-realtek firmware-atheros firmware-mediatek firmware-brcm80211 firmware-intel-sound firmware-sof-signed firmware-cirrus firmware-linux firmware-nvidia-graphics amd64-microcode intel-microcode intel-media-va-driver
- works · `checks.d/65-sensors.sh` · iio-sensor-proxy
- works · `checks.d/62-handheld.sh` · python3-rich python3-xlib python3-serial python3-pyroute2 libusb-1.0-0
- works · `tests.d/70-install.sh` · e2fsprogs dosfstools btrfs-progs exfatprogs ntfs-3g fdisk
- differently · its own program does what Hearth uses of it (`qt/programs.list`) · sane-utils orca systemd systemd-sysv gdb steam-installer psmisc zenity lm-sensors
- differently · hearth-splash, hearth-boot and hearth-install do this here · plymouth plymouth-themes dracut shim-signed grub-efi-amd64-signed efibootmgr gdisk
- differently · Mantel draws its own password window (`tests.d/32-qt-desktop.sh`) · policykit-1-gnome mate-polkit lxpolkit lxqt-policykit polkit-kde-agent-1
- differently · FFmpeg and tracepath are used instead · iputils-tracepath traceroute ffmpeg
- missing · on hearth/scratch-steam · mangohud mangoapp gamemode libgamemode0
- works · `tests.d/52-store.sh`, to Get · tailscale podman syncthing restic rclone slirp4netns passt libnss3
- works · `tests.d/76-firmware.sh` · fwupd
- works · `tests.d/59-phone-pictures.sh` · libheif-examples libheif-plugin-libde265
- works · `checks.d/58-programs.sh` · wimtools network-manager-openvpn openssh-client rsync sshfs nano input-remapper gstreamer1.0-plugins-ugly
- not tried · an Nvidia card's encoder and a gaming mouse: only real ones can show · gstreamer1.0-plugins-bad ratbagd
- missing · the other VPNs from work · network-manager-strongswan network-manager-l2tp network-manager-pptp network-manager-openconnect network-manager-sstp network-manager-fortisslvpn
- missing · Lights · openrgb
- missing · playing on another device with Moonlight · sunshine
- works · `tests.d/52-store.sh`, with a pretend UPS; no real one was there · nut-client nut-server
- missing · Benchmark leaves these tests out · fio vkmark glmark2 glmark2-x11 glmark2-wayland
- missing · drives with XFS open, they can't be made or repaired · xfsprogs
- missing · Maps can't ask where you are · geoclue-2.0
- missing · sounds other apps ask for by name · sound-theme-freedesktop
- missing · a second person's game with saves of its own (co-op) · fuse-overlayfs
- missing · `file` and `lsof` in the terminal · file lsof
- not needed · `.deb` and Debian boxes (the owner: everything but the packages) · distrobox acpi-call-dkms linux-headers-amd64
- not needed · containers' own copying, done by Podman · skopeo
- not needed · programs with a KDE or Qt look of their own · qt5ct qt6ct breeze kde-cli-tools plasma-integration kglobalacceld milou kwin-addons kwin-style-aurorae aurorae kwin-wayland libkscreen-bin kscreen libkf6config-bin qml6-module-org-kde-kirigami xdg-desktop-portal-kde qml6-module-qt5compat-graphicaleffects qml6-module-qtquick-virtualkeyboard qt6-xdgdesktopportal-platformtheme qt5-xdgdesktopportal-platformtheme
- not needed · an X11 desktop or its tools · sddm xserver-xorg-core xserver-xorg-input-libinput xserver-xorg-video-amdgpu x11-utils x11-xserver-utils xdotool xfce4-session xfwm4 xfce4-panel xfdesktop4 xfce4-settings xfce4-terminal thunar xfce4-whiskermenu-plugin xfce4-pulseaudio-plugin xfce4-notifyd network-manager-gnome
- not needed · hearth-stage shows the sign-in · cage
- not needed · Mantel keeps the clipboard's history itself · cliphist
- not needed · its video page goes on without it (Boot & startup) · qml6-module-qtmultimedia
- not needed · nobody on this system asks for it · cpio pipewire-jack v4l-utils firmware-libertas libdebuginfod1t64 libdebuginfod-common speech-dispatcher libayatana-appindicator3-1 libsdl2-2.0-0 libcap2-bin python3-venv glycin-loaders cryfs minigalaxy libdbus-glib-1-2

## Every file of Hearth's own

`os/system_files` and `os-bases/peppermint/system_files`. The services and timers one by one, with what becomes of each: `parity/services.list`.

- works · `tests.d/10-qt.sh` · /usr/bin/* /usr/libexec/hearth-app-kinds /usr/libexec/hearth/* /usr/libexec/nimbus/* /usr/share/hearth/* /usr/share/nimbus/app-signing.pub /usr/share/icons/*
- differently · one by one in `parity/services.list`: here, on another helper's branch, or not needed (`checks.d/59-hearth-services.sh`) · /usr/lib/systemd/system/hearth-*.service /usr/lib/systemd/system/hearth-*.timer /usr/lib/systemd/user/* /etc/xdg/autostart/hearth-g15.desktop
- works · `checks.d/50-apps.sh` · /usr/share/hearth-browser/* /usr/share/dbus-1/services/* /usr/share/xdg-desktop-portal/portals/hearth.portal /etc/xdg/nimbus-xdg-terminals.list /usr/share/applications/*
- works · `checks.d/20-services.sh` · /usr/lib/NetworkManager/conf.d/50-hearth-wifi-powersave.conf /usr/share/pipewire/pipewire-pulse.conf.d/50-hearth-games.conf
- works · `checks.d/30-session.sh` · /usr/share/polkit-1/* /usr/share/sddm/themes/hearth/*
- works · `checks.d/58-programs.sh` · /etc/pam.d/hearth-fingerprint /etc/pam.d/hearth-fingerprint-polkit
- works · `checks.d/60-devices.sh` · /usr/lib/modprobe.d/* /usr/lib/sysctl.d/* /usr/lib/udev/rules.d/50-hearth-handheld-wakeup.rules /usr/lib/udev/rules.d/71-hearth-motion.rules /usr/lib/udev/rules.d/70-hearth-backlight.rules /usr/lib/udev/rules.d/70-hearth-g15.rules /usr/lib/udev/rules.d/70-hearth-power-plug.rules
- differently · its own rules let the person at the PC use controllers and nothing typed on (`devices/udev`) · /usr/lib/udev/rules.d/70-hearth-buttons.rules /usr/lib/udev/rules.d/70-hearth-uinput.rules
- differently · `hearth-sleep` notes when it woke · /usr/lib/systemd/system-sleep/hearth-resumed
- differently · part 30's own files say this · /etc/sudoers.d/hearth-wheel /usr/share/polkit-1/rules.d/48-hearth-wheel-admin.rules /usr/lib/systemd/logind.conf.d/50-hearth-power.conf /usr/lib/sysusers.d/hearth-greeter.conf /usr/lib/tmpfiles.d/hearth-greeter.conf
- differently · hearth-init keeps the last five starts' logs · /usr/lib/systemd/journald.conf.d/10-hearth-persistent-journal.conf
- differently · hearth-splash draws the start-up picture; the six to choose from aren't here, and Settings' Use this is greyed out and says why · /usr/share/plymouth/themes/*
- differently · hearth-drives opens the card and tells Steam; not tried with one · /usr/lib/udev/rules.d/70-hearth-game-card.rules
- works · `checks.d/58-programs.sh` · /etc/profile.d/hearth-local-bin.sh
- not needed · fish isn't here · /etc/fish/conf.d/hearth-local-bin.fish
- works · `tests.d/58-programs.sh` · /etc/skel/.local/share/nimbus/desktop.json
- not needed · hibernating · /usr/lib/systemd/system-sleep/hearth-restart-keep
- not needed · several players' own screens: archived · /etc/pam.d/hearth-seat /usr/lib/systemd/system/hearth-seat@.path
- not needed · Debian packages over the system · /usr/bin/hearth-unlock /usr/share/hearth/unlock/*
- not needed · how Debian starts, updates and signs in · /usr/lib/bootc/* /usr/lib/bootupd/* /usr/lib/dracut/* /usr/lib/ostree/* /usr/share/hearth/grub-theme/* /usr/libexec/nimbus/hearth-bls-grub /usr/libexec/nimbus/hearth-boot-move /usr/lib/systemd/system-generators/hearth-etc-guard /usr/lib/systemd/system/bootc-fetch-apply-updates.service.d/* /usr/lib/systemd/system/*.d/* /usr/lib/systemd/system/hearth-bls-grub-refresh.path /usr/lib/systemd/system/hearth-boot-guard-refresh.path /usr/lib/systemd/system/hearth-hosts.path /usr/lib/systemd/system/hearth-update-mirror.socket /usr/lib/systemd/system/sockets.target.wants/hearth-update-mirror.socket /usr/lib/systemd/system/nimbus-autologin.service /etc/sddm.conf.d/zz-hearth-theme.conf /usr/lib/tmpfiles.d/hearth-resolv-conf.conf /usr/lib/NetworkManager/conf.d/90-hearth-dns.conf
- not needed · KDE, GNOME and COSMIC · /usr/share/gnome-shell/* /usr/share/hearth-cosmic/* /usr/share/hearth-plasma/* /usr/share/kio/* /usr/share/kwin-wayland/* /usr/share/kwin/* /usr/share/plasma/* /usr/share/solid/*

## What hearth-admin does as root

- works · `checks.d/30-session.sh` · password confirm-password user-add user-remove user-type user-picture autologin
- works · `checks.d/20-services.sh` · timezone ntp time-set hostname locale wifi-psk firewall-status firewall-on firewall-off firewall-allow firewall-remove firewall-incoming lid
- not tried · it needs a Bluetooth radio (its rule and files: `test_hearth_pc_panel.py`) · bluetooth-wake
- not tried · it needs a camera on USB (its rule and files: `test_hearth_pc_panel.py`) · camera
- works · `checks.d/24-services-printing.sh` · printer-add printer-cancel-job printer-default printer-discover printer-pause printer-remove printer-resume
- works · `checks.d/58-programs.sh` · fingerprint-places
- works · `tests.d/71-updates.sh` · update update-check update-status rollback
- works · `tests.d/32-qt-desktop.sh` · write-file journal-read login-background
- differently · Handheld Daemon and the makers' own switches (`checks.d/62-handheld.sh`); `ryzenadj` isn't here · tdp tdp-info
- not tried · the same Python as on Debian · usb-check usb-raw usb-prepare usb-ventoy usb-finish system-part-install system-part-remove system-part-retry system-part-back system-part-erase
- missing · on hearth/scratch-steam · decky-install decky-remove decky-start decky-stop
- works · `tests.d/76-firmware.sh` · firmware-refresh firmware-update
- missing · only for Fedora · dvd-decoding-add dvd-decoding-remove
- works · `checks.d/58-programs.sh` · import-scan import-run import-unmount
- missing · made for a Btrfs drive; they say no here · takeover-plan takeover-run space-status space-grow space-clear-journal
- missing · hearth-splash has one picture · boot-splash
- missing · there's no Recovery page to restart into · recovery-next-start
- missing · updates are only ever got when you ask · auto-update update-pause
- not needed · hibernating · hibernate-setup hibernate-reboot
- not needed · Debian's own packages, start and sign-in · unlock deb-install deb-remove driver-install move-to-new-os auto-move-to-debian signin-session home-repair oem-finish
- not needed · several players' own screens: archived · seats-setup seats-remove seats-acl seats-start seats-stop

## Every Settings page

Mantel's pages; Settings in Rust has the same ones. `tests.d/32-qt-desktop.sh` opens them and fails on a raw error. A page is under "works" when what it changes works here.

- works · `tests.d/32-qt-desktop.sh` · SetHome SetCategory SetAppearance SetGlass SetMyLooks SetLookMore SetWallpaperMore SetBarDock SetDesktopLayout SetMenuEditor SetRooms SetFirebox SetQuick SetSounds SetNotifications SetRecentFiles SetClipboard SetFonts SetDefaults SetFileTypes SetApps SetAutostart SetAppPermissions SetBrowser SetChangesPage SetAbout SetInfoCenter SetStartup SetSignin SetUsers SetAccounts SetDisplay SetAccessibility SetKeyboard SetMouse SetPushToTalk SetTablet SetController SetDevices SetTrivet SetClaude SetChatGPT SetDiscord SetInstall
- works · `checks.d/20-services.sh` · SetWifi SetNetDetails SetProxy SetHotspot SetBluetooth SetBtDevices SetBtReceive SetDateTime SetRegion SetLanguages SetLanguagePacks SetFirewall SetPower SetPowerProfiles SetPowerAwake SetBattery SetStorage SetDrives
- works · `checks.d/23-services-sound.sh` · SetSound SetSoundApps SetSoundSpeakers
- works · `checks.d/24-services-printing.sh` · SetPrinters SetPrintQueue SetInkLevels
- works · `checks.d/58-programs.sh` · SetScanners SetScanPdf SetSpellcheck SetUsbDevices SetThunderbolt SetVaults SetHomeShares
- works · `checks.d/59-hearth-services.sh` · SetSearch SetMemory SetRestorePoints SetPhone SetPhoneMessages SetServices SetG15
- works · `checks.d/55-keyring.sh` · SetPasswords
- works · `tests.d/50-apps.sh` · SetStore SetLink SetHearthNet SetWinApps
- works · `checks.d/62-handheld.sh` · SetHandheld
- works · `tests.d/41-games-mode.sh` · SetGames SetGamePerf SetSteam
- missing · there's nothing to update from until something is published · SetUpdates
- missing · the six start-up pictures (Use this is greyed out and says why); Game Mode's animations can be chosen · SetBoot
- missing · Hearth's own sign-in is the only one here, so the choice between two does nothing · SetLoginScreen
- differently · WireGuard and OpenVPN work, the others say they aren't here · SetVpn
- works · their helpers: `tests.d/76-firmware.sh` · SetFirmware SetFirmwareHistory
- not tried · its service or program is here now, and no page was gone through (`apps/HOME-SERVER.md`, `apps/STORE.md`) · SetHomeServer SetHomeSetup SetHomeServices SetHomeApps SetHomeAI SetHomeAIDevices SetHomeAlerts SetHomeBackups SetHomeDrives SetHomeFamily SetHomeFiles SetHomeGaming SetHomePeople SetHomePhone SetHomeSafety SetHomeTailscale SetServerMode SetAIEngine SetAIModels SetAIDescribe SetRemote SetRemoteDesktop SetSaveSync SetSavedGames
- missing · needs a Store app that isn't tried here · SetHearthHelper SetHearthMemory SetCoolerScreen SetPrinters3D
- not needed · says it needs KWin, on Debian too · SetInputMethods

## Every item in the Store's list

What the Store's helper found, item by item: `apps/STORE.md`.

- works · `tests.d/50-apps.sh` · accessibility ai-engines benchmark browser calculator calendar camera capture clock colour-filter connect contacts controller controller-lab desktop-layouts disk-usage disks documents emoji family file-chooser files fonts g15 gamestore hearth-link hearth-notes ideas keys logs looks mantel maps mods nearby network-tools paint photos player printers recorder reliability resmon saves server settings share-screen sheets slides sounds store system-info system-restore task-manager terminal text-editor time-notes usb-maker weather welcome windows-app write
- works · to Get, one by one in `apps/STORE.md`: `tests.d/52-store.sh` · ai-share-helper home-server-helper storage-helper command-center hearth-ai capture-card game-fixer proton-manager retro retro-to-steam studio beat-maker bottles hearth-3d shield listen helper imagine passwords cloud home forge pc-remote-play trivet cleanup cooler-screen
- missing · on hearth/scratch-steam · decky-hearth-sync decky-hearth-link decky-hearth-music overlay
- works · `checks.d/58-programs.sh` · remap
- not tried · no gaming mouse was there · mouse
- missing · a program under it isn't here · lights memory
- missing · Hearth's own Chromium isn't built here · theater
- missing · only a `.deb` from its own project · beacon
- missing · built on a newer system; Debian can't start it either · console-remote-play
- not needed · KDE's; Documents does it · reader
- not needed · archived: Steam's Game Mode is used · game-mode hearth-core steam-engine
- not needed · the start menu does what it's for · recovery
- not needed · not out anywhere yet · hearth-buddy

## What the roadmap says is done

783 things are ticked. Nearly all are in programs both have (Mantel, Settings, Files, the apps, Hearth Link), so what decides is whether what's
under them is here: the tables above. The 783 weren't each tried here. By release, what's known not to work:

- not tried · the same programs; not gone through one by one · 0.0.18 0.0.19 0.0.20 0.0.21 0.0.22 0.0.23 0.0.24 0.0.25 0.0.26 0.0.27 0.0.28 0.0.29 0.0.30 0.0.31 0.1.0 0.1.1 0.1.2 0.1.3 0.1.4 0.1.5 0.1.6 0.1.7 0.1.8 0.1.9 0.2.0 0.2.1 0.2.2 0.2.3 0.2.4 0.2.5 0.2.6 0.2.7 0.2.8 0.2.9 0.2.10 0.3.0 0.3.1 0.4.0 0.5.0 0.5.1 0.6.0 0.6.1 0.6.2 0.6.3 0.6.4 0.6.5 0.6.51 0.6.52 0.6.53 0.6.54 0.6.55 0.6.56 0.6.57 0.6.58 0.6.59 0.6.60 0.6.61 0.6.62 0.6.63 1.0 1.1 1.4 1.5 1.6 1.7 1.8 1.9 1.12 1.13 1.17 1.18
- missing · Recovery's page (Home server and its AI are here now: `apps/HOME-SERVER.md`) · 1.10 1.14
- missing · choosing the start-up picture; games kept over a restart (hibernating) · 1.11
- missing · DVD decoding; an Nvidia card's encoder isn't tried; Fedora's own things aren't needed · 1.15 1.16
- missing · Theater; remote play's host and the microSD card in Steam aren't tried · Planned_next

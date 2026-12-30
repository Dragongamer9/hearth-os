#!/bin/bash
set -e
# Fail the image build if Calamares cannot extract the bundled system offline.
command -v rsync >/dev/null
command -v unsquashfs >/dev/null
test -r /usr/lib/calamares/modules/unpackfs/main.py
test -r /etc/calamares/modules/unpackfs.conf
ln -sf /usr/share/zoneinfo/UTC /etc/localtime
# This is an already provisioned live image, not an unconfigured installation.
systemctl mask systemd-firstboot.service

cat > /etc/pacman.d/mirrorlist <<'MIRRORS'
Server = https://geo.mirror.pkgbuild.com/$repo/os/$arch
Server = https://mirror.rackspace.com/archlinux/$repo/os/$arch
Server = https://mirrors.kernel.org/archlinux/$repo/os/$arch
MIRRORS

# The login screen needs the GPU and input devices.
usermod -aG video,input,render greeter

id liveuser >/dev/null 2>&1 || useradd -m -G wheel,audio,video,render,input -s /bin/bash -c "Live User" liveuser
passwd -d liveuser
chmod 440 /etc/sudoers.d/lumenos-live

# The live session opens the installer and pins it to the start menu. Only
# liveuser gets this; /etc/skel keeps the plain default for installed users.
install -d -o liveuser -g liveuser /home/liveuser/.config/lumen
{
    # Top-level keys must precede the file's [tables].
    echo '# lumenOS live session'
    echo 'pinned = ["lumenos-install", "lumen-files", "firefox", "io.github.kolunmi.Bazaar", "localsend"]'
    echo 'autostart = ["lumenos-install"]'
    echo
    cat /etc/skel/.config/lumen/config.toml
} > /home/liveuser/.config/lumen/config.toml
chown liveuser:liveuser /home/liveuser/.config/lumen/config.toml

# The desktop leaves its theme here for the login screen.
install -d -o liveuser -m 755 /var/lib/lumen

# Calamares' own launcher would start it without a Wayland display.
rm -f /usr/share/applications/calamares.desktop

# Pacman must also be usable in the live session.
pacman-key --init
pacman-key --populate archlinux
# Flathub is ready before first boot; both bundled apps work offline.
flatpak --system remote-add --if-not-exists flathub /usr/share/lumenos/flathub.flatpakrepo
systemctl enable greetd.service NetworkManager.service bluetooth.service systemd-timesyncd.service fstrim.timer
# Branding must also survive Arch's upstream os-release symlink.
install -m 644 /etc/lumenos-release /usr/lib/os-release
rm -f /etc/os-release
cp /etc/lumenos-release /etc/os-release
printf 'lumenOS \\r (\\l)\n\n' > /etc/issue
# Default installed-user favorites, without the live installer.
sed -i '1i pinned = ["lumen-files", "firefox", "io.github.kolunmi.Bazaar", "localsend", "lumen-terminal"]' /etc/skel/.config/lumen/config.toml

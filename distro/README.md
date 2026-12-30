# lumenOS

An Arch Linux based live and installable image with the native Lumen desktop.
The image includes Bazaar, LocalSend, Firefox, Lumen's native apps, working
Flathub configuration, Bluetooth, NetworkManager and PipeWire. Fastfetch shows
lumenOS without a logo. The installer uses a plain lumenOS text wordmark.

## Installation

Write the ISO to a USB using an image-writing application, then boot it. The
live desktop signs in automatically and opens **Install lumenOS**. Close the
installer to try the desktop; reopen it from Start whenever ready.

The graphical wizard handles language, keyboard, time zone, storage, user
account and bootloader setup. Review its disk summary carefully before the
final installation confirmation. No partition changes occur just by booting
or trying the desktop. Installation copies the complete desktop and bundled
apps from the ISO and does not require an Internet connection. Internet is
needed for browsing Bazaar and downloading additional apps.

The installed system uses Lumen's login screen and your chosen user/password.
Live autologin, the live user, passwordless sudo, live authorization rules and
the installer launcher are removed. System administration uses the user's
password. Display configuration defaults to automatic detection; developer
monitor names and scaling overrides are not shipped as active settings.

Hardware Locality (`lstopo`), Isotope and the private file picker are absent
from Start. The internal picker and libraries needed by other programs remain
available. Bazaar installs and updates Flatpak applications. Arch packages can
be updated with `sudo pacman -Syu`.

Minimum installer checks: 4 GiB memory and 32 GiB storage. x86-64 UEFI and legacy
BIOS boot are configured. Secure Boot signing is not configured.

## Build

On Arch Linux, install `archiso` and `devtools`. `qemu-system-x86` and
`edk2-ovmf` are used for virtual-machine testing. Supply a tested current
`lumen-desktop` Arch package (including its source BUILD-INFO):

```sh
sudo ./distro/build-iso.sh \
  --desktop-package /absolute/path/lumen-desktop-VERSION-x86_64.pkg.tar.zst \
  --work-dir /var/tmp/lumenos-build \
  --output-dir /absolute/path/output
```

Calamares is built from the pinned upstream 3.4.3 source in an isolated Arch
compiler root. LocalSend 1.18.2 is packaged from its pinned official Linux
release. Both downloads have SHA-256 verification. Bazaar and system packages
come from Arch repositories. Each image uses fresh archiso profile/work state,
with the exact supplied desktop package registered in its pacman database.
Output contains the ISO and its SHA-256 file; compiler and image work roots are
retained for debugging. Build storage should have at least 20 GiB free, outside
a small tmpfs. Compilation is limited to four jobs.

Sources: [Archiso](https://gitlab.archlinux.org/archlinux/archiso),
[Calamares](https://calamares.io/), [Bazaar](https://apps.gnome.org/Bazaar/),
[LocalSend](https://github.com/localsend/localsend/releases/tag/v1.18.2),
[Fastfetch](https://github.com/fastfetch-cli/fastfetch/wiki/Logo-options).

Build and virtual-machine test results are recorded next to the output image.
A successful build alone does not establish that installation was tested.

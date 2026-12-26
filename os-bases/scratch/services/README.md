# The system's services (part 20)

What runs behind the desktop: the network, Bluetooth, sound, the battery, time, language, the PC's name, power modes,
drives, the firewall. `*.service` are what hearth-init starts; `user/*.service` are what the session starts as you;
`data/` their settings; `hearth-sys/` Hearth's own (Rust). Put into the system by `../parts.d/20-services.sh`, built from
`../recipes/list.d/20-services.list`, checked by `../checks.d/2*.sh`, `../tests.d/20-services.sh`
(a restart) and `../tests.d/24-services-person.sh` (a normal person uses it all in their own session).

- **Network**: NetworkManager (its own DHCP), wpa_supplicant for Wi-Fi, dnsmasq only while you make a hotspot. Saved networks:
  `/var/lib/NetworkManager` (the data partition: both system slots share it). `/etc/resolv.conf` leads to NetworkManager's.
- **hearth-sys** answers to the names Hearth's Settings, Files and Mantel ask on Debian: timedate1, locale1, hostname1,
  power-profiles-daemon's two, RealtimeKit1, and UDisks2 (below). It's also timedatectl, localectl, hostnamectl, powerprofilesctl,
  brightnessctl, udisksctl, busctl, ufw, and the parts of resolvectl and avahi-browse Hearth calls. Choices are kept in `/etc` (time zone, name, language, keyboard: the installer
  writes the same files) and `/var/lib/hearth/system`, both on the data partition.
- **Power modes**: nothing is written until somebody picks one (or a program asks for one while it runs; what was there comes back after).
  Until then the PC's own is what's shown.
- **Time**: ntp-daemon (ntpd-rs, signed time). From the USB stick hearth-sys asks for the time itself and sets only the running clock.
- **Firewall**: the kernel's nftables, on from the first start; only Hearth Link is let in, and only from the home network.
- **Drives** (`hearth-sys/src/drives.rs`, `format.rs`, `smart.rs`; opened by hearth-drives): a stick opens by itself and belongs to who's
  signed in. Hearth Disks formats (FAT32, exFAT, NTFS, ext4, Btrfs), renames, checks and erases: a stick or card without a password, an
  internal drive with one. **The drive Hearth runs from is refused by the service itself, whoever asks, root too**, worked out again right
  before each write. Health (SMART, NVMe) is read, at most every 10 minutes, and never wakes a sleeping drive.
- **Printing**: CUPS without drivers (IPP Everywhere, AirPrint). Nothing of it runs until somebody prints or looks at the printers
  (`hearth-sys wait-for` holds its socket), it ends a minute after, and it never listens to the network. `hearth-find` looks for printers.
- **.local names**: the C library asks `libnss_hearth.so.2` (`nss-hearth/`), so every program finds them. Nothing runs in between, and
  this PC announces nothing. No avahi. Hearth Link's `.hearth` names go the same way (`resolvectl dns/domain DEVICE`, as on Debian).
- **Wi-Fi at work or school**: a name and password, or a certificate (NetworkManager reads them with OpenSSL:
  `../recipes/patches/networkmanager-openssl.c`).
- **Rights**: each service gets only what it needs (`hearth-sys run USER RIGHTS -- PROGRAM`).
- **Sound over Bluetooth**: SBC, aptX (libfreeaptx), LDAC (its sending side) and LC3. Not AAC: the only good encoder's
  license (Fraunhofer's fdk-aac) isn't compatible with the GPL.
- **Not a program, taken as it comes**: Mozilla's list of certificate authorities, as curl.se packs it.
- **Left out**: thermald (the processor and firmware protect themselves; it's for a few older Intel laptops), firmware updates
  (fwupd: begun on the branch hearth/scratch-firmware), changing a partition's size, a drive's own long self-test, printers that only work by a USB cable and
  need a driver or `ipp-usb`, PostScript-only printers, sharing this PC's printer.

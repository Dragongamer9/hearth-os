# The system's services (part 20)

What runs behind the desktop: the network, Bluetooth, sound, the battery, time, language, the PC's name, power modes,
drives, the firewall. `*.service` are what hearth-init starts; `user/*.service` are what the session starts as you;
`data/` their settings; `hearth-sys/` Hearth's own (Rust). Put into the system by `../parts.d/20-services.sh`, built from
`../recipes/list.d/20-services.list`, checked by `../checks.d/20-services.sh` and `../tests.d/20-services.sh`.

- **Network**: NetworkManager (its own DHCP), wpa_supplicant for Wi-Fi, dnsmasq only while you make a hotspot. Saved networks:
  `/var/lib/NetworkManager` (the data partition: both system slots share it). `/etc/resolv.conf` leads to NetworkManager's.
- **hearth-sys** answers to the names Hearth's Settings, Files and Mantel ask on Debian: timedate1, locale1, hostname1,
  power-profiles-daemon's two, RealtimeKit1, and the part of UDisks2 that opens, closes and ejects drives and disc images
  (erasing and formatting are refused: not made yet). It's also timedatectl, localectl, hostnamectl, powerprofilesctl, brightnessctl,
  udisksctl, busctl and ufw. Choices are kept in `/etc` (time zone, name, language, keyboard: the installer
  writes the same files) and `/var/lib/hearth/system`, both on the data partition.
- **Firewall**: the kernel's nftables, on from the first start; only Hearth Link is let in, and only from the home network.
- **Rights**: each service gets only what it needs (`hearth-sys run USER RIGHTS -- PROGRAM`).
- **Sound over Bluetooth**: SBC, aptX (libfreeaptx), LDAC (its sending side) and LC3. Not AAC: the only good encoder's
  license (Fraunhofer's fdk-aac) isn't compatible with the GPL.
- **Not a program, taken as it comes**: Mozilla's list of certificate authorities, as curl.se packs it.
- **Left out**: thermald (the processor and firmware protect themselves; it's for a few older Intel laptops), printing (CUPS)
  and firmware updates (fwupd): each a Hearth Store part later.

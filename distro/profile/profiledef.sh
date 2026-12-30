#!/bin/bash
iso_name="lumenos"
iso_label="LUMENOS_$(date +%Y%m)"
iso_publisher="lumenOS"
iso_application="lumenOS live image"
iso_version="$(date +%Y.%m.%d)"
install_dir="arch"
buildmodes=('iso')
bootmodes=('bios.syslinux' 'uefi.systemd-boot')
arch="x86_64"
pacman_conf="pacman.conf"
airootfs_image_type="squashfs"
file_permissions=(
  ["/etc/sudoers.d/10-wheel"]="0:0:440"
  ["/etc/shadow"]="0:0:400"
  ["/root"]="0:0:750"
  ["/root/customize_airootfs.sh"]="0:0:755"
  ["/usr/bin/"]="0:0:755"
  ["/usr/lib/lumenos/"]="0:0:755"
  ["/etc/sudoers.d/lumenos-live"]="0:0:440"
)

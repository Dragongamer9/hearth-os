#!/usr/bin/env bash
# A drive as Hearth OS on Debian's installer makes it (os/live/src/hearth-install), small and without Debian in it: the same partitions,
# folders and account files, GRUB, and in Debian's place a few lines of shell that open its folders, compare every file with what
# it was, and run a test's steps. With a person (sam), settings, a Flatpak app, a Steam library with a pretend game, networks, printers and
# Bluetooth.   [SERVER=FOLDER] debian-disk.sh OUT IMG [SIZE]        needs OUT/bzImage and the hearth-move of this build
set -euo pipefail
out="$1"; img="$2"; size="${3:-64G}"; d="$(mktemp -d)"; loop=""
end() { mountpoint -q "$d/m" && sudo umount "$d/m"; mountpoint -q "$d/b" && sudo umount "$d/b"; [ -z "$loop" ] || sudo losetup -d "$loop"; sudo rm -rf "$d"; }; trap end EXIT
rm -f "$img"; truncate -s "$size" "$img"
# NAMES=fedora: the partitions as the first Hearth OS's installer (Fedora's) left them, without Hearth's names.
efi='name="EFI System"'; boot=', name="boot"'; hearth=', name="hearth"'; [ "${NAMES:-}" != fedora ] || { efi='name="EFI System Partition"'; boot=''; hearth=''; }
sfdisk -q "$img" <<P
label: gpt
size=600MiB, type=C12A7328-F81F-11D2-BA4B-00A0C93EC93B, $efi
size=2GiB, type=BC13C2FF-59E6-4262-A352-B275FD6F7172$boot
type=4F68BCE3-E8CD-4DB1-96E7-FBCAF984B709$hearth
P
loop="$(sudo losetup -fP --show "$img")"; mkdir -p "$d"/{m,b,i/bin}
sudo mkfs.vfat -F 32 -n EFI "${loop}p1" >/dev/null; sudo mkfs.ext4 -q -L boot "${loop}p2"; sudo mkfs.btrfs -q -L "$([ "${NAMES:-}" = fedora ] && echo fedora || echo hearth)" "${loop}p3"
# ---- the system and /var in `root`, the people in `home`
sudo mount "${loop}p3" "$d/m"; for s in root home; do sudo btrfs -q subvolume create "$d/m/$s"; done
cat > "$d/fill.sh" <<'S'
set -e; umask 022; cd "$1"; o=root/ostree/deploy/default; new=$o/deploy/bbbb.0; old=$o/deploy/aaaa.0
for v in $old $new; do mkdir -p $v/etc/{nimbus,default,cups/ppd,NetworkManager/system-connections} $v/usr/lib $v/usr/share/nimbus; printf 'PRETTY_NAME="Hearth OS (Debian)"\n' > $v/usr/lib/os-release; done
for s in aaaa bbbb; do mkdir -p root/ostree/boot.1/default/$s; ln -s "../../../deploy/default/deploy/$s.0" root/ostree/boot.1/default/$s/0; done
e=$new/etc
printf 'root:x:0:0:root:/root:/bin/bash\ndaemon:x:1:1::/usr/sbin:/usr/sbin/nologin\nsam:x:1000:1000:Sam Smith:/var/home/sam:/bin/bash\n' > $e/passwd
printf 'root:!:20000::::::\nsam:%s:20000:0:99999:7:::\n' "$2" > $e/shadow; chmod 0 $e/shadow
printf 'root:x:0:\nwheel:x:10:sam\nsam:x:1000:\n' > $e/group; printf 'sam:600000:65536\n' > $e/subuid; cp $e/subuid $e/subgid
printf 'nobody-here:x:1000:1000::/var/home/nobody-here:/bin/bash\n' > $old/etc/passwd
echo sams-tower > $e/hostname; ln -s ../usr/share/zoneinfo/Europe/Berlin $e/localtime; touch $e/nimbus/no-autologin
printf 'XKBMODEL="pc105"\nXKBLAYOUT="de"\nXKBVARIANT=""\nXKBOPTIONS=""\n' > $e/default/keyboard
printf '[connection]\nid=Home\nuuid=0d7ae2de-3d2e-4f8d-9a8c-1f1f1f1f1f1f\ntype=wifi\n\n[wifi]\nssid=Home\n\n[wifi-security]\nkey-mgmt=wpa-psk\npsk=not a real one\n\n[ipv4]\nmethod=auto\n' > $e/NetworkManager/system-connections/Home.nmconnection; chmod 600 $e/NetworkManager/system-connections/*
printf '<DefaultPrinter Office>\nUUID urn:uuid:1\nInfo Office\nDeviceURI ipp://192.0.2.9/ipp/print\nState Idle\nAccepting Yes\n</DefaultPrinter>\n' > $e/cups/printers.conf; chmod 600 $e/cups/printers.conf
v=$o/var; mkdir -p "$v/lib/bluetooth/AA:BB:CC:DD:EE:FF/11:22:33:44:55:66" $v/lib/flatpak/{repo/objects/ab,app/org.example.App/current/files} $v/swap
printf '[General]\nName=Headphones\n\n[LinkKey]\nKey=00112233445566778899AABBCCDDEEFF\nType=4\n' > "$v/lib/bluetooth/AA:BB:CC:DD:EE:FF/11:22:33:44:55:66/info"; chmod -R go= $v/lib/bluetooth
printf '[core]\nrepo_version=1\nmode=bare-user-only\n' > $v/lib/flatpak/repo/config; head -c 3000000 /dev/urandom > $v/lib/flatpak/repo/objects/ab/cd.file; ln $v/lib/flatpak/repo/objects/ab/cd.file $v/lib/flatpak/app/org.example.App/current/files/app
setfattr -n user.ostreemeta -v kept $v/lib/flatpak/repo/objects/ab/cd.file
truncate -s 64M $v/swap/swapfile
h=home/sam; g="$h/.steam/debian-installation/steamapps"; mkdir -p $h/{Documents,Pictures,.config/nimbus,.config/hearth,.local/share/{nimbus,keyrings,hearth/parts/mantel},.var/app/org.example.App} "$g/common/Pretend Game"
echo 'Dear Mom' > $h/Documents/letter; echo '{"look": "glass", "mode": "dark"}' > $h/.local/share/nimbus/desktop.json; echo '{"of": "debian"}' > $h/.local/share/hearth/parts/mantel/part.json
# (two of the Hearth Store's apps: one this Hearth has too, one it can't have; and a plugin of Decky's)
for a in hearth-text hearth-pretend; do p=$h/.local/share/hearth/parts/$a; mkdir -p $p/9/share/applications; echo '{"version": "9", "path": "'$a'"}' > $p/part.json; echo x > $p/9/$a; echo "Name=Pretend App" > $p/9/share/applications/$a.desktop; done
mkdir -p $h/homebrew/plugins/pretend; echo '{}' > $h/homebrew/plugins/pretend/plugin.json
echo '{"keep": 1}' > $h/.config/nimbus/settings.json; ln -s /var/home/sam/Documents $h/Papers
printf '"AppState"\n{\n\t"appid"\t"12345"\n\t"name"\t"Pretend Game"\n\t"installdir"\t"Pretend Game"\n}\n' > "$g/appmanifest_12345.acf"
printf '"libraryfolders"\n{\n\t"0"\n\t{\n\t\t"path"\t"/var/home/sam/.steam/debian-installation"\n\t}\n}\n' > "$g/libraryfolders.vdf"
# (as Debian's steam-installer leaves it: its own place, the two links, and a menu entry that starts /usr/games/steam)
ln -s /var/home/sam/.steam/debian-installation $h/.steam/steam; ln -s /var/home/sam/.steam/debian-installation $h/.steam/root; mkdir -p $h/.steam/debian-installation/deb-installer $h/.local/share/applications
printf '#!/bin/sh\necho "pretend Steam $*"\n' > $h/.steam/debian-installation/steam.sh; chmod 755 $h/.steam/debian-installation/steam.sh
printf '[Desktop Entry]\nType=Application\nName=Steam\nExec=/usr/games/steam %%U\nIcon=steam\n' > $h/.steam/debian-installation/deb-installer/steam.desktop; ln -s /var/home/sam/.steam/debian-installation/deb-installer/steam.desktop $h/.local/share/applications/steam.desktop
head -c 300000000 /dev/urandom > "$g/common/Pretend Game/data"; for i in $(seq 400); do head -c 20000 /dev/urandom > $h/Pictures/$i.jpg; done
chown -R 1000:1000 $h; chmod 700 $h
S
hash="$(openssl passwd -6 -salt pretend 'correct horse')"
sudo bash "$d/fill.sh" "$d/m" "$hash"
# PLAIN_SERVER=1: only what's in FOLDER, without the pretend apps and settings made here. OWNED=FOLDER: that one in /var/lib is sam's.
# SERVER=FOLDER: it's a home server too. FOLDER is laid over Debian's system and /var (etc/..., var/lib/...), its passwd and the like added to the ones there.
if [ -n "${SERVER:-}" ]; then sudo bash -c "set -e; cd '$d/m/root/ostree/deploy/default'; e=deploy/bbbb.0/etc; for f in passwd group shadow; do cat '$SERVER'/add/\$f >> \$e/\$f; done
  cp -a '$SERVER'/etc/. \$e/; cp -a '$SERVER'/var/. var/; chown -R 0:0 \$e/samba \$e/hearth var/lib; mkdir -p '$d/m/home/sam/Films'; echo 'a film' > '$d/m/home/sam/Films/film'
  if [ -z '${PLAIN_SERVER:-}' ]; then
  v='$d/m/home/sam/Server apps/Vaultwarden/data'; mkdir -p \"\$v\" '$d/m/home/sam/.local/share/hearth/nextcloud'; chmod 700 '$d/m/home/sam/.local/share/hearth/nextcloud'; echo 'the vault' > \"\$v/db.sqlite3\"; chmod 600 \"\$v/db.sqlite3\"
  echo '{\"shares\": [{\"id\": \"aabbccddeeff\", \"name\": \"Films\", \"path\": \"/var/home/sam/Films\", \"on\": true, \"write\": true, \"reach\": \"home\", \"recycle\": true, \"snapshots\": false, \"users\": [\"sam\"], \"people\": {\"tv\": \"read\"}}, {\"id\": \"aabbccddee00\", \"name\": \"Never\", \"path\": \"/var/home/sam/Pictures\", \"on\": true, \"write\": false, \"reach\": \"home\", \"users\": [\"sam\"]}, {\"id\": \"aabbccddee01\", \"name\": \"Media\", \"path\": \"/var/mnt/Big/Media\", \"on\": true, \"write\": false, \"reach\": \"home\", \"users\": [\"sam\"]}], \"people\": [{\"name\": \"tv\"}], \"backups\": [{\"id\": \"b1b2b3b4b5b6\", \"name\": \"Mine\", \"shares\": [\"aabbccddeeff\"], \"on\": false, \"target\": {\"kind\": \"drive\", \"path\": \"/var/mnt/Big/Backups\"}}]}' > '$d/m/home/sam/.config/nimbus/home-server.json'; chown 1000:1000 '$d/m/home/sam/.config/nimbus/home-server.json'
  mkdir -p '$d/m/home/sam/.local/state/nimbus/oss-server'; touch '$d/m/home/sam/.local/state/nimbus/oss-server/vaultwarden.ready'; chown -R 1000:1000 '$d/m/home/sam/.local/state'
  t='$d/m/home/sam/.config/systemd/user/timers.target.wants'; mkdir -p \"\$t\"; ln -s /usr/lib/systemd/user/hearth-vaultwarden.timer \"\$t/\"; chown -Rh 1000:1000 '$d/m/home/sam/.config/systemd'
  chown -R 1000:1000 '$d/m/home/sam/Films' '$d/m/home/sam/Server apps' '$d/m/home/sam/.local/share/hearth/nextcloud'; chown 600032:600032 \"\$v/db.sqlite3\"
  else chown -R 1000:1000 '$d/m/home/sam/Films'; fi
  [ -z '${OWNED:-}' ] || chown -R 1000:1000 'var/lib/${OWNED:-}'
  [ ! -d '$SERVER/home' ] || cp -a '$SERVER'/home/. '$d/m/home/sam/'"; fi
# ... and some of it at the drive's end, where room is made: big files with the ones before them taken out again
sudo bash -c "cd '$d/m/home/sam'; for i in \$(seq 6); do fallocate -l 7G filler-\$i 2>/dev/null || break; done; sync; head -c 200000000 /dev/urandom > Pictures/far-away; chown 1000:1000 Pictures/far-away; sync; rm -f filler-*; sync"
sudo umount "$d/m"
# ---- what starts instead of Debian
cp "$(command -v busybox)" "$d/i/bin/busybox"; cp "$out/root/bin/hearth-move" "$d/i/bin/hearth-move"
cat > "$d/i/init" <<'S'
#!/bin/busybox sh
/bin/busybox mkdir -p /proc /sys /dev /run /m /b /t /h /tmp; /bin/busybox --install -s /bin; export PATH=/bin
mount -t proc proc /proc; mount -t sysfs sys /sys; mount -t devtmpfs dev /dev; mount -t tmpfs run /run; mount -t efivarfs efivarfs /sys/firmware/efi/efivars
say() { echo "[debian] $*"; }
bad() { say "DEBIAN-FAILED: $*"; sleep 1; poweroff -f; }
p=/dev/vda3; [ -b $p ] || bad "its partition isn't there"
mount -t btrfs -o subvol=root "$p" /m && mkdir -p /h && mount -t btrfs -o subvol=home "$p" /h || bad "its partition doesn't open"
mount -t ext4 /dev/vda2 /b || bad "its kernels' partition doesn't open"
say "LIST $(hearth-move list)"
[ -s /b/files ] || { (cd / && find m h -type f -exec sha256sum {} + ) > /b/files; sync; say "wrote down $(wc -l < /b/files) files"; }
(cd / && sha256sum -c /b/files 2>&1 | grep -v ': OK$') > /run/wrong
# Somebody used the desktop in the new Hearth: its settings file is the one both use, and it's fine when all that was in it still is (vm-move.sh's
# debian_starts takes that only from a test in which somebody did).
d=/h/sam/.local/share/nimbus/desktop.json; if grep -q 'nimbus/desktop.json: FAILED' /run/wrong && grep -q '"look": *"glass"' $d && grep -q '"mode": *"dark"' $d; then say "DESKTOP-SETTINGS-WRITTEN: $(tr -d '\n' < $d | cut -c1-300)"; sed -i '/nimbus\/desktop.json: FAILED/d; /WARNING: 1 of .* did NOT match/d' /run/wrong; fi
# ... and the servers' own services, which Hearth's helper writes anew for whichever system turns one on: with the path that Debian's has too.
u=/h/sam/.config/systemd/user; for f in 'hearth-app@.service' 'hearth-app@.timer'; do if grep -qF "systemd/user/$f: FAILED" /run/wrong && ! grep -h ^Exec "$u/$f" | grep -qv '/usr/share/nimbus/desktop/shell/hearth-server-apps '; then say "DESKTOP-SETTINGS-WRITTEN: $f"; grep -vF "systemd/user/$f: FAILED" /run/wrong | grep -v 'WARNING: 1 of .* did NOT match' > /run/w2; mv /run/w2 /run/wrong; fi; done
[ "$(grep -c FAILED /run/wrong)" = 0 ] && : > /run/wrong
[ -s /run/wrong ] && { cat /run/wrong; bad "files aren't what they were"; }
say "DEBIAN-STARTED: $(wc -l < /b/files) files are what they were"; df -k /h | tail -1
[ -b /dev/vdb ] && mount -t ext4 -o ro /dev/vdb /t 2>/dev/null && [ -f /t/run.sh ] && { sh /t/run.sh || bad "the steps"; say DEBIAN-STEPS-DONE; }
umount /t /b /h /m 2>/dev/null; sync; poweroff -f
S
chmod +x "$d/i/init"; (cd "$d/i" && find . | cpio -o -H newc --quiet | gzip -1) > "$d/initrd"
sudo mount "${loop}p2" "$d/b"; sudo cp "$out/bzImage" "$d/b/vmlinuz"; sudo cp "$d/initrd" "$d/b/initrd"; sudo mkdir -p "$d/b/loader.1/entries"; sudo ln -s loader.1 "$d/b/loader"
for v in '1 aaaa' '2 bbbb'; do printf 'title Hearth OS (ostree:%s)\nversion %s\noptions root=UUID=x rw ostree=/ostree/boot.1/default/%s/0 quiet\nlinux /vmlinuz\n' "${v% *}" "${v% *}" "${v#* }" | sudo tee "$d/b/loader/entries/ostree-${v% *}.conf" >/dev/null; done
sudo umount "$d/b"
printf 'search --no-floppy --label boot --set=root\nlinux /vmlinuz console=ttyS0 quiet panic=3\ninitrd /initrd\nboot\n' > "$d/grub.cfg"
grub-mkstandalone -O x86_64-efi -o "$d/grub.efi" --modules="part_gpt ext2 search search_label linux normal" "boot/grub/grub.cfg=$d/grub.cfg"
sudo mount "${loop}p1" "$d/b"; sudo mkdir -p "$d/b/EFI/BOOT" "$d/b/EFI/debian"; sudo cp "$d/grub.efi" "$d/b/EFI/BOOT/BOOTX64.EFI"; sudo cp "$d/grub.efi" "$d/b/EFI/debian/shimx64.efi"; sudo umount "$d/b"
echo "a drive like Hearth OS on Debian's: $(du -m "$img" | cut -f1) MB used of $size"

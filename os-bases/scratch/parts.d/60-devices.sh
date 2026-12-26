# Real PCs (devices/): udev and its rules, the disks' tools, drivers' settings, the kernel's settings, sleep. Sourced by
# build.sh with $root (the system's folder), $sys (the C groundwork), $out, $here.
rel_static="$out/target/x86_64-unknown-linux-musl/release"
install -m755 "$rel_static/hearth-sleep" "$rel_static/hearth-devicecheck" "$rel_static/hearth-graphics" "$root/bin/"
strip="$out/toolchain/bin/x86_64-hearth-linux-gnu-strip"
[ -e "$root/usr/bin" ] || ln -sfn ../bin "$root/usr/bin"
# udev: the program, its helpers, its rules, Hearth's, and the hardware database made into the one file it reads.
[ -x "$sys/usr/bin/udevadm" ] || { echo "error: udev isn't in the C groundwork"; exit 1; }
install -m755 "$sys/usr/bin/udevadm" "$root/bin/udevadm"; "$strip" "$root/bin/udevadm"
ln -sfn udevadm "$root/bin/udevd"
mkdir -p "$root/usr/lib/udev/rules.d" "$root/etc/udev/rules.d" "$root/etc/udev/hwdb.d" "$root/run/udev"
cp -a "$sys/usr/lib/udev/." "$root/usr/lib/udev/"
cp "$sys/etc/udev/udev.conf" "$root/etc/udev/"
# Hearth's udev doesn't load drivers itself (hearth-devices does): a rule that names one asks for it the way the kernel does. libfprint's for
# fingerprint readers on the SPI bus was the first: udev passed over that line, and the reader never got its driver.
sed -i -E 's#RUN\{builtin\}\+="kmod load ([^"]+)"#RUN+="/sbin/modprobe \1"#g' "$root"/usr/lib/udev/rules.d/*.rules
# Network cards by where they are (enp3s0, wlp2s0), as on the Debian edition: udev reads its rule for that here.
install -Dm644 "$sys/usr/lib/udev/network/99-default.link" "$root/usr/lib/systemd/network/99-default.link"
for f in "$root"/usr/lib/udev/*; do [ -f "$f" ] && "$strip" "$f" 2>/dev/null || true; done
cp "$here"/devices/udev/*.rules "$root/usr/lib/udev/rules.d/"
# The same rules Hearth's Debian edition has for handhelds, buttons, brightness and motion sensors.
for r in os/system_files/usr/lib/udev/rules.d/{70-hearth-backlight,70-hearth-g15} os-bases/peppermint/system_files/usr/lib/udev/rules.d/{50-hearth-handheld-wakeup,71-hearth-motion}; do
  cp "$here/../../$r.rules" "$root/usr/lib/udev/rules.d/"
done
# What gives the rights obeys the mark 72-hearth-only-pads.rules leaves on keyboards and mice (it says why).
sed -i -E 's/^TAG=="uaccess", ENV\{MAJOR\}!="", /&ENV{HEARTH_NOBODYS}!="1", /' "$root/usr/lib/udev/rules.d/73-seat-late.rules"
# Never tagged in the first place, too (72-hearth-only-pads.rules says why): the G15's ordinary keys, and a keyboard or mouse that
# says it's a controller as well.
sed -i '/ATTRS{idProduct}=="c221|c226"/d; /Logitech Gaming Keyboard Gaming Keys/d' "$root/usr/lib/udev/rules.d/70-hearth-g15.rules"
sed -i -E 's/(ENV\{ID_INPUT_JOYSTICK\}=="\?\*",)( *TAG\+="uaccess")/\1 ENV{ID_INPUT_KEYBOARD}!="?*", ENV{ID_INPUT_MOUSE}!="?*",\2/' "$root/usr/lib/udev/rules.d/70-uaccess.rules"
grep -q 'ID_INPUT_KEYBOARD' "$root/usr/lib/udev/rules.d/70-uaccess.rules" || { echo "error: udev's rule for controllers changed"; exit 1; }
"$sys/usr/lib/ld-linux-x86-64.so.2" --library-path "$sys/usr/lib" "$sys/usr/bin/systemd-hwdb" --usr --root="$root" update
[ -s "$root/usr/lib/udev/hwdb.bin" ] || { echo "error: the hardware database wasn't made"; exit 1; }
rm -rf "$root/usr/lib/udev/hwdb.d"; mkdir -p "$root/usr/lib/udev/hwdb.d"
# (udev's own way, or logind's program for it, elogind's 73-seat-late: whichever was put in last)
grep -qs 'uaccess' "$root/usr/lib/udev/rules.d/70-uaccess.rules" && {
  grep -rqs 'RUN{builtin}+="uaccess"' "$root/usr/lib/udev/rules.d/" || {
    x="$(grep -rhos '[^"]*elogind-uaccess-command' "$root/usr/lib/udev/rules.d/" | head -1)"; [ -n "$x" ] && [ -x "$root$x" ]; }; } \
  || { echo "error: udev has no rules that hand devices to whoever is signed in (70-uaccess, 73-seat-late): $(grep -rhs uaccess-command "$root/usr/lib/udev/rules.d/") $(ls "$root/usr/lib/elogind")"; exit 1; }
cp -a "$sys"/usr/lib/lib{udev,cap,acl,attr,blkid,mount,uuid,fdisk,smartcols,crypt}.so* "$root/usr/lib/"
# The disks' tools (services puts some in too: the same files).
for b in blkid blkdiscard blockdev chrt dmesg fallocate findmnt flock fsck fsfreeze fstrim hwclock ionice lsblk lscpu losetup mkswap mount mountpoint nsenter partx prlimit renice rfkill rtcwake setsid sfdisk swapoff swapon taskset umount unshare wipefs; do
  [ -x "$sys/usr/bin/$b" ] && { install -m755 "$sys/usr/bin/$b" "$root/bin/$b"; "$strip" "$root/bin/$b"; }
done
# Groups udev gives devices to (Debian's numbers), and the person in the ones a desktop needs.
group() { # name number members
  grep -q "^$1:" "$root/etc/group" || printf '%s:x:%s:%s\n' "$1" "$2" "$3" >> "$root/etc/group"
}
group tty 5 ''; group disk 6 ''; group lp 7 hearth; group kmem 15 ''; group dialout 20 hearth; group cdrom 24 hearth; group tape 26 ''; group render 105 hearth; group kvm 106 hearth
# Drivers' settings, as on Hearth's Debian edition; the kernel's settings.
mkdir -p "$root/usr/lib/modprobe.d" "$root/etc/modprobe.d" "$root/usr/lib/sysctl.d" "$root/etc/sysctl.d" "$root/usr/lib/hearth"
cp "$here"/../../os/system_files/usr/lib/modprobe.d/*.conf "$root/usr/lib/modprobe.d/"
cp "$here/devices/sysctl.conf" "$root/usr/lib/sysctl.d/50-hearth.conf"
cp "$here/../peppermint/system_files/usr/lib/sysctl.d/60-hearth-games.conf" "$root/usr/lib/sysctl.d/"
install -m755 "$here/devices/zram-start" "$root/usr/lib/hearth/zram-start"
install -m755 "$here/devices/raw-types-keyboard" "$root/usr/lib/hearth/raw-types-keyboard"
# Around every sleep, run by the session's logind.
mkdir -p "$root/usr/lib/elogind/system-sleep"
printf '#!/bin/sh\n# What Hearth does before and after every sleep (hearth-sleep).\nexec /bin/hearth-sleep "$@"\n' > "$root/usr/lib/elogind/system-sleep/hearth"
chmod 755 "$root/usr/lib/elogind/system-sleep/hearth"
# Folders that lead to the data partition while it runs (state.rs).
mkdir -p "$root"/var/{log,cache,spool,tmp} "$root/opt" "$root/usr/local" "$root/root"
echo "::notice title=Devices::udev $("$sys/usr/lib/ld-linux-x86-64.so.2" --library-path "$sys/usr/lib" "$sys/usr/bin/udevadm" --version), $(ls "$root/usr/lib/udev/rules.d" | wc -l) rules, hardware database $(du -h "$root/usr/lib/udev/hwdb.bin" | cut -f1), drivers $(du -sh "$root/lib/modules" | cut -f1), firmware $(du -sh "$root/lib/firmware" | cut -f1), kernel $(du -h "$out/bzImage" | cut -f1)"

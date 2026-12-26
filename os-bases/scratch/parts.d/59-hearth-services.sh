# Hearth's own services and timers, the ones Hearth OS on Debian has (parity/services.list): without them a switch in Settings turned on
# something that wasn't there, and what a restart should bring back (your memory settings) didn't come back. Sourced by build.sh.
python3 -B "$here/parity/units.py" put "$root"
mkdir -p "$root/etc/xdg/autostart" "$root/usr/share/hearth/checks"
cp "$here/../../os/system_files/etc/xdg/autostart/hearth-g15.desktop" "$root/etc/xdg/autostart/"
# Once a week an SSD is told which space is free (Settings and Task Manager › Drives name it by this name).
cp "$here"/parity/fstrim.{service,timer} "$root/usr/lib/systemd/system/"
mkdir -p "$root/usr/lib/systemd/system/timers.target.wants"; ln -sfn ../fstrim.timer "$root/usr/lib/systemd/system/timers.target.wants/fstrim.timer"
install -m755 "$here/parity/test/services_check.py" "$root/usr/share/hearth/checks/services_check.py"; cp "$here/parity/services.list" "$root/usr/share/hearth/checks/"

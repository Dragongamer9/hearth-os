#!/usr/bin/env bash
# The whole move with the Hearth OS on Debian people have (its released image, put on by its own installer engine), not a stand-in: a person with
# a password, settings, a saved password, an app from a Flatpak repository, a Wi-Fi network and a Steam library; this Hearth beside it; there
# and back three times, everything compared each time; and Debian as it was at the end.   real-debian.sh OUT IMAGE
. "$(dirname "$0")/vm.sh"; . "$(dirname "$0")/vm-move.sh"; . "$(dirname "$0")/real-setup.sh"
# ---- the move
move_steps
steps real-new "$here/install/as.py" "$w/theirs.sh" "$here/install/test/signin.py" < <(cat <<'S'
. /run/test/theirs.sh; hearth-move status; [ "$(cat /proc/sys/kernel/hostname)" = sams-tower ] && [ "$(readlink /etc/localtime)" = ../usr/share/zoneinfo/Europe/Berlin ] || { echo "NOT RIGHT: its name or time zone"; exit 1; }
python3 /run/test/signin.py sam 'correct horse' | grep -q '^LET-IN' || { echo "NOT RIGHT: the password"; exit 1; }
grep -rq 'ssid=Home' /etc/NetworkManager/system-connections || { echo "NOT RIGHT: the network"; exit 1; }
for _ in $(seq 60); do [ -S /run/dbus/system_bus_socket ] && break; sleep 0.5; done
all_there /home/sam
S
)
for n in 1 2 3; do
  from_stick "real-move$n" "$pc" run "$v" || fail "the move ($n)"; has "real-move$n" MOVED
  start_it "real-new$n" "$pc" real-new "$v" || fail "this Hearth beside the real Debian ($n)"; has "real-new$n" ALL-OF-SAMS-THERE
  deb "real-deb$n"                                             # nobody said "keep"
  from_stick "real-undo$n" "$pc" undo "$v" || fail "undoing ($n)"; has "real-undo$n" UNDONE
  sfdisk -d "$pc" | grep -v '^device' | sed "s#$pc##" | diff "$w/table.before" - || fail "the partitions aren't what they were ($n)"
  deb "real-end$n"
done
rm -f "$pc" "$w/stick.img" "${w:?}"/*.steps
echo "beside the released Hearth OS on Debian and back three times: Sam's files, settings, saved password, sign-in password, network and Flatpak app the same in both, each time; Debian started by itself after each step and has its whole drive back"

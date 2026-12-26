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
all_there /home/sam || exit 1
# a newer version of the app is there to get: it waits until somebody has chosen
app() { python3 /run/test/as.py sam 'correct horse' flatpak run fun.hearthos.Test 2>&1; }
echo "held: $(flatpak mask --system | tr '\n' ' '); offered: $(flatpak remote-ls --updates --system --columns=application 2>&1 | tr '\n' ' ')"
flatpak update --system -y --noninteractive 2>&1 | tail -2; case "$(app)" in *THE-APP-RUNS*) echo THE-APP-WAITS ;; *) echo "NOT RIGHT: the app was updated"; exit 1 ;; esac
[ -e /run/test/choose ] || exit 0
hearth-move keep && hearth-move status | jq -c . && flatpak update --system -y --noninteractive 2>&1 | tail -2; case "$(app)" in *THE-NEWER-APP*) echo THE-APP-UPDATES-ONCE-CHOSEN ;; *) echo "NOT RIGHT: it still waits: $(app)"; exit 1 ;; esac
hearth-move back && hearth-move status | jq -e '.first | not'
S
)
printf '#!/bin/sh\necho "THE-NEWER-APP"\n' > "$ap/files/bin/hello"; cp -r "$rp" "$w/newer"; flatpak build-export -s newer "$w/newer" "$ap" stable >/dev/null
cp -r "$w/newer" "$w/real-new.d/flatpak-repo"; cp -r "$w/real-new.d" "$w/real-choose.d"; touch "$w/real-choose.d/choose"; pack real-new; pack real-choose
for n in 1 2 3; do
  from_stick "real-move$n" "$pc" run "$v" || fail "the move ($n)"; has "real-move$n" MOVED
  s=real-new; [ $n != 3 ] || s=real-choose
  start_it "real-new$n" "$pc" $s "$v" || fail "this Hearth beside the real Debian ($n)"; has "real-new$n" ALL-OF-SAMS-THERE; has "real-new$n" THE-APP-WAITS; [ $n != 3 ] || has "real-new$n" THE-APP-UPDATES-ONCE-CHOSEN
  deb "real-deb$n"                                             # nobody said "keep"
  from_stick "real-undo$n" "$pc" undo "$v" || fail "undoing ($n)"; has "real-undo$n" UNDONE
  sfdisk -d "$pc" | grep -v '^device' | sed "s#$pc##" | diff "$w/table.before" - || fail "the partitions aren't what they were ($n)"
  deb "real-end$n"
done
rm -f "$pc" "$w/stick.img" "${w:?}"/*.steps
echo "beside the released Hearth OS on Debian and back three times: Sam's files, settings, saved password, sign-in password, network and Flatpak app the same in both, each time; Debian started by itself after each step and has its whole drive back"

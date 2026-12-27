# The real Hearth Cooler Screen with a real user systemd (screens-vm.yml, from test.sh): turned on as its switch does it,
# then a crash of each part, sleep, a hot-plug, turned off, and the two ways it can fail.
echo "== the real app"
APP=/ci/hearth-cooler-screen-app; ST=$R/hearth/cooler-screen.json; FAILED=~/.local/state/hearth/cooler-lent-failed
pkill -9 -f hearth-cooler-kms; rm -rf $R/hearth ~/.config/nimbus/cooler-screen.json "$FAILED"; mkdir -p $R/hearth
printf /repo/hosts/linux/desktop/shell > $R/hearth-mantel-shell
mkdir -p /run/systemd/system; mountpoint -q /sys/fs/cgroup || mount -t cgroup2 cgroup2 /sys/fs/cgroup
unset WAYLAND_DISPLAY DISPLAY
/usr/lib/systemd/systemd --user > /tmp/user-systemd.log 2>&1 &
for i in $(seq 20); do systemctl --user show -p Version > /dev/null 2>&1 && break; sleep 0.5; done
systemctl --user show -p Version > /dev/null 2>&1 && ok "a user systemd runs" || bad "no user systemd: $(tail -3 /tmp/user-systemd.log | tr '\n' '|')"
helper() { systemctl --user set-environment HEARTH_COOLER_KMS=$1; }
word() { python3 -c 'import json,sys;v=json.load(open(sys.argv[1])).get(sys.argv[2]);print("" if v is None else v)' $ST $1 2>/dev/null; }
pid() { systemctl --user show -p MainPID --value $1; }
upto() { local n=$1; shift; for i in $(seq $((n*2))); do eval "$@" && return 0; sleep 0.5; done; return 1; }      # upto SECONDS TEST
lent() { [ "$(head -1 $F.leased 2>/dev/null)" = $LCD ] && [ "$(word lent)" = True ]; }
shows() {   # the service's word is fresh and has no error
  is "$1: what the app says" "lent=$(word lent) error=$(word error) fresh=$([ $(( $(date +%s) - $(stat -c %Y $ST) )) -le 4 ] && echo yes)" "lent=True error= fresh=yes"; one "$1"; }

printf '#!/bin/sh\n[ "$1" = --version ] && exec /ci/hearth-cooler-kms --version\nexit 4\n' > /ci/refuses
printf '#!/bin/sh\n[ "$1" = --version ] && exec /ci/hearth-cooler-kms --version\nexec /ci/hearth-cooler-kms --cant-draw "$@"\n' > /ci/cant; chmod 755 /ci/refuses /ci/cant

saved; start || return 0; python3 /repo/hosts/linux/desktop/shell/hearth-screens restore > /dev/null 2>&1
echo "-- the lease refused"
helper /ci/refuses; $APP --on; echo "turned on: $?"; upto 15 '[ -n "$(word apart)" ]'
is "refused: the reason" "$(word apart)" "the desktop or the graphics driver doesn't lend it"
case "$(now $LCD)" in 640x480*) ok "refused: the old way, apart ($(now $LCD))" ;; *) bad "refused: $(now $LCD)" ;; esac
sleep 2; echo "SHOT app-refused"; sleep 3
$APP --off; is "refused, then off" "$(now $LCD)" off
echo "-- borrowed"
helper /ci/hearth-cooler-kms; $APP --on; upto 20 lent; sleep 2; shows "the app borrows it"; echo "SHOT app-lent"; sleep 3
A=$(pid hearth-cooler-screen.service); K=$(pid hearth-cooler-lent.service)
c() { awk '{print $14+$15}' /proc/$1/stat; }; a0=$(c $A); k0=$(c $K); sleep 20; echo "in 20 s, 100 ticks a second: the app $(( $(c $A) - a0 )), its helper $(( $(c $K) - k0 ))"
echo "-- the app crashes"
kill -9 $A; sleep 2; is "the app crashed: still borrowed" "$(head -1 $F.leased) $(kill -0 $K 2>/dev/null && echo runs)" "$LCD runs"; one "the app crashed"
upto 25 '[ "$(pid hearth-cooler-screen.service)" != 0 ] && [ "$(pid hearth-cooler-screen.service)" != '$A' ]'; sleep 4; shows "the app is back"; is "the same helper" "$(pid hearth-cooler-lent.service)" "$K"
echo "-- the helper crashes"
kill -9 $K; sleep 1; echo "right after: cooler $(now $LCD)"; upto 25 '[ "$(tail -1 $F.leased 2>/dev/null)" != '$K' ] && lent'; sleep 3; shows "the helper crashed and is back"
echo "-- a hot-plug"
unplug $LCD; sleep 6; echo "unplugged: $(cat $ST | cut -c1-200)"; plug $LCD; upto 30 lent; sleep 3; shows "after a hot-plug"
echo "-- sleep"
rtcwake -m mem -s 12 > /dev/null 2>&1; sleep 8; shows "after sleep"; echo "SHOT app-after-sleep"; sleep 3
echo "-- the TV goes and comes"
unplug $TV; sleep 4; plug $TV; sleep 4; shows "after the TV came back"
echo "-- a new desktop (signing out and in)"
end; sleep 6; echo "no desktop: $(cat $ST | cut -c1-200)"; saved; start; upto 30 lent; sleep 3; shows "the next desktop"
echo "-- turned off"
$APP --off; echo "off: $?"; sleep 2; is "off: the cooler's screen" "$(now $LCD)" off; is "off: the helper" "$(pid hearth-cooler-lent.service) $(ls $F.leased 2>/dev/null)" "0 "
is "off: kept off at the next sign-in" "$(python3 -c 'import json;print(json.load(open("/root/.config/nimbus/screens.json"))["outputs"]["'$LCD'"]["enabled"])')" False
is "off: the TV's settings" "$(now $TV)" "$GOOD"
echo "-- borrowed, but the card can't draw"
end; start; sh ~/.config/nimbus/display.sh 2>/dev/null; is "the next sign-in, off" "$(now $LCD)" off
helper /ci/cant; $APP --on; upto 20 '[ -e "$FAILED" ] && [ -n "$(word error)" ]'; echo "it says: $(word error)"
[ -e "$FAILED" ] && ok "can't draw: remembered" || bad "can't draw: not remembered"; echo "cooler $(now $LCD), TV $(now $TV)"; is "can't draw: the TV is as it was" "$(now $TV)" "$GOOD"
end; start; sh ~/.config/nimbus/display.sh 2>/dev/null; upto 30 '[ -n "$(word apart)" ]'; sleep 2
is "can't draw, the next sign-in: the reason" "$(word apart)" "the graphics card couldn't draw on it when it was borrowed. Look again tries once more"
case "$(now $LCD)" in 640x480*) ok "can't draw, the next sign-in: the old way ($(now $LCD))" ;; *) bad "can't draw, the next sign-in: $(now $LCD)" ;; esac
echo "SHOT app-cant-draw-next"; sleep 3
helper /ci/hearth-cooler-kms; $APP --on; upto 20 lent; sleep 3; shows "Look again, with a card that can"
$APP --off
journalctl --user --no-pager 2>/dev/null | tail -3; tail -5 /tmp/user-systemd.log | cut -c1-200
end

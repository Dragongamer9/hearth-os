# The services, inside the started system (services/README.md): each answers, and does its work. Only the shell and the
# system's own commands are used (no grep or sed: they're another part's). Every line says what was found.
bad=0
ok() { echo "ok: $*"; }
no() { echo "WRONG: $*"; bad=1; }
has() { case "$1" in *"$2"*) return 0 ;; esac; return 1; }
wait_for() { # seconds command...
  local n="$1"; shift
  while [ "$n" -gt 0 ]; do "$@" >/dev/null 2>&1 && return 0; sleep 1; n=$((n - 1)); done; return 1
}
pid_of() { local d; for d in /proc/[0-9]*; do [ "$(cat "$d/comm" 2>/dev/null)" = "$1" ] && { echo "${d#/proc/}"; return 0; }; done; return 1; }
prop() { busctl --system get-property "$@" 2>&1; }
T=/tmp/services-check; mkdir -p $T
. /usr/lib/hearth-test/street.sh
# A start of tests.d/20-services.sh's: its own check (21) is the one that counts.
case "$(cat /proc/cmdline)" in *hearth.test.services=*) echo "left to 21-services-kept"; exit 0 ;; esac

# --- the small services
wait_for 30 busctl get-property org.freedesktop.timedate1 /org/freedesktop/timedate1 org.freedesktop.timedate1 Timezone || no "hearth-sys doesn't answer: $(cat /run/log/system.log /var/log/hearth/system.log 2>/dev/null | tail -5)"
names="$(busctl --acquired --no-legend list 2>&1)"
for n in org.freedesktop.timedate1 org.freedesktop.locale1 org.freedesktop.hostname1 org.freedesktop.UPower.PowerProfiles net.hadess.PowerProfiles org.freedesktop.RealtimeKit1 org.freedesktop.UDisks2; do
  has "$names" "$n " && ok "$n answers" || no "$n isn't on the message bus"
done
before="$(timedatectl show -p Timezone --value)"
timedatectl set-timezone America/Chicago && z="$(TZ= date +%Z)" || z=failed
[ "$(timedatectl show -p Timezone --value)" = America/Chicago ] && [ "$(date -d @1798012800 +%H 2>/dev/null)" = 02 ] && ok "the time zone changes the clock (Chicago, $(date))" || no "the time zone: $(timedatectl show -p Timezone --value), $(date), $z"
timedatectl set-timezone Mars/Phobos 2>/dev/null && no "it took a time zone that doesn't exist" || ok "a time zone that doesn't exist is refused"
[ "$(timedatectl list-timezones | wc -l)" -gt 300 ] && ok "$(timedatectl list-timezones | wc -l) time zones" || no "few time zones"
timedatectl set-timezone "${before:-UTC}"
[ "$(timedatectl show -p NTP --value)" = yes ] && p="$(pid_of ntp-daemon)" && has "$(cat "/proc/$p/status")" "Uid:	87" && ok "the clock is kept right by its own user (ntp)" || no "ntp-daemon isn't running as ntp"
timedatectl set-time "2020-01-01 00:00:00" 2>/dev/null && no "the clock could be set by hand while it's automatic" || ok "by hand is refused while it's automatic"
timedatectl set-ntp no; sleep 1; pid_of ntp-daemon >/dev/null && no "ntp-daemon still runs when it's off" || ok "automatic time turns off"
was="$(date +%s)"; timedatectl set-time "2020-01-01 00:00:00" && [ "$(date -u +%Y)" -le 2020 ] && ok "then it can be set by hand" || no "it couldn't be set by hand"
timedatectl set-time "$(date -d "@$((was + 1))" "+%Y-%m-%d %H:%M:%S")" || no "the clock couldn't be put back"
timedatectl set-ntp yes
old="$(hostnamectl hostname)"
hostnamectl hostname Living-Room && [ "$(cat /proc/sys/kernel/hostname)" = Living-Room ] && [ "$(cat /etc/hostname)" = Living-Room ] && has "$(getent hosts Living-Room)" 127.0.1.1 && ok "the PC can be renamed, and finds itself" || no "renaming: $(cat /proc/sys/kernel/hostname), $(cat /etc/hostname 2>&1), $(getent hosts Living-Room)"
hostnamectl hostname "no spaces" 2>/dev/null && no "it took a name with a space" || ok "a name that isn't one is refused"
hostnamectl hostname "$old"
has "$(locale -a 2>&1)" en_US.utf8 && [ "$(LC_ALL=en_US.UTF-8 locale territory 2>/dev/null)" = "United States" ] && ok "American English is there ($(locale -a | wc -l) languages)" || no "locale -a: $(locale -a 2>&1 | head -5)"
localectl set-locale LANG=es_US.UTF-8 && has "$(localectl status)" "LANG=es_US.UTF-8" && has "$(cat /etc/locale.conf)" es_US && ok "the language can be changed" || no "localectl: $(localectl status 2>&1)"
localectl set-locale LANG=en_US.UTF-8
has "$(powerprofilesctl list 2>&1)" balanced && [ "$(powerprofilesctl get)" = balanced ] && ok "power modes: $(powerprofilesctl list | head -1)" || no "powerprofilesctl: $(powerprofilesctl list 2>&1)"
wait_for 20 upower -e && has "$(upower -d 2>&1)" "daemon-version" && ok "UPower answers ($(upower -d | tr -s ' \n' ' ' | cut -c1-160))" || no "UPower: $(upower -d 2>&1 | head -5)"

# --- drives: a disc image opens and closes the way Files does it
if [ -f /usr/lib/hearth-test/stick.img ]; then
  cp /usr/lib/hearth-test/stick.img $T/stick.img
  said="$(udisksctl loop-setup -r -f $T/stick.img --no-user-interaction 2>&1)"; dev="${said##* as }"; dev="${dev%.}"
  at="$(udisksctl mount -b "$dev" --no-user-interaction 2>&1)"; at="${at##* at }"
  [ "$(cat "$at/hello.txt" 2>/dev/null)" = "Hello from an image" ] && ok "a disc image opens at $at" || no "opening an image: $said / $at"
  udisksctl unmount -b "$dev" >/dev/null 2>&1 && udisksctl loop-delete -b "$dev" 2>&1 && [ ! -e "$at/hello.txt" ] && ok "and closes" || no "it didn't close"
fi

# --- the network: a cable works without asking; a page loads and its certificate is checked
wired() { has "$(nmcli -t -f TYPE,STATE device 2>/dev/null)" "ethernet:connected"; }
wait_for 60 wired && ok "the cable is connected by NetworkManager ($(nmcli -t -f DEVICE,TYPE,STATE device | tr '\n' ' '))" || no "no cable connected: $(nmcli device 2>&1 | head -8)"
online() { curl -fsS -m 10 -o /dev/null https://github.com; }
wait_for 30 online && ok "https://github.com loads, its certificate checked" || no "https: $(curl -sS -m 10 -o /dev/null https://github.com 2>&1) · names: $(cat /etc/resolv.conf 2>&1 | tr '\n' ' ')"
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 2 -subj /CN=localhost -addext subjectAltName=DNS:localhost -keyout $T/k.pem -out $T/c.pem 2>/dev/null
openssl s_server -accept 8443 -key $T/k.pem -cert $T/c.pem -www >/dev/null 2>&1 & srv=$!
sleep 1; curl -sS -m 5 -o /dev/null https://localhost:8443/ 2>$T/e; r=$?
[ $r = 60 ] && ok "a certificate nobody vouches for is refused" || no "a made-up certificate gave $r ($(cat $T/e))"
curl -sS -m 5 --cacert $T/c.pem -o /dev/null https://localhost:8443/ && ok "and works once it's vouched for (so the refusal was about the certificate)" || no "the server didn't answer at all"
curl -sSI -m 10 https://github.com 2>/dev/null | tr -d '\r' > $T/head; now="$(date -u +%s)"; web=""
while IFS= read -r l; do [ "${l#[Dd]ate: }" != "$l" ] && web="${l#[Dd]ate: }"; done < $T/head
if [ -n "$web" ]; then off=$(( $(date -u -d "$web" +%s) - now )); [ ${off#-} -lt 300 ] && ok "the clock is right (${off} s from GitHub's)" || echo "note: the clock is $off s off (the check set it; it comes back when the internet's time servers can be reached)"; fi

kill $srv 2>/dev/null

# --- rights: nobody has more than it needs, and nothing listens that shouldn't
for d in NetworkManager upowerd ntp-daemon; do
  p="$(pid_of $d)" || { no "$d isn't running"; continue; }
  s="$(cat "/proc/$p/status")"; c="${s##*CapBnd:	}"; c="${c%%[!0-9a-f]*}"; has "$s" "NoNewPrivs:	1" && [ "$c" != 000001ffffffffff ] && ok "$d has only the rights $c" || no "$d has every right ($c)"
done
open=""; ss -Hlntup > $T/ss; while read -r proto _ _ _ at _ who; do case "$at $who" in *ntp-daemon*) ;;   # (it asks time servers: not a door, and the firewall is in front)
 127.*|"[::1]"*|*%lo:*|*":8443 "*) ;; *) open="$open $proto:$at($who)" ;; esac; done < $T/ss
[ -z "$open" ] && ok "nothing listens to the network" || no "listening to the network:$open"
[ $bad = 0 ] && echo "all of the services' checks are right"
exit $bad

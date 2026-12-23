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
timedatectl set-time "2020-01-01 00:00:00" && [ "$(date -u +%Y)" -le 2020 ] && ok "then it can be set by hand" || no "it couldn't be set by hand"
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
now="$(date -u +%s)"; web="$(curl -sSI -m 10 https://github.com 2>/dev/null | tr -d '\r' | while IFS= read -r l; do case "$l" in [Dd]ate:*) echo "${l#*: }" ;; esac; done | head -1)"
if [ -n "$web" ]; then off=$(( $(date -u -d "$web" +%s) - now )); [ ${off#-} -lt 300 ] && ok "the clock is right (${off} s from GitHub's)" || echo "note: the clock is $off s off (the check set it; it comes back when the internet's time servers can be reached)"; fi

# --- Wi-Fi: a pretend access point in a network of its own; joined by password, joined again by itself
wifi() {
  street_up > $T/street || { no "Wi-Fi: $(cat $T/street)"; return; }
  seen() { nmcli device wifi rescan 2>/dev/null; has "$(nmcli -t -f SSID,SECURITY device wifi list 2>/dev/null)" "Hearth Test:WPA2"; }
  wait_for 40 seen && ok "Wi-Fi: the network shows in the list ($(nmcli -t -f SSID,SIGNAL,SECURITY device wifi list | head -1))" || { no "Wi-Fi: not in the list: $(nmcli device 2>&1 | tr '\n' ' ') $(cat $T/ap.log | tail -3)"; return; }
  nmcli -w 30 device wifi connect "Hearth Test" password "wrong password" >$T/w 2>&1 && no "Wi-Fi: the wrong password joined" || ok "Wi-Fi: the wrong password is refused"
  nmcli connection delete id "Hearth Test" >/dev/null 2>&1
  nmcli -w 45 device wifi connect "Hearth Test" password "correct horse" >$T/w 2>&1 || { no "Wi-Fi: joining: $(cat $T/w)"; return; }
  ping -c 2 -W 3 -I wlan0 10.77.0.1 >/dev/null 2>&1 && ok "Wi-Fi: joined with the password, and the other side answers" || no "Wi-Fi: joined, but nothing answers"
  f="$(ls /var/lib/NetworkManager/system-connections/ 2>&1)"; has "$f" "Hearth Test" && ok "Wi-Fi: kept on the data partition ($f)" || no "Wi-Fi: not kept: $f"
  # The network services end and start again (as after a restart): it joins again by itself.
  kill "$(pid_of NetworkManager)"; for d in /proc/[0-9]*; do [ "$(cat "$d/comm" 2>/dev/null)" = wpa_supplicant ] && [ "${d#/proc/}" != "$(cat $T/ap.pid)" ] && kill "${d#/proc/}"; done
  sleep 3; joined() { has "$(nmcli -t -f DEVICE,STATE,CONNECTION device 2>/dev/null)" "wlan0:connected:Hearth Test"; }
  wait_for 70 joined && ok "Wi-Fi: joined again by itself after the network started again" || no "Wi-Fi: it didn't join again: $(nmcli device 2>&1 | tr '\n' ' ')"
  # --- the firewall, from that other side: on, a port nobody asked for is closed, one let in is open, taken back closed
  me="$(nmcli -g IP4.ADDRESS device show wlan0)"; me="${me%%/*}"
  reach() { ip netns exec street curl -sk -m 4 -o /dev/null "https://$me:8443/"; }
  has "$(ufw status)" "Status: active" && ok "firewall: on" || no "firewall: $(ufw status 2>&1)"
  reach && no "firewall: a port nobody asked for is open" || ok "firewall: a port nobody asked for is closed"
  ufw allow 8443/tcp >/dev/null; reach && ok "firewall: let in, it's open" || no "firewall: let in, it's still closed: $(ufw status numbered | tail -4)"
  ufw delete allow 8443/tcp >/dev/null; reach && no "firewall: taken back, it's still open" || ok "firewall: taken back, it's closed"
  ip netns exec street ping -c 1 -W 3 "$me" >/dev/null && ok "firewall: this PC still answers a ping" || no "firewall: no answer to a ping"
  # A hotspot of your own (Mantel's switch), then back.
  nmcli -w 30 device wifi hotspot ifname wlan0 ssid HearthSpot password "come on in" >$T/w 2>&1 && pid_of dnsmasq >/dev/null && ok "a hotspot starts" || no "a hotspot: $(cat $T/w)"
  nmcli connection delete id Hotspot >/dev/null 2>&1; nmcli connection delete id "Hearth Test" >/dev/null 2>&1
}
wifi; kill $srv 2>/dev/null

# --- Bluetooth, with a pretend card
if [ -x /usr/lib/hearth-test/btvirt ]; then
  /sbin/modprobe hci_vhci 2>&1; /usr/lib/hearth-test/btvirt -l1 >$T/bt.log 2>&1 & bt=$!
  card() { has "$(bluetoothctl --timeout 3 show 2>/dev/null)" "Controller "; }
  if wait_for 40 card; then
    ok "Bluetooth: bluetoothd found the card ($(bluetoothctl --timeout 3 show | head -1))"
    bluetoothctl --timeout 5 power on >/dev/null 2>&1; has "$(bluetoothctl --timeout 3 show)" "Powered: yes" && ok "Bluetooth: turns on" || no "Bluetooth: it doesn't turn on"
    bluetoothctl --timeout 5 power off >/dev/null 2>&1; has "$(bluetoothctl --timeout 3 show)" "Powered: no" && ok "Bluetooth: turns off" || no "Bluetooth: it doesn't turn off"
  else no "Bluetooth: $(bluetoothctl --timeout 3 show 2>&1 | head -2) $(cat $T/bt.log | tail -2) $(ls /sys/class/bluetooth 2>&1)"; fi
  kill $bt 2>/dev/null
else no "Bluetooth: there's no pretend card to check with"; fi

# --- sound: as you, PipeWire takes the card, a sound made for PulseAudio plays, and comes back from what the card plays
cat > $T/sound.sh <<'S'
export XDG_RUNTIME_DIR="$1/run" HOME="$1/home" PATH=/bin; T="$1"; mkdir -p "$XDG_RUNTIME_DIR" "$HOME"; chmod 700 "$XDG_RUNTIME_DIR"
dbus-daemon --session --nofork --nopidfile --address="unix:path=$XDG_RUNTIME_DIR/bus" >$T/s-bus.log 2>&1 & a=$!
export DBUS_SESSION_BUS_ADDRESS="unix:path=$XDG_RUNTIME_DIR/bus"; sleep 1
pipewire >$T/s-pw.log 2>&1 & b=$!; sleep 1; wireplumber >$T/s-wp.log 2>&1 & c=$!; pipewire-pulse >$T/s-pulse.log 2>&1 & d=$!
n=30; while [ $n -gt 0 ]; do s="$(pactl get-default-sink 2>/dev/null)"; case "$s" in alsa_output*) break ;; esac; sleep 1; n=$((n - 1)); done
echo "output: $s"; wpctl status 2>&1 | head -30 > $T/s-status
# A loud tone, two seconds: a square wave, doubled up from a few samples (16-bit, 48000 a second, one channel).
printf '\000\140\000\140\000\140\000\140\000\140\000\140\000\140\000\140\000\240\000\240\000\240\000\240\000\240\000\240\000\240\000\240' > $T/x
n=0; while [ $n -lt 13 ]; do cat $T/x $T/x > $T/y; mv $T/y $T/x; n=$((n + 1)); done
wpctl set-mute @DEFAULT_AUDIO_SINK@ 0; wpctl set-volume @DEFAULT_AUDIO_SINK@ 0.8; echo "volume: $(wpctl get-volume @DEFAULT_AUDIO_SINK@)"
parecord --raw --rate=48000 --format=s16le --channels=1 -d "$s.monitor" $T/rec.raw & r=$!; sleep 1
pacat --playback --raw --rate=48000 --format=s16le --channels=1 $T/x; sleep 1; kill $r
echo "recorded: $(tr -d '\000' < $T/rec.raw | wc -c)"
kill $d $c $b $a
S
rm -rf /tmp/sound-check; mkdir /tmp/sound-check; chown hearth:hearth /tmp/sound-check
if [ -r /dev/snd/controlC0 ]; then
  for f in /dev/snd/*; do [ -c "$f" ] && chgrp audio "$f" && chmod 660 "$f"; done   # signing in does this (the check runs before anyone signed in)
  s="$(hearth-sys run hearth none -- /bin/sh $T/sound.sh /tmp/sound-check 2>&1)"
  has "$s" "output: alsa_output" && ok "sound: PipeWire took the sound card (${s%%recorded*})" || no "sound: $s · $(cat /tmp/sound-check/s-*.log | tail -8) $(cat /tmp/sound-check/s-status)"
  r="${s##*recorded: }"; [ "${r%%[!0-9]*}" -gt 60000 ] 2>/dev/null && ok "sound: a PulseAudio app's sound played and was recorded back (${r%%[!0-9]*} loud bytes)" || no "sound: nothing came back ($r)"
else no "sound: there's no sound card here"; fi

# --- rights: nobody has more than it needs, and nothing listens that shouldn't
for d in bluetoothd NetworkManager upowerd ntp-daemon; do
  p="$(pid_of $d)" || { no "$d isn't running"; continue; }
  s="$(cat "/proc/$p/status")"; c="${s##*CapBnd:	}"; c="${c%%[!0-9a-f]*}"; has "$s" "NoNewPrivs:	1" && [ "$c" != 000001ffffffffff ] && ok "$d has only the rights $c" || no "$d has every right ($c)"
done
open=""; ss -Hlntu > $T/ss; while read -r proto _ _ _ at _; do case "$at" in 127.*|"[::1]"*|*%lo:*|*:8443) ;; *) open="$open $proto:$at" ;; esac; done < $T/ss
[ -z "$open" ] && ok "nothing listens to the network" || no "listening to the network:$open"
[ $bad = 0 ] && echo "all of the services' checks are right"
exit $bad

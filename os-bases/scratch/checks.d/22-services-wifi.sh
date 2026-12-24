# Wi-Fi, the firewall and Bluetooth, inside the started system, with the kernel's pretend cards.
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
T=/tmp/22-services-wifi; mkdir -p $T
. /usr/lib/hearth-test/street.sh
# A start of tests.d/20-services.sh's: its own check (21) is the one that counts.
case "$(cat /proc/cmdline)" in *hearth.test.services=*) echo "left to 21-services-kept"; exit 0 ;; esac

openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 2 -subj /CN=localhost -keyout $T/k.pem -out $T/c.pem 2>/dev/null
openssl s_server -accept 8443 -key $T/k.pem -cert $T/c.pem -www >/dev/null 2>&1 & srv=$!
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
  # The same through what Settings' Firewall page runs.
  fw=/usr/libexec/nimbus/hearth-firewall
  if [ -x /bin/python3 ] && [ -f $fw ]; then
    echo '{"port": "8443", "proto": "tcp", "from": "any", "label": "Check"}' | python3 $fw allow > $T/fw 2>&1; has "$(cat $T/fw)" '"label": "Check"' && reach && ok "firewall: Settings' page opens a port" || no "firewall: Settings' page: $(cut -c1-300 $T/fw)"
    echo '{"id": "ufw:8443/tcp@any"}' | python3 $fw remove > $T/fw 2>&1; has "$(cat $T/fw)" '"label": "Check"' || reach && no "firewall: Settings' page didn't close it: $(cut -c1-300 $T/fw)" || ok "firewall: and closes it"
  fi
  ip netns exec street ping -c 1 -W 3 "$me" >/dev/null && ok "firewall: this PC still answers a ping" || no "firewall: no answer to a ping"
  # A hotspot of your own (Mantel's switch), then back.
  nmcli -w 30 device wifi hotspot ifname wlan0 ssid HearthSpot password "come on in" >$T/w 2>&1 && pid_of dnsmasq >/dev/null && ok "a hotspot starts" || no "a hotspot: $(cat $T/w)"
  nmcli connection delete id Hotspot >/dev/null 2>&1; nmcli connection delete id "Hearth Test" >/dev/null 2>&1
  # A work or school network: a name and password, or a certificate; and never one that isn't who it says it is.
  work_up > $T/work || { no "work Wi-Fi: $(cat $T/work)"; return; }
  seen2() { nmcli device wifi rescan 2>/dev/null; has "$(nmcli -t -f SSID,SECURITY device wifi list 2>/dev/null)" "Hearth Work:WPA2 802.1X"; }
  wait_for 40 seen2 || no "work Wi-Fi: not in the list: $(nmcli -t -f SSID,SECURITY device wifi list | tr '\n' ' ')"
  work() { # name, what else
    local n="$1"; shift; nmcli connection delete id "$n" >/dev/null 2>&1
    nmcli connection add type wifi con-name "$n" ifname wlan0 ssid "Hearth Work" autoconnect no wifi-sec.key-mgmt wpa-eap "$@" >$T/w 2>&1 && nmcli -w 40 connection up id "$n" >>$T/w 2>&1; }
  work peap 802-1x.eap peap 802-1x.phase2-auth mschapv2 802-1x.identity chris 802-1x.password "work password" 802-1x.ca-cert $T/w-ca.pem 802-1x.domain-suffix-match work.test && ping -c 2 -W 3 -I wlan0 10.77.0.1 >/dev/null 2>&1 && ok "work Wi-Fi: joined with a name and password" || { no "work Wi-Fi: name and password: $(tail -2 $T/w) · $(tail -4 $T/hostapd.log | tr '\n' ' ')"; while read -r l; do case "$l" in *EAP*|*OpenSSL*|*wlan0:*) echo "  $l" ;; esac; done < /run/log/syslog.log | tail -25; }
  work tls 802-1x.eap tls 802-1x.identity chris 802-1x.ca-cert $T/w-ca.pem 802-1x.client-cert $T/me.pem 802-1x.private-key $T/me-locked.key 802-1x.private-key-password letmein && ping -c 2 -W 3 -I wlan0 10.77.0.1 >/dev/null 2>&1 && ok "work Wi-Fi: joined with a certificate" || no "work Wi-Fi: certificate: $(tail -2 $T/w) · $(tail -4 $T/hostapd.log | tr '\n' ' ')"
  work locked 802-1x.eap tls 802-1x.identity chris 802-1x.ca-cert $T/w-ca.pem 802-1x.client-cert $T/me.pem 802-1x.private-key $T/me-locked.key 802-1x.private-key-password wrong && no "work Wi-Fi: joined with the certificate's wrong password" || ok "work Wi-Fi: the certificate's wrong password is refused"
  work fake 802-1x.eap peap 802-1x.phase2-auth mschapv2 802-1x.identity chris 802-1x.password "work password" 802-1x.ca-cert $T/other-ca.pem && no "work Wi-Fi: it gave the password to a network that isn't who it says" || ok "work Wi-Fi: one that isn't who it says it is isn't joined"
  for n in peap tls locked fake; do nmcli connection delete id $n >/dev/null 2>&1; done; kill "$(cat $T/hostapd.pid)"
}
wifi; kill $srv 2>/dev/null

# --- Bluetooth, with a pretend card
if [ -x /usr/lib/hearth-test/btvirt ]; then
  /sbin/modprobe hci_vhci 2>&1; /usr/lib/hearth-test/btvirt -l1 >$T/bt.log 2>&1 & bt=$!
  card() { has "$(bluetoothctl --timeout 3 show 2>/dev/null)" "Controller "; }
  if wait_for 40 card; then
    ok "Bluetooth: bluetoothd found the card ($(bluetoothctl --timeout 3 show | head -1))"
    one="$(bluetoothctl show 2>/dev/null)"; case "$one" in "Controller "*) ok "Bluetooth: asked one thing, bluetoothctl answers just that (Settings)" ;; *) no "Bluetooth: bluetoothctl show said: $(echo "$one" | head -2)" ;; esac
    bluetoothctl --timeout 5 power on >/dev/null 2>&1; has "$(bluetoothctl --timeout 3 show)" "Powered: yes" && ok "Bluetooth: turns on" || no "Bluetooth: it doesn't turn on"
    bluetoothctl --timeout 5 power off >/dev/null 2>&1; has "$(bluetoothctl --timeout 3 show)" "Powered: no" && ok "Bluetooth: turns off" || no "Bluetooth: it doesn't turn off"
  else no "Bluetooth: $(bluetoothctl --timeout 3 show 2>&1 | head -2) $(cat $T/bt.log | tail -2) $(ls /sys/class/bluetooth 2>&1) · $(tail -12 /run/log/bluetooth.log 2>&1) · $(busctl tree org.bluez 2>&1 | head -5) · $(rfkill 2>&1)"; fi
  s="$(cat "/proc/$(pid_of bluetoothd)/status" 2>&1)"; c="${s##*CapBnd:	}"; c="${c%%[!0-9a-f]*}"; has "$s" "NoNewPrivs:	1" && [ "$c" != 000001ffffffffff ] && ok "Bluetooth: bluetoothd has only the rights $c" || no "Bluetooth: bluetoothd has every right ($c)"
  kill $bt 2>/dev/null
else no "Bluetooth: there's no pretend card to check with"; fi

[ $bad = 0 ] && echo "all right"
exit $bad

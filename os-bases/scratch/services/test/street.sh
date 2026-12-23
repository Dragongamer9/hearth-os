# For the checks: a pretend access point ("Hearth Test", password "correct horse") in a network of its own, "street",
# made with the kernel's pretend Wi-Fi cards. Sourced; street_up says what went wrong and returns 1. $T: a folder.
street_up() {
  /sbin/modprobe mac80211_hwsim 2>&1
  local n=15; while [ $n -gt 0 ] && [ ! -d /sys/class/net/wlan1 ]; do sleep 1; n=$((n - 1)); done
  [ -d /sys/class/net/wlan1 ] || { echo "the pretend cards didn't come (mac80211_hwsim): $(ls /sys/class/net | tr '\n' ' ')"; return 1; }
  mkdir -p /run/netns; ip netns add street && iw phy "$(cat /sys/class/net/wlan1/phy80211/name)" set netns name street || { echo "couldn't put the access point outside"; return 1; }
  printf 'ctrl_interface=/run/street\nap_scan=2\nnetwork={\n ssid="Hearth Test"\n mode=2\n frequency=2412\n key_mgmt=WPA-PSK\n proto=RSN\n pairwise=CCMP\n psk="correct horse"\n}\n' > "$T/ap.conf"
  ip netns exec street ip link set lo up; ip netns exec street ip addr add 10.77.0.1/24 dev wlan1; ip netns exec street ip link set wlan1 up
  ip netns exec street wpa_supplicant -B -i wlan1 -c "$T/ap.conf" -D nl80211 -P "$T/ap.pid" >"$T/ap.log" 2>&1 || { echo "the access point: $(tail -3 "$T/ap.log")"; return 1; }
  ip netns exec street dnsmasq --no-daemon --conf-file=/dev/null --port=0 --user=root --interface=wlan1 --bind-interfaces --dhcp-range=10.77.0.20,10.77.0.40,1h --dhcp-leasefile="$T/leases" >"$T/dhcp.log" 2>&1 &
}
# A network by cable, "lane" (10.78.0.2 there, 10.78.0.1 this PC), with a printer on it that prints into $T/printed and tells who
# asks that it's there (street-printer.local). Needs no Wi-Fi.
lane_up() {
  mkdir -p /run/netns "$T/printed"; /sbin/modprobe veth 2>/dev/null
  ip netns add lane && ip link add lane0 type veth peer name lane1 netns lane || { echo "no second network"; return 1; }
  nmcli device set lane0 managed no >/dev/null 2>&1; sleep 1
  ip addr add 10.78.0.1/24 dev lane0; ip link set lane0 up
  ip netns exec lane ip link set lo up; ip netns exec lane ip addr add 10.78.0.2/24 dev lane1; ip netns exec lane ip link set lane1 up; ip netns exec lane ip addr add fd00:78::2/64 dev lane1 nodad
  # (its own name, for itself: the printer looks it up to know where to listen)
  mkdir -p /etc/netns/lane; printf '127.0.0.1 localhost\n10.78.0.2 street-printer.local\nfd00:78::2 street-printer.local\n' > /etc/netns/lane/hosts
  chmod 777 "$T/printed"; mkdir -p "$T/spool"
  ip netns exec lane ippeveprinter -k -d "$T/spool" -D "file://$T/printed/" -f application/pdf,image/pwg-raster,image/urf,image/jpeg -M Pretend -m "Office 9" -n street-printer.local -p 8631 -r off -s 20,10 "Den Printer" >"$T/printer.log" 2>&1 &
  echo $! > "$T/printer.pid"
  ip netns exec lane hearth-sys pretend-printer "Den Printer 2.0" 8631 >"$T/announce.log" 2>&1 & echo $! > "$T/announce.pid"
  local i=20; while [ $i -gt 0 ]; do case "$(ip netns exec lane ss -Hlnt)" in *:8631*) break ;; esac; sleep 1; i=$((i - 1)); done
  [ $i -gt 0 ] && kill -0 "$(cat "$T/printer.pid")" 2>/dev/null || { echo "the pretend printer ended: $(tail -3 "$T/printer.log")"; return 1; }
}
lane_down() { kill "$(cat "$T/printer.pid")" "$(cat "$T/announce.pid")" 2>/dev/null; ip netns del lane; ip link del lane0 2>/dev/null; }
# A work network ("Hearth Work") that lets in who has a certificate or a name and password (hostapd, its own sign-in server), on
# the outside card of street_up's. $T/w-ca.pem is the certificate it can be told by; $T/other-ca.pem is somebody else's.
work_up() {
  local x; for x in w other; do openssl req -x509 -newkey rsa:2048 -nodes -days 3 -subj "/CN=$x CA" -keyout "$T/$x-ca.key" -out "$T/$x-ca.pem" 2>/dev/null; done
  cert() { openssl req -newkey rsa:2048 -nodes -subj "/CN=$2" -keyout "$T/$1.key" -out "$T/$1.csr" 2>/dev/null; printf 'extendedKeyUsage=%s\nsubjectAltName=DNS:%s\n' "$3" "$2" > "$T/x"; openssl x509 -req -in "$T/$1.csr" -CA "$T/w-ca.pem" -CAkey "$T/w-ca.key" -CAcreateserial -days 3 -extfile "$T/x" -out "$T/$1.pem" 2>/dev/null; }
  cert server radius.work.test serverAuth; cert me chris clientAuth
  openssl rsa -aes128 -in "$T/me.key" -passout pass:letmein -out "$T/me-locked.key" 2>/dev/null
  printf '* PEAP,TLS\n"chris" MSCHAPV2 "work password" [2]\n' > "$T/eap"
  printf '%s\n' interface=wlan1 driver=nl80211 ssid="Hearth Work" hw_mode=g channel=6 wpa=2 wpa_key_mgmt=WPA-EAP rsn_pairwise=CCMP ieee8021x=1 eap_server=1 "eap_user_file=$T/eap" "ca_cert=$T/w-ca.pem" "server_cert=$T/server.pem" "private_key=$T/server.key" > "$T/hostapd.conf"
  kill "$(cat "$T/ap.pid")" 2>/dev/null; sleep 1; ip netns exec street ip link set wlan1 down
  ip netns exec street /usr/lib/hearth-test/hostapd "$T/hostapd.conf" >"$T/hostapd.log" 2>&1 & echo $! > "$T/hostapd.pid"
  sleep 3; kill -0 "$(cat "$T/hostapd.pid")" 2>/dev/null || { echo "the work network ended: $(tail -4 "$T/hostapd.log")"; return 1; }
  ip netns exec street ip addr replace 10.77.0.1/24 dev wlan1
}

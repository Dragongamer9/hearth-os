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

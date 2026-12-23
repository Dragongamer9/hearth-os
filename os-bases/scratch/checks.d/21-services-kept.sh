# From a disk, two starts (tests.d/20-services.sh): the first joins Wi-Fi and makes choices; after a restart everything is
# still so, without asking. Does nothing in other starts.
case "$(cat /proc/cmdline)" in *hearth.test.services=kept*) ;; *) echo "only for tests.d/20-services.sh"; exit 0 ;; esac
bad=0; T=/tmp/services-kept; mkdir -p $T; mark=/var/lib/hearth/system/test-stage
ok() { echo "ok: $*"; }
no() { echo "WRONG: $*"; bad=1; }
has() { case "$1" in *"$2"*) return 0 ;; esac; return 1; }
wait_for() { local n="$1"; shift; while [ "$n" -gt 0 ]; do "$@" >/dev/null 2>&1 && return 0; sleep 1; n=$((n - 1)); done; return 1; }
. /usr/lib/hearth-test/street.sh
wait_for 30 timedatectl show || no "hearth-sys doesn't answer"
if [ ! -e $mark ]; then
  street_up > $T/street || no "Wi-Fi: $(cat $T/street)"
  seen() { nmcli device wifi rescan 2>/dev/null; has "$(nmcli -t -f SSID device wifi list 2>/dev/null)" "Hearth Test"; }
  wait_for 40 seen; nmcli -w 45 device wifi connect "Hearth Test" password "correct horse" 2>&1 || no "didn't join"
  hostnamectl hostname Den-PC && timedatectl set-timezone America/Denver && localectl set-locale LANG=es_US.UTF-8 && timedatectl set-ntp no && ufw allow 9999/tcp comment Kept || no "a choice couldn't be made"
  echo 1 > $mark; sync; [ $bad = 0 ] && echo "SERVICES-STAGE-1"; exit $bad
fi
[ "$(cat /proc/sys/kernel/hostname)" = Den-PC ] && ok "the PC's name was kept" || no "the name: $(cat /proc/sys/kernel/hostname)"
[ "$(timedatectl show -p Timezone --value)" = America/Denver ] && [ "$(date -d @1798012800 +%H)" = 01 ] && ok "the time zone was kept" || no "the time zone: $(timedatectl show)"
[ "$(timedatectl show -p NTP --value)" = no ] && ok "automatic time stayed off" || no "automatic time turned itself on"
has "$(localectl status)" es_US.UTF-8 && ok "the language was kept" || no "the language: $(localectl status)"
has "$(ufw status)" "9999/tcp" && has "$(nft list table inet hearth_fw 2>&1)" "tcp dport 9999 accept" && ok "the firewall's rule was kept, and is loaded" || no "the firewall: $(ufw status)"
street_up > $T/street || no "Wi-Fi: $(cat $T/street)"
joined() { has "$(nmcli -t -f DEVICE,STATE,CONNECTION device 2>/dev/null)" "wlan0:connected:Hearth Test"; }
wait_for 90 joined && ping -c 1 -W 3 -I wlan0 10.77.0.1 >/dev/null && ok "Wi-Fi joined by itself after the restart" || no "Wi-Fi didn't join by itself: $(nmcli device 2>&1 | tr '\n' ' ') $(ls /var/lib/NetworkManager/system-connections 2>&1)"
[ $bad = 0 ] && echo "SERVICES-STAGE-2"
exit $bad

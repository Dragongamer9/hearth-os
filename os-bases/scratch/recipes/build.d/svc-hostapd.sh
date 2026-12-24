# hostapd with its own sign-in server, for the checks only: a pretend work network (certificate, PEAP).
cd hostapd
printf '%s\n' CONFIG_DRIVER_NL80211=y CONFIG_LIBNL32=y CONFIG_TLS=openssl CONFIG_EAP=y CONFIG_EAP_TLS=y CONFIG_EAP_PEAP=y CONFIG_EAP_MSCHAPV2=y CONFIG_IEEE80211W=y CONFIG_IEEE80211N=y CONFIG_PKCS12=y > .config
make -j"$jobs" CC="$out/bin/hearth-gcc" hostapd > make.log 2>&1 || { echo "error: hostapd didn't build:"; grep -E -A8 'error:|Error [0-9]|undefined' make.log | head -40; exit 1; }
mkdir -p "$sys/usr/lib/hearth-test"; "$T-strip" -o "$sys/usr/lib/hearth-test/hostapd" hostapd
cd ..

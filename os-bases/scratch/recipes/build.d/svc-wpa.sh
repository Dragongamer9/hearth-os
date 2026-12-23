# wpa_supplicant: joining Wi-Fi (WPA2, WPA3, workplaces' sign-in), making a hotspot, talked to over D-Bus by NetworkManager.
cd wpa_supplicant
cat > .config <<'CFG'
CONFIG_DRIVER_NL80211=y
CONFIG_LIBNL32=y
CONFIG_DRIVER_WIRED=y
CONFIG_TLS=openssl
CONFIG_IEEE8021X_EAPOL=y
CONFIG_EAP_MD5=y
CONFIG_EAP_MSCHAPV2=y
CONFIG_EAP_TLS=y
CONFIG_EAP_PEAP=y
CONFIG_EAP_TTLS=y
CONFIG_EAP_FAST=y
CONFIG_EAP_GTC=y
CONFIG_EAP_OTP=y
CONFIG_EAP_LEAP=y
CONFIG_EAP_PWD=y
CONFIG_EAP_PSK=y
CONFIG_PKCS12=y
CONFIG_SMARTCARD=n
CONFIG_CTRL_IFACE=y
CONFIG_CTRL_IFACE_DBUS_NEW=y
CONFIG_BACKEND=file
CONFIG_IEEE80211R=y
CONFIG_IEEE80211W=y
CONFIG_IEEE80211AC=y
CONFIG_IEEE80211AX=y
CONFIG_IEEE80211BE=y
CONFIG_SAE=y
CONFIG_SAE_PK=y
CONFIG_OWE=y
CONFIG_SUITEB=y
CONFIG_SUITEB192=y
CONFIG_WNM=y
CONFIG_MBO=y
CONFIG_AP=y
CONFIG_P2P=y
CONFIG_WPS=y
CONFIG_BGSCAN_SIMPLE=y
CONFIG_BGSCAN_LEARN=y
CONFIG_AUTOSCAN_EXPONENTIAL=y
CONFIG_GETRANDOM=y
CONFIG_DEBUG_SYSLOG=y
CONFIG_IPV6=y
CFG
make -j"$jobs" CC="$out/bin/hearth-gcc" BINDIR=/usr/sbin wpa_supplicant wpa_cli wpa_passphrase > make.log 2>&1 || { echo "error: wpa_supplicant didn't build:"; grep -E -A8 'error:|Error [0-9]|undefined' make.log | head -40; exit 1; }
for b in wpa_supplicant wpa_cli wpa_passphrase; do install -Dm755 "$b" "$sys/usr/sbin/$b"; done
install -Dm644 dbus/dbus-wpa_supplicant.conf "$sys/usr/share/dbus-1/system.d/wpa_supplicant.conf"
cd ..

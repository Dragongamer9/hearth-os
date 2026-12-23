# brightnessctl without its udev rule or setuid (the devices part gives people their screen's brightness).
sed -i 's/-Werror//' Makefile; make -s CC="$out/bin/hearth-gcc" INSTALL_UDEV_RULES=0 brightnessctl </dev/null && install -m755 brightnessctl "$sys/usr/bin/brightnessctl"

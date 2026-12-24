# PipeWire waits for udev to say a sound card is ready (SOUND_INITIALIZED). Where there's no udev program running
# (hearth-devices does its work), a card in /sys is ready.
f=spa/plugins/alsa/alsa-udev.c
sed -i 's|if (udev_device_get_property_value(udev_device, "SOUND_INITIALIZED") == NULL)|if (udev_device_get_property_value(udev_device, "SOUND_INITIALIZED") == NULL \&\& access("/run/udev/control", F_OK) == 0)|' "$f"
grep -q '/run/udev/control' "$f" || { echo "error: PipeWire's $f changed: look at recipes/patches/pipewire.sh"; exit 1; }
grep -q '#include <unistd.h>' "$f" || sed -i '0,/^#include/s//#include <unistd.h>\n#include/' "$f"

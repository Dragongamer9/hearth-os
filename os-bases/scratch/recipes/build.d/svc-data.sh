# ALSA's sound card descriptions (UCM: which switch is the speaker, the headphones, the microphone) and topologies: data only.
mkdir -p "$sys/usr/share/alsa"
for d in ucm2 ucm topology; do [ -d "$d" ] && rm -rf "$sys/usr/share/alsa/$d" && cp -a "$d" "$sys/usr/share/alsa/"; done; true

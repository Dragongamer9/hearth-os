# vkcube reads Wayland's own protocol file where Wayland installs it, which it does only with its scanner. This machine has the
# same release's (scratch-base.yml builds that scanner).
[ -f "$sys/usr/share/wayland/wayland.xml" ] || { mkdir -p "$sys/usr/share/wayland"; cp /usr/share/wayland/wayland.xml "$sys/usr/share/wayland/"; }

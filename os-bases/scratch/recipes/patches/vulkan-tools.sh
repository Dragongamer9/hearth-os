# vkcube reads Wayland's own protocol file where Wayland installs it, which it does only with its scanner. This machine has the
# same release's (scratch-base.yml builds that scanner).
[ -f "$sys/usr/share/wayland/wayland.xml" ] || { mkdir -p "$sys/usr/share/wayland"; cp /usr/share/wayland/wayland.xml "$sys/usr/share/wayland/"; }
grep -rlE 'pkg_get_variable\([A-Za-z_]+ +wayland-scanner' --include=CMakeLists.txt --include='*.cmake' . | xargs -r sed -i -E 's#pkg_get_variable\(([A-Za-z_]+) +wayland-scanner +[a-z_]+\)#set(\1 /usr/bin/wayland-scanner)#'
if ! grep -rq '/usr/bin/wayland-scanner' --include=CMakeLists.txt .; then echo "vulkan-tools asks for wayland-scanner another way:"; grep -rnE -i 'scanner' --include=CMakeLists.txt . | head; fi

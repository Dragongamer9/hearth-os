# Only the helper and its library: its command line tools need a Python to link with, and nobody here asks for them (Mouse talks to the helper itself).
sed -i -e '/^#### tools ####/,/^#### output files ####/{/^#### output files ####/!d}' -e '/^#### code formatting/,$d' meson.build
grep -q '^#### ratbagd ####' meson.build && grep -q "^configure_file(output: 'config.h'" meson.build && ! grep -q 'py3' meson.build || { echo "error: libratbag changed: look at recipes/patches/libratbag.sh"; exit 1; }
. "$here/recipes/keep-license.sh"

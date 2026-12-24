# Sleep and polkit are talked to over D-Bus: their headers aren't needed to build (elogind and polkit come after this).
sed -i "s|^  assert(libelogind_dep.found(), 'Need libelogind for suspend_resume=elogind')|  # Hearth: over D-Bus|; s|^  polkit_gobject_policydir = .*|  polkit_gobject_policydir = '/usr/share/polkit-1/actions'|" meson.build
grep -q "Hearth: over D-Bus" meson.build && grep -q "policydir = '/usr/share" meson.build || { echo "error: NetworkManager's meson.build changed: look at recipes/patches/networkmanager.sh"; exit 1; }
# Certificates (work and school Wi-Fi) are read with OpenSSL, which is here already: networkmanager-openssl.c, in place of the one
# that knows no certificates. (Its sum is here so a change to it builds NetworkManager again.)
echo "6357f6bad3930615698d905a58ddabc8  $here/recipes/patches/networkmanager-openssl.c" | md5sum -c --quiet - || { echo "error: write the new sum of networkmanager-openssl.c into recipes/patches/networkmanager.sh"; exit 1; }
cp "$here/recipes/patches/networkmanager-openssl.c" src/libnm-crypto/nm-crypto-null.c
sed -i "/'nm-crypto-null',/,/^)/s/    glib_dep,/    glib_dep, dependency('libcrypto'),/" src/libnm-crypto/meson.build
grep -q "dependency('libcrypto')" src/libnm-crypto/meson.build || { echo "error: NetworkManager's libnm-crypto changed: look at recipes/patches/networkmanager.sh"; exit 1; }

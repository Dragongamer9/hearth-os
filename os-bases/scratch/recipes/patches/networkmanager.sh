# Sleep and polkit are talked to over D-Bus: their headers aren't needed to build (elogind and polkit come after this).
sed -i "s|^  assert(libelogind_dep.found(), 'Need libelogind for suspend_resume=elogind')|  # Hearth: over D-Bus|; s|^  polkit_gobject_policydir = .*|  polkit_gobject_policydir = '/usr/share/polkit-1/actions'|" meson.build
grep -q "Hearth: over D-Bus" meson.build && grep -q "policydir = '/usr/share" meson.build || { echo "error: NetworkManager's meson.build changed: look at recipes/patches/networkmanager.sh"; exit 1; }

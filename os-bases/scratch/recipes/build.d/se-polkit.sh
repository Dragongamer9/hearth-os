# polkit: who may do an administrator's things; it knows who's signed in from elogind, and asks through PAM.
# (its main program asks for sd-daemon.h without saying whose: elogind's)
want=(-Dsession_tracking=elogind -Dauthfw=pam -Dpam_include=system-auth -Dpam_module_dir=/usr/lib/security -Dpolkitd_user=polkitd -Dprivileged_group=wheel -Dintrospection=false -Dtests=false -Dexamples=false -Dgtk_doc=false -Dman=false -Dgettext=false -Dsystemdsystemunitdir=/usr/lib/systemd/system -Djs_engine=duktape)
have=(); for o in "${want[@]}"; do n="${o#-D}"; n="${n%%=*}"; if grep -qE "^option\('$n'" meson_options.txt meson.options 2>/dev/null; then have+=("$o"); else echo "$name has no \"$n\" setting: left out"; fi; done
if ! env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR meson setup build --cross-file "$cross" --prefix=/usr --libdir=lib --libexecdir=lib --sysconfdir=/etc --localstatedir=/var --default-library=shared --buildtype=release \
    -Dc_args="-I$sys/usr/include -I$sys/usr/include/elogind" -Dc_link_args="-L$sys/usr/lib -lelogind" "${have[@]}" > meson-setup.log 2>&1; then
  echo "error: $name's meson setup failed:"; tail -40 meson-setup.log; exit 1
fi
if ! env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR ninja -C build > ninja.log 2>&1; then
  echo "error: $name didn't build:"; grep -E -A8 'error:|FAILED:' ninja.log | grep -vE '^/.*hearth-g(cc|\+\+) ' | head -60; exit 1
fi
DESTDIR="$sys" ninja -C build install > install.log 2>&1 || { echo "error: $name didn't install:"; tail -20 install.log; exit 1; }
test -x "$sys/usr/lib/polkit-1/polkitd" && test -x "$sys/usr/bin/pkexec" || { echo "error: $name: polkitd or pkexec isn't there"; exit 1; }

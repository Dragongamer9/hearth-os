# Where Mesa's OpenGL drivers are in the finished system: pkg-config answers with the build machine's folder in front, and
# then Xwayland has no OpenGL (GLX) at all when it draws without a graphics card (Steam's window can't open there).
grep -rlE 'dridriverdir' --include=meson.build . | xargs -r sed -i -E "s#[A-Za-z_]+\.get_variable\((pkgconfig *: *)?'dridriverdir'[^)]*\)#'/usr/lib/dri'#; s#[A-Za-z_]+\.get_pkgconfig_variable\('dridriverdir'\)#'/usr/lib/dri'#"
if ! grep -rq "'/usr/lib/dri'" --include=meson.build .; then echo "error: Xwayland asks for the drivers' folder another way:"; grep -rn 'dridriver\|DRI_DRIVER_PATH' --include=meson.build . | head; exit 1; fi

# fwupdmgr looks for its polkit file where the build machine kept polkit's (the path of the sysroot), and then says "PolicyKit files are missing".
python3 - <<'P'
import re
s = open('meson.build').read()
s, n = re.subn(r"polkit\.get_variable\(\s*pkgconfig: 'actiondir',?\s*\)", "'/usr/share/polkit-1/actions'", s)
assert n == 1, "fwupd's meson.build isn't as it was"
open('meson.build', 'w').write(s)
P

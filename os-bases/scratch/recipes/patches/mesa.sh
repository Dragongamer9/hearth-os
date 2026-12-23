# Mesa 24.2's Wayland helper uses clock_gettime and timespec_sub_saturate without their headers (glibc pulls time.h
# in by itself; musl doesn't). Run in Mesa's source folder before it's built.
f=src/loader/loader_wayland_helper.c
[ -f "$f" ] && ! grep -q '^#include <time.h>' "$f" && sed -i '0,/^#include/s//#include <time.h>\n#include "util\/timespec.h"\n#include/' "$f"

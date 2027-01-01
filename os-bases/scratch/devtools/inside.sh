#!/bin/bash
# (test.sh runs this inside the system)
bad=0; ok() { echo "ok: $*"; }; no() { echo "WRONG: $*"; bad=1; }
cd; mkdir t; cd t || exit 1
for c in cc c++ ld as make cmake ninja pkg-config; do v="$($c --version 2>&1 | head -1)" && [ -n "$v" ] && ok "$c: $v" || no "$c: $v"; done
printf '#include <stdio.h>\n#include <math.h>\n#include <pthread.h>\n#include <limits.h>\nint main(int n,char**v){char p[PATH_MAX];p[0]=0;printf("hello %%.0f%%s\\n",sqrt(n*81.0),p);return 0;}\n' > a.c
cc -O2 -Wall a.c -o a -lm -lpthread && [ "$(./a)" = "hello 9" ] && ok "a C program" || no "a C program"
cc -static a.c -o as -lm && [ "$(./as)" = "hello 9" ] && ok "one with everything in it" || no "-static"
cc -flto -fstack-protector-strong -D_FORTIFY_SOURCE=2 -O2 a.c -o al -lm && ./al >/dev/null && ok "-flto and the stack guard" || no "-flto"
printf '#include <iostream>\n#include <cstdlib>\n#include <cmath>\n#include <filesystem>\n#include <thread>\nint main(){std::thread([]{std::cout<<std::filesystem::exists("/")<<std::abs(-2)<<"\\n";}).join();try{throw 1;}catch(int){return 0;}}\n' > b.cc
c++ -std=c++20 b.cc -o b && [ "$(./b)" = 12 ] && ok "a C++ program" || no "a C++ program"
echo '__thread int x; int f(){return x;}' > s.c; cc -shared -fPIC s.c -o libs.so && ar rcs libs.a /dev/null && ok "a library" || no "a library"
lib() { # its .pc, its header, a function of it
  printf '#include <%s>\n#include <stdio.h>\nint main(void){printf("%%d\\n",(void*)%s!=0);return 0;}\n' "$2" "$3" > l.c
  if f="$(pkg-config --cflags --libs "$1" 2>&1)" && cc l.c -o l $f && [ "$(./l)" = 1 ]; then ok "$1 $(pkg-config --modversion "$1"): $f"; else no "$1: $f"; fi
  c++ -x c++ -c $(pkg-config --cflags "$1") -include cstdlib -o /dev/null l.c || no "$1 from C++"
}
lib alsa alsa/asoundlib.h snd_pcm_open; lib libudev libudev.h udev_new; lib wayland-client wayland-client.h wl_display_connect; lib wayland-cursor wayland-cursor.h wl_cursor_theme_load
lib wayland-egl wayland-egl.h wl_egl_window_create; lib xkbcommon xkbcommon/xkbcommon.h xkb_context_new; lib x11 X11/Xlib.h XOpenDisplay; lib xcb xcb/xcb.h xcb_connect
lib vulkan vulkan/vulkan.h vkCreateInstance; lib egl EGL/egl.h eglGetDisplay; lib libdrm xf86drm.h drmOpen; lib libpipewire-0.3 pipewire/pipewire.h pw_init; lib dbus-1 dbus/dbus.h dbus_bus_get
lib fontconfig fontconfig/fontconfig.h FcInit; lib freetype2 ft2build.h main; lib xcursor X11/Xcursor/Xcursor.h XcursorLibraryLoadImage; lib xi X11/extensions/XInput2.h XIQueryVersion; lib xrandr X11/extensions/Xrandr.h XRRQueryExtension; lib libinput libinput.h libinput_unref; lib openssl openssl/ssl.h SSL_new; lib zlib zlib.h inflate
echo "$(pkg-config --list-all | wc -l) libraries have a .pc"
mkdir cm; cat > cm/CMakeLists.txt <<'C'
cmake_minimum_required(VERSION 3.20)
project(x C CXX)
find_package(X11 REQUIRED)
find_package(Vulkan REQUIRED)
find_package(ALSA REQUIRED)
find_package(Threads REQUIRED)
find_package(PkgConfig REQUIRED)
pkg_check_modules(WL REQUIRED IMPORTED_TARGET wayland-client)
add_executable(x x.cc)
target_link_libraries(x X11::X11 Vulkan::Vulkan ALSA::ALSA Threads::Threads PkgConfig::WL)
C
printf '#include <X11/Xlib.h>\n#include <vulkan/vulkan.h>\n#include <alsa/asoundlib.h>\n#include <wayland-client.h>\n#include <cstdio>\nint main(){std::printf("%%d\\n",(void*)XOpenDisplay&&(void*)vkCreateInstance&&(void*)snd_pcm_open&&(void*)wl_display_connect);}\n' > cm/x.cc
for g in Ninja "Unix Makefiles"; do rm -rf bd; cmake -S cm -B bd -G "$g" > cm.log 2>&1 && cmake --build bd >> cm.log 2>&1 && [ "$(bd/x)" = 1 ] && ok "CMake with $g" || { no "CMake with $g"; tail -25 cm.log; }; done
export PATH=/run/rust/bin:$PATH CARGO_HOME=/home/sam/.cargo
mkdir -p c/src; cat > c/Cargo.toml <<'C'
[package]
name = "c"
version = "0.1.0"
edition = "2021"
build = "build.rs"
[dependencies]
alsa-sys = "0.3"
libudev-sys = "0.1"
x11 = { version = "2", features = ["xlib"] }
wayland-sys = { version = "0.31", features = ["client"] }
[build-dependencies]
cc = "1"
cmake = "0.1"
C
echo 'fn main() { cc::Build::new().file("one.c").compile("one"); cc::Build::new().cpp(true).file("two.cc").compile("two"); }' > c/build.rs
echo 'int one(void) { return 1; }' > c/one.c; printf '#include <string>\nextern "C" int two() { return std::string("ab").size(); }\n' > c/two.cc
echo 'extern "C" { fn one() -> i32; fn two() -> i32; } fn main() { unsafe { println!("{} {} {}", one() + two(), !alsa_sys::snd_asoundlib_version().is_null(), !libudev_sys::udev_new().is_null()); } }' > c/src/main.rs
( cd c && cargo build --release > ../cargo.log 2>&1 && [ "$(target/release/c)" = "3 true true" ] ) && ok "a cargo project with C and C++ in it, and ALSA and libudev" || { no "cargo"; tail -40 cargo.log; }
[ $bad = 0 ] && echo "ALL RIGHT"; exit $bad

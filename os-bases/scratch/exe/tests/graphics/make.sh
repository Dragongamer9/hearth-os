#!/bin/bash
# make.sh TO   the test programs here and what they need, into the folder TO. Wants: mingw, gcc, glslangValidator, vkd3d-compiler, libvulkan-dev.
set -e; cd "$(dirname "$0")"; to=$1; g=x86_64-w64-mingw32; mkdir -p $to/inc $to/dlls
cp -r /usr/include/vulkan /usr/include/vk_video $to/inc/
for s in squares:squares.comp vert:triangle.vert frag:triangle.frag; do glslangValidator -V --target-env vulkan1.3 --vn ${s%%:*} -o $to/inc/${s%%:*}.h ${s##*:} >/dev/null; done
for p in vs ps; do vkd3d-compiler -x hlsl -b dxbc-tpf -p ${p}_4_0 -e $p -o $to/$p.o triangle.hlsl; { echo "static const unsigned char ${p}11[] = {"; od -An -v -tu1 $to/$p.o | sed 's/ \+\([0-9]\+\)/\1,/g'; echo '};'; } > $to/inc/${p}11.h; done
{ echo 'LIBRARY vulkan-1.dll'; echo EXPORTS; sed -n 's/^    named \(vk[A-Za-z0-9]*\)(.*/\1/p' ../../src/vulkan/calls.rs; echo vkCreateWin32SurfaceKHR; echo vkGetPhysicalDeviceWin32PresentationSupportKHR; } > $to/vulkan-1.def; $g-dlltool -d $to/vulkan-1.def -l $to/libvulkan-1.a
$g-gcc -O2 -I$to/inc -o $to/vk.exe vk.c -L$to -lvulkan-1; gcc -O2 -I$to/inc -o $to/vk-linux vk.c -lvulkan
$g-gcc -O2 -I$to/inc -o $to/d3d11.exe d3d11.c -ld3d11 -ldxgi; $g-gcc -O2 -o $to/d3d9.exe d3d9.c -ld3d9

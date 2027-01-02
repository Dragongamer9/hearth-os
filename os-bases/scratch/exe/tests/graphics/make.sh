#!/bin/bash
# make.sh TO   the test programs here and what they need, into the folder TO. Wants: mingw, gcc, glslangValidator, libvulkan-dev.
set -e; cd "$(dirname "$0")"; to=$1; g=x86_64-w64-mingw32; mkdir -p $to/inc $to/dlls
cp -r /usr/include/vulkan /usr/include/vk_video $to/inc/
for s in squares:squares.comp vert:triangle.vert frag:triangle.frag; do glslangValidator -V --target-env vulkan1.3 --vn ${s%%:*} -o $to/inc/${s%%:*}.h ${s##*:} >/dev/null; done
python3 -I shaders.py $to/inc/shaders.h
{ echo 'LIBRARY vulkan-1.dll'; echo EXPORTS; sed -n 's/^    named \(vk[A-Za-z0-9]*\)(.*/\1/p' ../../src/vulkan/calls.rs; echo vkCreateWin32SurfaceKHR; echo vkGetPhysicalDeviceWin32PresentationSupportKHR; } > $to/vulkan-1.def; $g-dlltool -d $to/vulkan-1.def -l $to/libvulkan-1.a
$g-gcc -O2 -w -I$to/inc -o $to/vk.exe vk.c -L$to -lvulkan-1; gcc -O2 -w -I$to/inc -o $to/vk-linux vk.c -lvulkan
$g-gcc -O2 -w -I$to/inc -o $to/d3d11.exe d3d11.c -ld3d11 -ldxgi; $g-gcc -O2 -w -o $to/d3d9.exe d3d9.c -ld3d9
$g-gcc -O2 -w -o $to/gl.exe gl.c -lopengl32 -lgdi32
$g-g++ -O2 -w -static -I$to/inc -o $to/d3d12.exe d3d12.cpp -ld3d12 -ldxgi

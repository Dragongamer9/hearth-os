#!/bin/bash
# make.sh TO   the test programs here and what they need, into the folder TO, and the same in 32 bit into TO/32. Wants: mingw (both), gcc,
# glslangValidator, libvulkan-dev.
set -e; cd "$(dirname "$0")"; to=$1; mkdir -p $to/inc $to/dlls $to/32/dlls
cp -r /usr/include/vulkan /usr/include/vk_video $to/inc/
for s in squares:squares.comp vert:triangle.vert frag:triangle.frag; do glslangValidator -V --target-env vulkan1.3 --vn ${s%%:*} -o $to/inc/${s%%:*}.h ${s##*:} >/dev/null; done
python3 -I shaders.py $to/inc/shaders.h
# (every structure in our lists against Khronos' own header, as a compiler for each kind of program lays it out)
python3 -I sizes.py ../../src/vulkan/narrow.rs $to/inc/vulkan $to
gcc -O2 -w -I$to/inc -o $to/vk-linux vk.c -lvulkan
# (a driver whose memory is far up, for 32 bit programs)
mkdir -p $to/far; gcc -O2 -w -shared -fPIC -fvisibility=hidden -I$to/inc -o $to/far/libfar.so far.c -lpthread
echo '{"file_format_version": "1.2.0", "layer": {"name": "VK_LAYER_TEST_far", "type": "GLOBAL", "library_path": "./libfar.so", "api_version": "1.3.0", "implementation_version": "1", "description": "memory far up", "device_extensions": [{"name": "VK_EXT_map_memory_placed", "spec_version": "1", "entrypoints": []}]}}' > $to/far/far.json
for g in x86_64-w64-mingw32 i686-w64-mingw32; do
  o=$to; k=""; [ $g = x86_64-w64-mingw32 ] || { o=$to/32; k="-k"; }
  $g-gcc -w -I$to/inc -c -o $o/sizes.o $to/sizes-$([ -z "$k" ] && echo 64 || echo 32).c
  python3 -I names.py ../../src/vulkan/calls.rs $k > $o/vulkan-1.def; $g-dlltool $k -d $o/vulkan-1.def -l $o/libvulkan-1.a
  $g-gcc -O2 -w -static-libgcc -I$to/inc -o $o/vk.exe vk.c -L$o -lvulkan-1
  $g-gcc -O2 -w -static-libgcc -I$to/inc -o $o/d3d11.exe d3d11.c -ld3d11 -ldxgi; $g-gcc -O2 -w -static-libgcc -o $o/d3d9.exe d3d9.c -ld3d9 -lgdi32; $g-gcc -O2 -w -static-libgcc -o $o/d3d8.exe d3d8.c
  $g-gcc -O2 -w -static-libgcc -I$to/inc -o $o/d3d10.exe d3d10.c -ldxgi; $g-gcc -O2 -w -static-libgcc -o $o/gl.exe gl.c -lopengl32 -lgdi32
  $g-g++ -O2 -w -static -I$to/inc -o $o/d3d12.exe d3d12.cpp -ld3d12 -ldxgi
done

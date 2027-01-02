#!/usr/bin/env python3
"""sizes.py narrow.rs vulkan-headers TO   two C files that only compile when every structure of ours that the headers have too is as big as they say, and
each thing that's an address in it is where we think."""
import glob, re, sys
heads = ''.join(open(f).read() for f in glob.glob(sys.argv[2] + '/vulkan_core.h') + glob.glob(sys.argv[2] + '/vulkan_win32.h'))
there, n = dict(re.findall(r'typedef struct (Vk\w+) \{(.*?)\} \1;', heads, re.S)), 0
out = {32: [], 64: []}
for small, big, f, name in re.findall(r'^    Z \{ small: (\d+), big: (\d+), f: &\[(.*)\] \}, // (\w+)$', open(sys.argv[1]).read(), re.M):
    if name not in there: continue
    n += 1
    for k, v in ((32, small), (64, big)): out[k].append(f'_Static_assert(sizeof({name}) == {v}, "{name} is another size");')
    # (the members that are an address, in their order, against ours that are. Ones within another structure are that one's own)
    ours = re.findall(r'\b([WXBPQLV])\((\d+), (\d+)(?:, (\d+))?', re.sub(r'U\(.*?\)\]\)', '', f))
    for line in there[name].splitlines():
        m = re.match(r'\s*(?:const\s+)?\w+\s*\*.*?(\w+);', line) or re.match(r'\s*(?:PFN_\w+|size_t|VkPhysicalDevice|VkDevice|VkQueue|VkCommandBuffer|VkInstance|HINSTANCE|HWND)\s+(\w+)(?:\[\w+\])?;', line)
        if not m: continue
        for k, i in ((32, 1), (64, 2)): out[k].append(f'_Static_assert({" || ".join(f"__builtin_offsetof({name}, {m[1]}) == {o[i]}" for o in ours) or 0}, "{name}.{m[1]} is somewhere else");')
for k in out: open(f'{sys.argv[3]}/sizes-{k}.c', 'w').write('#include <windows.h>\n#define VK_USE_PLATFORM_WIN32_KHR\n#include <vulkan/vulkan.h>\n' + '\n'.join(out[k]) + '\n')
assert n > 700, n
print(n, 'structures looked at')

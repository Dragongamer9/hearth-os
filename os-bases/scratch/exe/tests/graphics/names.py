#!/usr/bin/env python3
"""names.py calls.rs [-k]   what vulkan-1.dll has, for the linker. -k: for 32 bit programs, where a function's name has how many bytes it takes behind it."""
import re, sys
print('LIBRARY vulkan-1.dll\nEXPORTS')
all = re.findall(r'^    named (\w+)\(([^)]*)\)', open(sys.argv[1]).read(), re.M) + [('vkCreateWin32SurfaceKHR', 'a: usize, b: usize, c: Keeper, d: usize'), ('vkGetPhysicalDeviceWin32PresentationSupportKHR', 'a: usize, b: u32')]
for n, a in all: print(f'{n}@{sum(8 if t.endswith("u64") else 4 for t in a.split(", ") if t)}' if '-k' in sys.argv else n)

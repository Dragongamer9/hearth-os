#!/usr/bin/env python3
"""Writes src/vulkan/calls.rs: every function of Vulkan a Windows program can ask for, and what it's given.

    curl -O https://raw.githubusercontent.com/KhronosGroup/Vulkan-Docs/VERSION/xml/vk.xml
    python3 -I tools/vulkan.py vk.xml > src/vulkan/calls.rs
    python3 -I tools/vulkan.py vk.xml 32 > src/vulkan/narrow.rs      (what's another size in a 32 bit program)

Read from Khronos' own list (vk.xml, Apache-2.0 OR MIT). All that's needed of each thing given is how it travels: whole numbers of 8 or 4 bytes (or 2),
or one with a fraction. What's for another system's windows only (Wayland, X11, Android, Apple) is left out: a Windows program has no use for it."""
import re, sys
import xml.etree.ElementTree as ET

root = ET.parse(sys.argv[1]).getroot()
ours = lambda e: 'vulkan' in e.get('api', e.get('supported', 'vulkan')).split(',')
types = {}
for t in root.iter('type'):
    n = t.get('name') or t.findtext('name') or t.findtext('proto/name')
    if n and ours(t): types.setdefault(n, t)
PLAIN = {'float': 'f32', 'uint32_t': 'u32', 'int32_t': 'i32', 'int': 'i32', 'uint16_t': 'u16', 'uint64_t': 'u64', 'size_t': 'usize', 'VkBool32': 'u32', 'HANDLE': 'usize', 'HINSTANCE': 'usize', 'HWND': 'usize', 'PFN_vkVoidFunction': 'usize'}

def way(kind):
    if kind in PLAIN: return PLAIN[kind]
    t = types.get(kind)
    c = t.get('category') if t is not None else None
    if c == 'funcpointer': return 'usize'
    if c == 'handle' and t.get('alias'): return way(t.get('alias'))
    # (a card, a queue and the like are addresses; everything else is a number of 8 bytes everywhere)
    if c == 'handle': return 'usize' if t.findtext('type') == 'VK_DEFINE_HANDLE' else 'u64'
    if c == 'enum': return 'u64' if t.get('bitwidth') == '64' else 'u32'
    if c in ('bitmask', 'basetype'):
        if t.get('alias'): return way(t.get('alias'))
        under = (t.findtext('type') or '')
        if under in ('VkFlags', 'VkFlags64'): return 'u64' if under == 'VkFlags64' else 'u32'
        if not under: sys.exit(f'{kind}: what is it?')
        return way(under)
    sys.exit(f'{kind or ET.tostring(t) if t is not None else kind} ({c}): how does it travel?')

commands, alias = {}, {}
for c in root.find('commands'):
    if not ours(c): continue
    if c.get('alias'): alias[c.get('name')] = c.get('alias'); continue
    commands[c.find('proto').findtext('name')] = c

# Who asks for what: the ones Windows' own vulkan-1.dll has by name, and those only to be had by asking for them.
named, asked, left = set(), set(), []
WINDOW = {'VK_KHR_surface', 'VK_KHR_swapchain', 'VK_KHR_display', 'VK_KHR_display_swapchain', 'VK_KHR_get_surface_capabilities2'}
for f in root.iter('feature'):
    if ours(f): named |= {c.get('name') for r in f.findall('require') if ours(r) for c in r.findall('command')}
for e in root.find('extensions'):
    if not ours(e): continue
    if e.get('platform') not in (None, 'provisional'): left.append(e.get('name')); continue
    here = {c.get('name') for r in e.findall('require') if ours(r) for c in r.findall('command')}
    asked |= here
    if e.get('name') in WINDOW: named |= here

if len(sys.argv) > 2: exec(open(__file__.replace('vulkan.py', 'narrow.py')).read()); sys.exit()

version = next(re.sub(r'\D', '', d.find('name').tail) for d in root.iter('type') if d.get('category') == 'define' and ours(d) and d.findtext('name') == 'VK_HEADER_VERSION')
print(f'''//! Every function of Vulkan (1.4.{version}), and how what it's given travels. Made by tools/vulkan.py from Khronos' vk.xml
//! (Copyright 2015-2026 The Khronos Group Inc., Apache-2.0 OR MIT): not changed by hand.
//! `named`: one vulkan-1.dll itself has; `asked`: only to be had from vkGetInstanceProcAddr and vkGetDeviceProcAddr.

use super::*;

calls! {{''')
for n in sorted(named | asked):
    c = commands.get(n, commands.get(alias.get(n)))
    if c is None: sys.exit(f'{n} is in no list')
    given = []
    for i, p in enumerate(q for q in c.findall('param') if ours(q)):
        text = ''.join(p.itertext())
        kind = p.findtext('type')
        given.append(f'a{i}: ' + ('Keeper' if kind == 'VkAllocationCallbacks' else 'usize' if '*' in text or '[' in text else way(kind)))
    proto = c.find('proto')
    back = proto.findtext('type')
    back = 'usize' if '*' in ''.join(proto.itertext()) else '()' if back == 'void' else 'i32' if back == 'VkResult' else way(back)
    print(f"    {'named' if n in named else 'asked'} {n}({', '.join(given)}) -> {back};")
print('}')

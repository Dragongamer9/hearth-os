"""The second half of vulkan.py: how each structure of Vulkan's is laid out in a 32 bit program and in ours, and what of each function has to be written
over. Only structures that differ are in it: those with an address in them, which nearly all have (pNext). Run by vulkan.py, which has read the list."""
CONST = {e.get('name'): int(e.get('value'), 0) for b in root.iter('enums') for e in b.findall('enum') if (e.get('value') or '').isdigit()}
VALUE = dict(CONST)
for b in root.iter('enums'):
    for e in b.findall('enum'):
        if re.fullmatch(r'-?(0x)?[0-9a-fA-F]+', e.get('value') or ''): VALUE[e.get('name')] = int(e.get('value'), 0)
def more(e, number):
    for r in e.findall('require'):
        for v in r.findall('enum'):
            if v.get('extends') is None or not ours(v): continue
            if v.get('offset'): VALUE[v.get('name')] = (1000000000 + (int(v.get('extnumber') or number) - 1) * 1000 + int(v.get('offset'))) * (-1 if v.get('dir') else 1)
            elif v.get('value'): VALUE[v.get('name')] = int(v.get('value'), 0)
for f in root.iter('feature'): more(f, 0)
for e in root.find('extensions'): more(e, e.get('number'))

SIZE = {'u8': 1, 'i8': 1, 'u16': 2, 'u32': 4, 'i32': 4, 'f32': 4, 'u64': 8, 'i64': 8, 'f64': 8}
BASE = {'uint8_t': 'u8', 'int8_t': 'i8', 'char': 'u8', 'int16_t': 'u16', 'int64_t': 'i64', 'double': 'f64'}
class No(Exception): pass

def real(n):
    while types.get(n) is not None and types[n].get('alias'): n = types[n].get('alias')
    return n
def whole(n): return types.get(n) is not None and types[n].get('category') in ('struct', 'union')
def plain(n):
    w = BASE.get(n)
    if w is None:
        t = types.get(n)
        if n not in PLAIN and (t is None or t.get('category') is None): raise No(n)
        try: w = way(n)
        except SystemExit as e: raise No(str(e))
    return w
done = {}
class Member: pass
def layout(n):
    """(its size and how it's aligned here, the same there, its members)"""
    n = real(n)
    if n in done:
        if isinstance(done[n], str): raise No(done[n])
        return done[n]
    done[n] = f'something in {n}'
    t, all = types[n], []
    union = t.get('category') == 'union'
    at, top, size, bits = [0, 0], [1, 1], [0, 0], 0
    for m in t.findall('member'):
        if not ours(m): continue
        x = Member()
        text = ''.join(''.join(c.itertext()) if c.tag != 'comment' else '' for c in [m] if c.tag == 'member') if m.find('comment') is None else ''.join((m.text or '', *(''.join(c.itertext()) * (c.tag != 'comment') + (c.tail or '') for c in m)))
        x.name, x.kind, x.depth, x.const = m.findtext('name'), real(m.findtext('type')), text.count('*'), text.strip().startswith('const')
        x.len, x.selector, x.selection = (m.get('altlen') or m.get('len') or '').split(','), m.get('selector'), (m.get('selection') or '').split(',')
        x.values = m.get('values')
        after = text.split(x.name, 1)[1]
        x.n = 1
        for a in re.findall(r'\[\s*(\w+)\s*\]', after): x.n *= int(a) if a.isdigit() else CONST[a]
        bit = re.search(r':\s*(\d+)', after)
        if x.depth: one = [(4, 4), (8, 8)]
        elif whole(x.kind): l = layout(x.kind); one = [l[0], l[1]]
        else:
            w = plain(x.kind)
            one = [(4, 4), (8, 8)] if w == 'usize' else [(SIZE[w], SIZE[w])] * 2
        if bit:
            # (parts of one number: a new one begins when the last is full)
            if bits and bits + int(bit[1]) <= 32: bits += int(bit[1]); continue
            bits = int(bit[1])
        else: bits = 0
        x.at, x.one = [0, 0], one
        for k in (0, 1):
            s, a = one[k]
            at[k] = 0 if union else -(-at[k] // a) * a
            x.at[k] = at[k]; at[k] += s * x.n
            top[k], size[k] = max(top[k], a), max(size[k], at[k])
        all.append(x)
    done[n] = ((-(-size[0] // top[0]) * top[0], top[0]), (-(-size[1] // top[1]) * top[1], top[1]), all)
    return done[n]

def words(x): return x.depth > 0 or (not whole(x.kind) and plain(x.kind) == 'usize')
memo = {}
def same(n):
    n = real(n)
    if n not in memo: memo[n] = all(not words(x) and (not whole(x.kind) or same(x.kind)) for x in layout(n)[2])
    return memo[n]

table, order, back = {}, [], []
def index(n):
    n = real(n)
    if n in table: return table[n]
    fields(n)           # (first those in it, so that a table that can't be made leaves nothing behind)
    table[n] = len(order); order.append(n)
    return table[n]
made = {}
def count(x, all, owner):
    l = x.len[0]
    if l in ('', '1', 'null-terminated'): return 'N(1)'
    for y in all:
        if y.name == l: return f'M({y.at[0]})'
    raise No(f'{owner}.{x.name}: how many? {x.len}')
def field(x, all, owner, base=(0, 0)):
    a, b = base[0] + x.at[0], base[1] + x.at[1]
    if x.name == 'pNext': return f'X({a}, {b})'
    if x.depth == 0:
        if not whole(x.kind):
            w = plain(x.kind)
            if types.get(x.kind) is not None and types[x.kind].get('category') == 'funcpointer': return f'B({a}, {b})'
            return f'W({a}, {b}, {x.n})' if w == 'usize' else ('K', a, b, SIZE[w] * x.n)
        if same(x.kind): return ('K', a, b, layout(x.kind)[0][0] * x.n)
        if types[x.kind].get('category') == 'union':
            if not x.selector:
                # (an address of the card's, of 8 bytes, or one of the program's in the same place: what's left of the 8 is up to who wrote it)
                if x.kind.startswith('VkDeviceOrHostAddress'): return ('K', a, b, 8)
                raise No(f'{owner}.{x.name}: which of them?')
            by = next(y for y in all if y.name == x.selector)
            ways = []
            for y in layout(x.kind)[2]:
                f = field(y, [], x.kind, (a, b))
                ways.append(f"(&[{', '.join(str(VALUE[v]) for v in y.selection)}], {f if isinstance(f, str) else 'K(%d, %d, %d)' % f[1:]})")
            return f"U({by.at[0]}, &[{', '.join(ways)}])"
        return f'S({a}, {b}, {index(x.kind)}, {x.n})'
    if x.depth == 1:
        if x.kind == 'VkAllocationCallbacks' or x.kind == 'void' or not whole(x.kind) and not words_of(x.kind) or whole(x.kind) and same(x.kind): return f'W({a}, {b}, 1)'
        if not whole(x.kind): return f'L({a}, {b}, {count(x, all, owner)})'
        if not x.const: back.append(f'{owner}.{x.name}')
        return f"{'P' if x.const else 'Q'}({a}, {b}, {index(x.kind)}, {count(x, all, owner)})"
    if x.kind in ('void', 'char') or whole(x.kind) and same(x.kind): return f'L({a}, {b}, {count(x, all, owner)})'
    return f'V({a}, {b}, {index(x.kind)}, {count(x, all, owner)})'
def words_of(kind): return plain(kind) == 'usize'
def fields(n):
    if n in made: return made[n]
    out, all = [], layout(n)[2]
    for x in all:
        f = field(x, all, n)
        if isinstance(f, str): out.append(f); continue
        last = out[-1] if out else None
        if isinstance(last, tuple) and f[1] - last[1] == f[2] - last[2]: out[-1] = ('K', last[1], last[2], f[1] + f[3] - last[1])
        else: out.append(f)
    made[n] = [f if isinstance(f, str) else 'K(%d, %d, %d)' % f[1:] for f in out]
    return made[n]

# (the old way to be told of mistakes takes more at once than we can hand on to a 32 bit program: debug_utils took its place long ago)
REFUSED = {'VK_EXT_debug_report': 'its callback'}

# Which there are: everything a feature or an extension that isn't another system's names, and what Windows' own windows need.
not_here, want = dict(REFUSED), []
for f in root.iter('feature'):
    if ours(f): want += [t.get('name') for r in f.findall('require') if ours(r) for t in r.findall('type')]
for e in root.find('extensions'):
    if ours(e) and (e.get('platform') in (None, 'provisional') or e.get('name') == 'VK_KHR_win32_surface'):
        for r in e.findall('require'):
            if not ours(r): continue
            for t in r.findall('type'):
                n = t.get('name')
                if not whole(real(n)) or types[real(n)].get('category') == 'union': continue
                want.append(n)
                try: same(n) or index(n)
                except No as no: not_here.setdefault(e.get('name'), str(no))
for n in want:
    try:
        if whole(real(n)) and types[real(n)].get('category') == 'struct' and not same(n): index(n)
    except No as no: print(f'{n} left out: {no}', file=sys.stderr)
for n, why in not_here.items(): print(f'{n} left out: {why}', file=sys.stderr)

def call(n):
    c = commands.get(n, commands.get(alias.get(n)))
    given, slot, where, all = [], 0, {}, [p for p in c.findall('param') if ours(p)]
    for p in all:
        text, kind = ''.join(p.itertext()), real(p.findtext('type'))
        where[p.findtext('name')] = (slot, '*' in text, kind)
        slot += 2 if '*' not in text and '[' not in text and way(kind) == 'u64' else 1
    def many(p):
        l = (p.get('altlen') or p.get('len') or '').split(',')[0]
        if l in ('', '1', 'null-terminated'): return 'N(1)'
        if '->' in l:
            o, m = l.split('->'); s = where[o]
            return f"I({s[0]}, {next(y.at[0] for y in layout(s[2])[2] if y.name == m)})"
        if l not in where: raise No(f'{n}: how many? {l}')
        return f"{'T' if where[l][1] else 'A'}({where[l][0]})"
    for p in all:
        text, kind = ''.join(p.itertext()), real(p.findtext('type'))
        depth = text.count('*') + text.count('[')
        if not depth: w = way(kind); given.append({'u64': 'Eight', 'usize': 'Word'}.get(w, 'Four')); continue
        if depth == 1 and (kind == 'void' or whole(kind) and same(kind) or not whole(kind) and not words_of(kind)): given.append('Word'); continue
        const = text.strip().startswith('const')
        if depth == 2 and (kind in ('void', 'char') or same(kind)) or not whole(kind): given.append(f"{'Words' if const else 'OutWords'}({many(p)})"); continue
        if depth == 2: raise No(f'{n}: {text}')
        given.append(f"{'In' if const else 'Out'}({index(kind)}, {many(p)})")
    proto = c.find('proto')
    b = proto.findtext('type')
    gives = 'Call' if b == 'PFN_vkVoidFunction' else 'Word' if '*' in ''.join(proto.itertext()) else 'None' if b == 'void' else {'u64': 'Eight', 'usize': 'Word'}.get(way(b), 'Four')
    return f'C {{ name: "{n}", takes: &[{", ".join(given)}], gives: {gives}, slots: {slot} }}'

calls = []
for n in sorted(named | asked | {'vkCreateWin32SurfaceKHR', 'vkGetPhysicalDeviceWin32PresentationSupportKHR'}):
    try: calls.append(call(n))
    except No as no: print(f'{n} left out: {no}', file=sys.stderr)
print('written back from deep inside:', back, file=sys.stderr)
kinds = sorted((VALUE[layout(n)[2][0].values], table[n]) for n in order if layout(n)[2][0].values)
print('''//! Vulkan's structures in a 32 bit program and in ours, and what of each function is written over. Made by tools/vulkan.py (and narrow.py) from Khronos'
//! vk.xml (Copyright 2015-2026 The Khronos Group Inc., Apache-2.0 OR MIT): not changed by hand. What the letters mean is in small.rs.

use super::small::{Call as C, Field::*, Many::*, Takes::*, Struct as Z};
''')
index('VkAllocationCallbacks')
print('/// What a program is told of mistakes.\npub const SAID: u16 = %d;' % index('VkDebugUtilsMessengerCallbackDataEXT'))
print(f'/// Extensions with something in them we can\'t write over yet: not offered to a 32 bit program.\npub const NOT_HERE: &[&str] = &[{", ".join(chr(34) + n + chr(34) for n in sorted(not_here))}];')
print(f'/// Each structure\'s own number (sType), and where it is below.\npub const KINDS: &[(u32, u16)] = &[{", ".join(f"({a}, {b})" for a, b in kinds)}];')
print('pub static STRUCTS: &[Z] = &[')
for n in order: l = layout(n); print(f'    Z {{ small: {l[0][0]}, big: {l[1][0]}, f: &[{", ".join(fields(n))}] }}, // {n}')
print('];\npub static CALLS: &[C] = &[')
for c in calls: print(f'    {c},')
print('];')

#!/usr/bin/env python3
"""The two small shaders of the Direct3D 10 to 12 tests, put together by hand (there's no free program that makes them where the tests run), as
Microsoft's d3d11TokenizedProgramFormat.hpp and "DXBC" files have them. In words:

    cbuffer C : register(b0) { float4 tint; };
    struct V { float4 at : SV_Position; float4 color : COLOR; };
    V vs(float4 at : POSITION, float4 color : COLOR) { V v; v.at = at; v.color = color; return v; }
    float4 ps(V v) : SV_Target { return v.color * tint; }"""
import struct, sys

def words(*w): return struct.pack(f'<{len(w)}I', *w)
def signature(*rows):       # (name, what it is to the system, where, which of its four parts, of those how many are used)
    names, head = b'', b''
    for name, system, where, mask, used in rows:
        head += words(8 + 24 * len(rows) + len(names), 0, system, 3, where, mask | used << 8)
        names += name.encode() + b'\0'
    return words(len(rows), 8) + head + names + b'\xab' * (-len(names) % 4)
def made(kind, code, into, out):
    parts = [(b'ISGN', into), (b'OSGN', out), (b'SHDR', words(kind, len(code) + 2, *code))]
    at, where, body = 32 + 4 * len(parts), [], b''
    for n, d in parts: where.append(at + len(body)); body += n + words(len(d)) + d
    # (a sum over it all goes where the zeros are: only Microsoft's own look at it)
    return b'DXBC' + bytes(16) + words(1, at + len(body), len(parts), *where) + body

ALL = 15
vs = made(0x10040, [0x300005f, 0x1010f2, 0, 0x300005f, 0x1010f2, 1, 0x4000067, 0x1020f2, 0, 1, 0x3000065, 0x1020f2, 1,     # v0, v1, o0 (where), o1
                    0x5000036, 0x1020f2, 0, 0x101e46, 0, 0x5000036, 0x1020f2, 1, 0x101e46, 1, 0x100003e],                  # mov o0, v0; mov o1, v1; ret
          signature(('POSITION', 0, 0, ALL, ALL), ('COLOR', 0, 1, ALL, ALL)), signature(('SV_Position', 1, 0, ALL, 0), ('COLOR', 0, 1, ALL, 0)))
ps = made(0x40, [0x4000059, 0x208e46, 0, 1, 0x3001062, 0x1010f2, 1, 0x3000065, 0x1020f2, 0,                                # cb0[1], v1, o0
                 0x8000038, 0x1020f2, 0, 0x101e46, 1, 0x208e46, 0, 0, 0x100003e],                                          # mul o0, v1, cb0[0]; ret
          signature(('SV_Position', 1, 0, ALL, 0), ('COLOR', 0, 1, ALL, ALL)), signature(('SV_Target', 0, 0, ALL, 0)))
with open(sys.argv[1], 'w') as f:
    for n, d in (('vs11', vs), ('ps11', ps)): print(f'static const unsigned char {n}[] = {{{", ".join(map(str, d))}}};', file=f)

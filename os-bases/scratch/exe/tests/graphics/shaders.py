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
    rest = words(1, at + len(body), len(parts), *where) + body
    return b'DXBC' + summed(rest) + rest
def summed(d):
    """The sum over the rest of it: MD5 (RFC 1321), but how long it is goes at the beginning and the end of the last piece. Microsoft's own and newer DXVKs look at it."""
    import math
    K, R = [int(abs(math.sin(i + 1)) * 2**32) & 0xffffffff for i in range(64)], ([7, 12, 17, 22] * 4 + [5, 9, 14, 20] * 4 + [4, 11, 16, 23] * 4 + [6, 10, 15, 21] * 4)
    bits, left = len(d) * 8, d[len(d) - len(d) % 64:]
    end = left + b'\x80'
    last = struct.pack('<I', (bits >> 2 | 1) & 0xffffffff)
    end = end + bytes(64 - len(end)) + struct.pack('<I', bits) + bytes(56) + last if len(left) >= 56 else struct.pack('<I', bits) + end + bytes(56 - len(end)) + last
    d, h = d[:len(d) - len(left)] + end, [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476]
    for o in range(0, len(d), 64):
        m, (a, b, c, e) = struct.unpack('<16I', d[o:o + 64]), h
        for i in range(64):
            f, g = ((b & c | ~b & e, i), (e & b | ~e & c, (5 * i + 1) % 16), (b ^ c ^ e, (3 * i + 5) % 16), (c ^ (b | ~e & 0xffffffff), 7 * i % 16))[i // 16]
            f = (f + a + K[i] + m[g]) & 0xffffffff
            a, e, c, b = e, c, b, (b + (f << R[i] | f >> 32 - R[i])) & 0xffffffff
        h = [(x + y) & 0xffffffff for x, y in zip(h, (a, b, c, e))]
    return struct.pack('<4I', *h)

ALL = 15
vs = made(0x10040, [0x300005f, 0x1010f2, 0, 0x300005f, 0x1010f2, 1, 0x4000067, 0x1020f2, 0, 1, 0x3000065, 0x1020f2, 1,     # v0, v1, o0 (where), o1
                    0x5000036, 0x1020f2, 0, 0x101e46, 0, 0x5000036, 0x1020f2, 1, 0x101e46, 1, 0x100003e],                  # mov o0, v0; mov o1, v1; ret
          signature(('POSITION', 0, 0, ALL, ALL), ('COLOR', 0, 1, ALL, ALL)), signature(('SV_Position', 1, 0, ALL, 0), ('COLOR', 0, 1, ALL, 0)))
ps = made(0x40, [0x4000059, 0x208e46, 0, 1, 0x3001062, 0x1010f2, 1, 0x3000065, 0x1020f2, 0,                                # cb0[1], v1, o0
                 0x8000038, 0x1020f2, 0, 0x101e46, 1, 0x208e46, 0, 0, 0x100003e],                                          # mul o0, v1, cb0[0]; ret
          signature(('SV_Position', 1, 0, ALL, 0), ('COLOR', 0, 1, ALL, ALL)), signature(('SV_Target', 0, 0, ALL, 0)))
with open(sys.argv[1], 'w') as f:
    for n, d in (('vs11', vs), ('ps11', ps)): print(f'static const unsigned char {n}[] = {{{", ".join(map(str, d))}}};', file=f)

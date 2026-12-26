#!/usr/bin/env python3
"""Signs in the way the login screen does (PAM's "greetd"), with a password: what it's told, and whether it's let in."""
import ctypes, sys
from ctypes import POINTER, CFUNCTYPE, Structure, c_char_p, c_int, c_void_p, cast
pam, libc = ctypes.CDLL('libpam.so.0'), ctypes.CDLL(None)
libc.calloc.restype = libc.strdup.restype = c_void_p
class Msg(Structure): _fields_ = [('style', c_int), ('msg', c_char_p)]
class Resp(Structure): _fields_ = [('resp', c_void_p), ('code', c_int)]
CONV = CFUNCTYPE(c_int, c_int, POINTER(POINTER(Msg)), POINTER(POINTER(Resp)), c_void_p)
class Conv(Structure): _fields_ = [('conv', CONV), ('data', c_void_p)]
@CONV
def conv(n, msgs, resp, _):
    r = cast(libc.calloc(n, ctypes.sizeof(Resp)), POINTER(Resp))
    for i in range(n):
        m = msgs[i].contents
        if m.style in (1, 2): r[i].resp = libc.strdup(sys.argv[2].encode())
        else: print('TOLD:', m.msg.decode())
    resp[0] = r
    return 0
h = c_void_p(); c = Conv(conv, None)
pam.pam_start(b'greetd', sys.argv[1].encode(), ctypes.byref(c), ctypes.byref(h))
r = pam.pam_authenticate(h, 0) or pam.pam_acct_mgmt(h, 0)
print('LET-IN' if r == 0 else 'NOT-LET-IN')

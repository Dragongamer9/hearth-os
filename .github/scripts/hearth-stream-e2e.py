#!/usr/bin/env python3
"""hearth-stream.yml's end-to-end check: a stand-in player against the real hearth-stream-host on a headless desktop
(sway). It says hello, takes the Ready, opens the picture's way with hello datagrams, collects the pictures for a few
seconds, presses a key and a controller button, asks for a whole picture, then says Bye. The pictures it got are
written as one H.264/HEVC stream for GStreamer to decode afterwards. Prints ::error / ::notice annotations.

python3 hearth-stream-e2e.py PORT OUT_FILE"""
import json, socket, struct, sys, threading, time

port, out = int(sys.argv[1]), sys.argv[2]
HEADER = 26


def send(s, m):
    b = json.dumps(m).encode()
    s.sendall(struct.pack('>I', len(b)) + b)


def recv(s):
    n = b''
    while len(n) < 4:
        c = s.recv(4 - len(n))
        if not c:
            raise EOFError
        n += c
    (ln,) = struct.unpack('>I', n)
    b = b''
    while len(b) < ln:
        c = s.recv(ln - len(b))
        if not c:
            raise EOFError
        b += c
    return json.loads(b)


def err(t, m):
    print('::error title=%s::%s' % (t, m))


ctl = None
for _ in range(100):
    try:
        ctl = socket.create_connection(('127.0.0.1', port), timeout=5)
        break
    except OSError:
        time.sleep(0.1)
if ctl is None:
    err('e2e', 'the host never listened on %d' % port); sys.exit(1)
ctl.settimeout(30)
send(ctl, {'t': 'hello', 'v': 1, 'name': 'ci-player', 'width': 1280, 'height': 720, 'fps': 30, 'kbps': 8000,
           'codecs': ['hevc', 'h264'], 'channels': 2})
ready = recv(ctl)
print('::notice title=host said::%s' % json.dumps(ready))
if ready.get('t') != 'ready':
    err('e2e', 'no Ready: %s' % ready); sys.exit(1)

v = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
v.bind(('127.0.0.1', 0))
v.settimeout(0.5)
hello = b'HS\x03' + bytes(HEADER - 3)
stop = False


def keep_open():
    while not stop:
        v.sendto(hello, ('127.0.0.1', port + 9))
        time.sleep(0.5)


threading.Thread(target=keep_open, daemon=True).start()
frames, keys, got = {}, set(), 0
done = []
fails = []


def control_in():
    while True:
        try:
            m = recv(ctl)
        except Exception:  # noqa: BLE001
            return
        if m.get('t') == 'fail':
            fails.append(m)


threading.Thread(target=control_in, daemon=True).start()
t0 = time.time()
sent_input = False
while time.time() - t0 < 8:
    try:
        d, _ = v.recvfrom(4096)
    except socket.timeout:
        continue
    if len(d) < HEADER or d[:2] != b'HS' or d[2] != 1:
        continue
    got += 1
    frame, = struct.unpack('>I', d[4:8])
    block, blocks, idx, k, m = d[8], d[9], d[10], d[11], d[12]
    ln, = struct.unpack('>I', d[14:18])
    f = frames.setdefault(frame, {'len': ln, 'blocks': blocks, 'parts': {}, 'key': d[3] & 1})
    if idx < k:
        f['parts'][(block, idx)] = (k, d[HEADER:])
    if time.time() - t0 > 2 and not sent_input:
        sent_input = True
        send(ctl, {'t': 'keyframe'})
        send(ctl, {'t': 'key', 'code': 30, 'down': True})
        send(ctl, {'t': 'key', 'code': 30, 'down': False})
        send(ctl, {'t': 'pad', 'buttons': 0x1000, 'lt': 0, 'rt': 0, 'lx': 0, 'ly': 0, 'rx': 0, 'ry': 0})
        send(ctl, {'t': 'stats', 'frames': len(frames), 'lost': 0, 'kbps': 0})
stop = True
send(ctl, {'t': 'bye'})

# Whole frames (all data shards arrived; nothing is lost on this machine), in order, as one stream.
stream = bytearray()
whole = 0
for n in sorted(frames):
    f = frames[n]
    ks = {}
    for (b, i), (k, data) in f['parts'].items():
        ks[b] = k
    if len(ks) != f['blocks'] or sum(ks.values()) != len(f['parts']):
        continue
    data = b''.join(f['parts'][(b, i)][1] for b in range(f['blocks']) for i in range(ks[b]))
    stream += data[:f['len']]
    whole += 1
    if f['key']:
        keys.add(n)
open(out, 'wb').write(stream)
print('::notice title=pictures::%d datagrams, %d whole pictures (%d whole ones), %d bytes, %d keyframes; control said: %s'
      % (got, len(frames), whole, len(stream), len(keys), json.dumps(fails)[:400]))
ok = True
if whole < 60:
    err('e2e', 'only %d whole pictures in 8 seconds at 30 fps' % whole); ok = False
if len(keys) < 2:
    err('e2e', 'the keyframe asked for never came (%d keyframes)' % len(keys)); ok = False
sys.exit(0 if ok else 1)

"""What the desktop says to Settings, or a change asked for:  ask.py [JSON]"""
import glob, json, socket, sys, time
def line(o):
    s = socket.socket(socket.AF_UNIX); s.settimeout(20); s.connect(glob.glob('/run/user/1000/brackhorn-*.settings')[0]); s.sendall((json.dumps(o) + '\n').encode()); return s
if len(sys.argv) > 1:
    s = line(json.loads(sys.argv[1])); s.settimeout(1)
    try: print(s.recv(9999).decode().strip())
    except TimeoutError: pass
    time.sleep(3)
d = json.loads(line({'watch': True}).makefile().readline())
for s in d['screens']: print(s['name'], s['mode'], 'x%s' % s['scale'], s['rect'], len(s['modes']), 'modes: ' + ' '.join(s['modes'][:6]), 'trial' if d['trial'] else 'kept')

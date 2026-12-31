"""Settings' System, Sound, Network and Bluetooth pages as Settings itself asks for them (hearth-pc-panel), inside the virtual PC: opens PAGE,
does what's in the list of messages one after another, and says each row that's then on the page.   brackhorn_panel.py PAGE '[{"id": ...}, ...]'"""
import json, os, queue, subprocess, sys, threading
p = subprocess.Popen(['python3', '/usr/share/nimbus/desktop/shell/hearth-pc-panel', sys.argv[1]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
q = queue.Queue()
threading.Thread(target=lambda: [q.put(json.loads(l)) for l in p.stdout], daemon=True).start()
page, heard = None, 0


def listen(t):
    """What it says until it has been quiet for T seconds."""
    global page, heard
    while True:
        try: m = q.get(timeout=t)
        except queue.Empty: return
        if m['is'] == 'page': page = m; t = min(t, 3)
        elif m['is'] == 'meter': heard += 1
        else: print(json.dumps(m))


listen(20)
for m in json.loads(sys.argv[2]) if len(sys.argv) > 2 else []:
    p.stdin.write(json.dumps(m) + '\n'); p.stdin.flush(); listen(6)
for b in (page or {}).get('blocks', []):
    for r in b.get('card', []):
        print('%s | %s | %s' % (r['title'], r['sub'], ' '.join('%s=%s' % (c['id'] or c['kind'], c.get('on', c.get('names', [''])[c['at']] if c.get('names') and c.get('at') is not None else c.get('says', c.get('text', '')))) for c in r['controls'])))
print('meter moved' if heard else 'meter still')
p.stdin.close()
try: print('ended with %s' % p.wait(8))
except subprocess.TimeoutExpired: print("didn't end"); p.kill()

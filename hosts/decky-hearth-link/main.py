"""Hearth Link's Decky backend (docs/HEARTH-LINK-PLUGIN.md): your Hearth devices, game copies between them, Hearth
Storage and pairing, in Steam Game Mode's Quick Access.

Runs as you (no root flag) inside Decky Loader and only talks to Hearth Link on this device: the service's own socket,
<runtime dir>/hearth-link/link.sock (hosts/hearth-link ipc.rs; one JSON line each way, the folder 0700 and the socket
this user's, the other end checked to be this user too). Only the commands in CALLS are ever sent, each with only its
checked arguments (the rest dropped); nothing that unpairs, deletes or shows a password is in it (those stay in
Settings > Hearth Link). The one setting it changes is saves that follow you (storage.saves.set, sent as Hearth Link's
storage.set with only savesFollow).

The sync switches (Decky plugins, Hearth settings) are this device's own, start off and live in link_sync.py. The status the panel gets is cut short (short()): never the device's ticket,
its relay, its settings or addresses.

When Hearth Link isn't running, the panel gets {'running': False, ...} and the last status it saw (last.json, the same
short form), read only. 'Start Hearth Link' asks systemd for your own hearth-link.service, nothing else.
Nothing is sent anywhere else; the log gets command names and reasons, never codes, ids or paths.
"""
import asyncio
import json
import os
import pwd
import re
import shutil
import socket
import stat
import struct
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import link_sync  # noqa: E402
hio = link_sync.hio  # hearth_settings_io, the safe settings writer (docs/SETTINGS-PERSISTENCE.md)

try:
    import decky  # provided by Decky Loader
except ImportError:  # tests
    decky = None

# Hearth OS only, and the load mark for plugin updates (hosts/decky-shared/hearth_only.py, docs/PLUGIN-UPDATES.md):
# next to main.py when packed, in hosts/decky-shared in the repo.
import sys as _sys  # noqa: E402
_here = os.path.dirname(os.path.abspath(__file__))
for _p in (os.path.join(_here, '..', 'decky-shared'), _here):
    if _p not in _sys.path:
        _sys.path.insert(0, _p)
import hearth_only  # noqa: E402

PROGRAM = '/usr/bin/hearth-link'
UNIT = 'hearth-link.service'
NOT_RUNNING = "Hearth Link isn't running on this device"
NOT_ALLOWED = "That isn't something the Hearth Link plugin asks"
MAX_ANSWER = 8 * 1024 * 1024
MAX_PLUGIN_ANSWER = 72 * 1024 * 1024                 # decky.fetch: a plugin's files as base64 (40 MiB at most)
SYNC_EVERY = 30                                      # seconds between sync rounds while a switch is on

PEER = re.compile(r'^[0-9a-f]{64}$')                 # a device id (hearth-link discovery.rs: 64 hex digits)
HEXID = re.compile(r'^[0-9a-f]{8,64}$')              # transfer and offer ids (crate::hex of random bytes)
LAN_CODE = re.compile(r'^[0-9]{6}$')                 # pair.rs: a 6-digit code
NET_CODE = re.compile(r'^[A-Za-z0-9 -]{4,24}$')      # shortcode.rs: letters and digits, typed with spaces or dashes


def log(msg):
    if decky:
        decky.logger.info(msg)


def home():
    if decky and getattr(decky, 'DECKY_USER_HOME', None):
        return decky.DECKY_USER_HOME
    return os.environ.get('HOME') or os.path.expanduser('~')


def settings_dir():
    d = getattr(decky, 'DECKY_PLUGIN_SETTINGS_DIR', None) if decky else None
    return d or os.path.join(home(), '.config', 'decky-hearth-link')


def runtime_dir():
    d = os.environ.get('XDG_RUNTIME_DIR')
    if d:
        return d
    try:
        uid = pwd.getpwnam(os.path.basename(home())).pw_uid if os.getuid() == 0 else os.getuid()
    except KeyError:
        uid = os.getuid()
    return '/run/user/%d' % uid


def socket_path():
    return os.environ.get('HEARTH_LINK_SOCKET') or os.path.join(runtime_dir(), 'hearth-link', 'link.sock')


def game_id(i):
    """A Hearth game id (hearth-core desktop_games::valid_id): `store:rest`, no quotes or control characters."""
    return (isinstance(i, str) and 0 < len(i) <= 200 and ':' in i
            and not any(c in i for c in '"\\') and all(ord(c) >= 32 and ord(c) != 127 for c in i))


def text(v, n=120):
    return ''.join(c for c in str(v or '') if c.isprintable())[:n]


# ---- the allow-list: command -> {argument: check}. A check returns the value to send, or raises ValueError.
def _peer(v):
    if isinstance(v, str) and PEER.match(v):
        return v
    raise ValueError("That isn't a Hearth device")


def _hexid(v):
    if isinstance(v, str) and HEXID.match(v):
        return v
    raise ValueError("That isn't a copy Hearth Link knows")


def _game(v):
    if game_id(v):
        return v
    raise ValueError("That isn't a game Hearth knows")


def _bool(v):
    return v is True


def _strict_bool(v):
    if isinstance(v, bool):
        return v
    raise ValueError('That has to be on or off')


def _title(v):
    return text(v)


def _code(v):
    v = text(v, 24).strip()
    if LAN_CODE.match(v) or NET_CODE.match(v):
        return v
    raise ValueError('That code doesn\'t look right: it\'s the 6 numbers the other device shows, or its internet code')


# Optional arguments end with '?'.
CALLS = {
    'status': {},
    'local.games': {},
    'games': {'peer': _peer, 'refresh?': _bool},
    'send': {'peer': _peer, 'game': _game},
    'get': {'peer': _peer, 'game': _game, 'title?': _title},
    'offer.accept': {'id': _hexid},
    'offer.decline': {'id': _hexid},
    'transfer.pause': {'id': _hexid},
    'transfer.resume': {'id': _hexid},
    'transfer.cancel': {'id': _hexid},
    'transfer.clear': {},
    'sync.now': {'peer?': _peer},
    'pair.open': {'internet?': _bool},
    'pair.close': {},
    'pair.join': {'code': _code, 'id?': _peer},
    'storage.wake': {'server': _peer},
    'storage.cache.status': {},
    'storage.cache.get': {'game': _game},
    'storage.saves.status': {},
    'storage.updates.status': {},
    'storage.devices': {},
    'storage.saves.set': {'follow': _strict_bool},
    # Family and friends with Moonlight (hearth-link moonlight.rs): the PCs that let this one connect, connecting, and
    # who is connected to this one (Stop sharing now). Turning it on, adding and removing people: Settings only.
    'moonlight.friends': {'check?': _bool},
    'moonlight.connect': {'id': _peer},
    'moonlight.disconnect': {},
    'moonlight.forget': {'id': _peer},
    'moonlight.share.status': {},
    'moonlight.stop': {},
}
# Sent to Hearth Link as another command (only these arguments).
SENT_AS = {'storage.saves.set': lambda a: ('storage.set', {'savesFollow': a['follow']})}
TIMEOUTS = {'status': 8, 'games': 45, 'send': 30, 'get': 30, 'sync.now': 70, 'pair.join': 40, 'pair.open': 20,
            'storage.cache.status': 20, 'storage.cache.get': 30, 'storage.devices': 15,
            'moonlight.friends': 20, 'moonlight.connect': 190, 'moonlight.share.status': 8}


def request(cmd, args):
    """The checked request for one of CALLS, or raises ValueError."""
    spec = CALLS.get(cmd)
    if spec is None:
        raise ValueError(NOT_ALLOWED)
    args = args if isinstance(args, dict) else {}
    out = {}
    for key, check in spec.items():
        name, optional = key.rstrip('?'), key.endswith('?')
        if name not in args or args[name] is None:
            if optional:
                continue
            raise ValueError("Missing '%s'" % name)
        out[name] = check(args[name])
    if cmd == 'pair.join' and 'id' in out and not LAN_CODE.match(out['code']):
        raise ValueError('The code is 6 digits')
    return out


def link_safe(path, uid=None):
    """The socket and its folder are this user's own (nobody else could have put a socket there)."""
    uid = os.getuid() if uid is None else uid
    try:
        d = os.lstat(os.path.dirname(path))
        s = os.lstat(path)
    except OSError:
        return False
    return (stat.S_ISDIR(d.st_mode) and d.st_uid == uid and not (d.st_mode & 0o077)
            and stat.S_ISSOCK(s.st_mode) and s.st_uid == uid)


def peer_uid(sock):
    try:
        _pid, uid, _gid = struct.unpack('3i', sock.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, struct.calcsize('3i')))
        return uid
    except (OSError, AttributeError, struct.error):
        return None


IDS = [0]


def link_call(cmd, args, path=None, timeout=None, limit=MAX_ANSWER):
    """One request to Hearth Link. None when it isn't running; else {'ok': True, 'data': ...} or {'ok': False, 'error'}."""
    path = path or socket_path()
    if not link_safe(path):
        return None
    IDS[0] += 1
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    try:
        s.settimeout(timeout or TIMEOUTS.get(cmd, 10))
        s.connect(path)
        if peer_uid(s) != os.getuid():
            log('hearth link: the socket belongs to someone else; not used')
            return None
        s.sendall((json.dumps({'id': IDS[0], 'cmd': cmd, 'args': args}) + '\n').encode())
        buf = b''
        while b'\n' not in buf:
            chunk = s.recv(65536)
            if not chunk:
                break
            buf += chunk
            if len(buf) > limit:
                return {'ok': False, 'error': 'Hearth Link gave too long an answer'}
    except (OSError, socket.timeout) as e:
        if isinstance(e, (ConnectionRefusedError, FileNotFoundError)):
            return None
        return {'ok': False, 'error': 'Hearth Link took too long to answer' if isinstance(e, socket.timeout) else "Hearth Link didn't answer"}
    finally:
        s.close()
    try:
        v = json.loads(buf.split(b'\n', 1)[0].decode('utf-8', 'replace'))
    except ValueError:
        return {'ok': False, 'error': "Hearth Link didn't answer"}
    return v if isinstance(v, dict) else {'ok': False, 'error': "Hearth Link didn't answer"}


def call(cmd, args=None, link=None):
    """Always a dict: {'ok': True, 'data': ...}, {'ok': False, 'error': ...} or {'ok': False, 'running': False, ...}."""
    try:
        req = request(cmd, args)
    except ValueError as e:
        return {'ok': False, 'error': str(e)}
    sent, sargs = SENT_AS[cmd](req) if cmd in SENT_AS else (cmd, req)
    r = (link or link_call)(sent, sargs)
    if r is None:
        return {'ok': False, 'running': False, 'error': NOT_RUNNING}
    if r.get('ok') is True:
        data = r.get('data')
        if cmd == 'status':
            data = short(data)
        elif cmd in ('local.games', 'games'):
            data = {'games': clean_games((data or {}).get('games') if isinstance(data, dict) else None)}
        elif cmd == 'storage.devices':
            data = clean_devices(data)
        elif cmd == 'moonlight.friends':
            data = clean_friends(data)
        elif cmd in ('moonlight.share.status', 'moonlight.stop'):
            data = clean_share(data)
        return {'ok': True, 'data': data}
    log('hearth link: %s: %s' % (cmd, text(r.get('error'), 160)))
    return {'ok': False, 'error': text(r.get('error') or "That didn't work", 300)}


# ---- what the panel gets back: short, and nothing secret
def clean_friends(v):
    """The PCs that let this one connect: name, online, sharing and what they get; who this PC is connected to now."""
    v = v if isinstance(v, dict) else {}
    out = []
    for f in (v.get('friends') or [])[:32]:
        if not isinstance(f, dict):
            continue
        try:
            pid = _peer(f.get('id'))
        except ValueError:
            continue
        out.append({'id': pid, 'name': text(f.get('name'), 40), 'online': f.get('online') is True,
                    'sharing': f.get('sharing') if isinstance(f.get('sharing'), bool) else None,
                    'what': 'games' if f.get('what') == 'games' else 'desktop', 'ask': f.get('ask') is not False})
    c = v.get('connected') if isinstance(v.get('connected'), dict) else None
    conn = {'name': text(c.get('name'), 40), 'relay': c.get('relay') is True, 'until': _num(c.get('until'))} if c else None
    return {'friends': out, 'connected': conn, 'moonlight': v.get('moonlight') is True}


def clean_share(v):
    """This PC's side, in short: on or not, and who is connected now (never the people list or any code)."""
    v = v if isinstance(v, dict) else {}
    s = v.get('session') if isinstance(v.get('session'), dict) else None
    sess = {'who': text(s.get('who'), 40), 'what': 'games' if s.get('what') == 'games' else 'desktop', 'until': _num(s.get('until')),
            'connected': s.get('connected') is True} if s else None
    return {'on': v.get('on') is True, 'session': sess}


def _num(v):
    return v if isinstance(v, (int, float)) and not isinstance(v, bool) else None


def clean_games(raw):
    out = []
    for g in raw if isinstance(raw, list) else []:
        if isinstance(g, dict) and game_id(g.get('id')):
            out.append({'id': g['id'], 'title': text(g.get('title') or g['id']), 'store': text(g.get('store'), 30),
                        'size': _num(g.get('size')) or 0})
    out.sort(key=lambda g: g['title'].lower())
    return out


def clean_job(j):
    if not isinstance(j, dict):
        return None
    return {k: (_num(j.get(k)) if k in ('total', 'done', 'speed', 'eta', 'created') else text(j.get(k), 200))
            for k in ('id', 'peer', 'game', 'title', 'store', 'state', 'total', 'done', 'speed', 'eta', 'error', 'from', 'created')} \
        | {'relay': j.get('relay') is True}


def short(v):
    v = v if isinstance(v, dict) else {}
    me = v.get('me') if isinstance(v.get('me'), dict) else {}
    peers = []
    for p in v.get('peers') or []:
        if isinstance(p, dict) and isinstance(p.get('id'), str):
            peers.append({'id': p['id'], 'name': text(p.get('name') or 'Hearth device', 60), 'online': p.get('online') is True,
                          'lan': p.get('lan') if isinstance(p.get('lan'), bool) else None, 'lastSeen': _num(p.get('lastSeen')) or 0})
    pairing = v.get('pairing') if isinstance(v.get('pairing'), dict) else None
    if pairing:
        pairing = {'code': text(pairing.get('code'), 12) or None, 'until': _num(pairing.get('until')) or 0,
                   'netCode': text(pairing.get('netCode'), 24) or None, 'netUntil': _num(pairing.get('netUntil')) or 0}
    nearby = [{'id': n['id'], 'name': text(n.get('name') or 'Hearth device', 60), 'pairing': n.get('pairing') is True}
              for n in v.get('nearby') or [] if isinstance(n, dict) and isinstance(n.get('id'), str)]
    offers = [{'id': o['id'], 'from': text(o.get('from'), 60), 'title': text((o.get('game') or {}).get('title') if isinstance(o.get('game'), dict) else ''),
               'store': text((o.get('game') or {}).get('store') if isinstance(o.get('game'), dict) else '', 30),
               'size': _num((o.get('game') or {}).get('size') if isinstance(o.get('game'), dict) else 0) or 0}
              for o in v.get('offers') or [] if isinstance(o, dict) and isinstance(o.get('id'), str)]
    sending = [{'to': text(s.get('to'), 60), 'title': text(s.get('title')), 'bytes': _num(s.get('bytes')) or 0}
               for s in v.get('sending') or [] if isinstance(s, dict)]
    st = v.get('storage') if isinstance(v.get('storage'), dict) else {}
    cfg = st.get('config') if isinstance(st.get('config'), dict) else {}
    servers = [{'id': s['id'], 'name': text(s.get('name') or 'Hearth Storage', 60), 'free': _num(s.get('free')),
                'usable': _num(s.get('usable')), 'seen': _num(s.get('at')), 'canWake': s.get('canWake') is True}
               for s in st.get('servers') or [] if isinstance(s, dict) and isinstance(s.get('id'), str)]
    joining = v.get('joining') if isinstance(v.get('joining'), dict) else None
    event = v.get('pairEvent') if isinstance(v.get('pairEvent'), dict) else None
    sync = v.get('sync') if isinstance(v.get('sync'), dict) else {}
    return {
        'running': True,
        'me': {'id': text(me.get('id'), 64), 'name': text(me.get('name') or 'This device', 60), 'kind': text(me.get('kind'), 20)},
        'peers': peers, 'nearby': nearby, 'pairing': pairing, 'shortCodes': v.get('shortCodes') is True,
        'joining': {'state': text(joining.get('state'), 20), 'name': text(joining.get('name'), 60)} if joining else None,
        'pairEvent': {'name': text(event.get('name'), 60), 'ok': event.get('ok') is not False, 'error': text(event.get('error'), 200)} if event else None,
        'transfers': [j for j in (clean_job(x) for x in v.get('transfers') or []) if j],
        'offers': offers, 'sending': sending, 'playing': v.get('playing') is True,
        'lastChange': _num(sync.get('lastChange')) or 0,
        'storage': {'server': cfg.get('server') is True, 'savesFollow': cfg.get('savesFollow') is True, 'servers': servers,
                    'jobs': [j for j in (clean_job(x) for x in st.get('jobs') or []) if j]},
    }


def clean_devices(v):
    v = v if isinstance(v, dict) else {}
    rows = []
    for d in v.get('devices') or []:
        if not isinstance(d, dict):
            continue
        b = d.get('battery') if isinstance(d.get('battery'), dict) else None
        rows.append({'name': text(d.get('name') or 'Hearth device', 60), 'me': d.get('me') is True, 'online': d.get('online') is True,
                     'lastSeen': _num(d.get('lastSeen')) or 0, 'free': _num(d.get('free')), 'total': _num(d.get('total')),
                     'battery': _num(b.get('percent')) if b else None, 'version': text(d.get('version'), 30),
                     'upToDate': d.get('upToDate') if isinstance(d.get('upToDate'), bool) else None,
                     'lastBackup': _num(d.get('lastBackup')), 'server': d.get('server') is True})
    return {'devices': rows, 'serverName': text(v.get('serverName'), 60), 'serverOffline': v.get('serverOffline') is True}


def storage(link=None):
    """Hearth Storage's sections in one go: download once (the game cache), saves, update cache, device health. Each
    is its own answer, so one that fails doesn't hide the others."""
    out = {}
    for key, cmd in (('cache', 'storage.cache.status'), ('saves', 'storage.saves.status'), ('updates', 'storage.updates.status'),
                     ('health', 'storage.devices')):
        r = call(cmd, {}, link)
        if r.get('running') is False:
            return {'running': False, 'error': NOT_RUNNING}
        out[key] = r['data'] if r.get('ok') else {'error': r.get('error')}
    c = out['cache'] if isinstance(out['cache'], dict) else {}
    out['cache'] = {'error': c.get('error'), 'enabled': c.get('enabled') is True,
                    'using': text((c.get('using') or {}).get('name'), 60) if isinstance(c.get('using'), dict) else '',
                    'jobs': [j for j in (clean_job(x) for x in c.get('jobs') or []) if j],
                    'available': [{'game': x['game'], 'title': text(x.get('title') or x['game']), 'size': _num(x.get('size')) or 0}
                                  for x in c.get('available') or [] if isinstance(x, dict) and game_id(x.get('game'))][:50],
                    'updates': [{'game': x['game'], 'title': text(x.get('title') or x['game'])}
                                for x in c.get('updates') or [] if isinstance(x, dict) and game_id(x.get('game'))][:50]}
    s = out['saves'] if isinstance(out['saves'], dict) else {}
    out['saves'] = {'error': s.get('error'), 'follow': s.get('follow') is True, 'server': bool(s.get('server')),
                    'games': sorted(({'title': text(g.get('title') or g.get('id')), 'at': _num(g.get('at')) or 0,
                                      'conflict': bool(g.get('conflict')), 'pending': g.get('pending') is True}
                                     for g in s.get('games') or [] if isinstance(g, dict)), key=lambda g: -g['at'])[:30]}
    u = out['updates'] if isinstance(out['updates'], dict) else {}
    out['updates'] = {'error': u.get('error'), 'enabled': u.get('enabled') is True, 'fetching': u.get('fetching') is True,
                      'using': text((u.get('using') or {}).get('name'), 60) if isinstance(u.get('using'), dict) else '',
                      'cached': [{'version': text(x.get('version'), 40), 'at': _num(x.get('at')) or 0, 'verified': len(x.get('verifiedBy') or [])}
                                 for x in u.get('cached') or [] if isinstance(x, dict)][:10]}
    out['running'] = True
    return out


# ---- the last status seen (the read-only view when Hearth Link isn't running)
def load_last():
    try:
        with open(os.path.join(settings_dir(), 'last.json')) as f:
            v = json.load(f)
        return v if isinstance(v, dict) and isinstance(v.get('status'), dict) else None
    except (OSError, ValueError):
        return None


def save_last(status):
    d = settings_dir()
    try:
        os.makedirs(d, exist_ok=True)
        keep = {k: status.get(k) for k in ('me', 'peers', 'storage')}
        tmp = os.path.join(d, 'last.json.tmp')
        with open(tmp, 'w') as f:
            json.dump({'at': int(time.time() * 1000), 'status': keep}, f)
        os.replace(tmp, os.path.join(d, 'last.json'))
    except OSError:
        pass


def status(link=None):
    r = call('status', {}, link)
    if r.get('ok'):
        save_last(r['data'])
        return r['data']
    # Not running, or not answering: the read-only view.
    return {'running': False, 'installed': os.path.exists(PROGRAM), 'error': r.get('error') or NOT_RUNNING, 'last': load_last()}


def clean_env():
    env = dict(os.environ)
    orig = env.pop('LD_LIBRARY_PATH_ORIG', None)
    env.pop('LD_LIBRARY_PATH', None)
    if orig:
        env['LD_LIBRARY_PATH'] = orig
    env['HOME'] = home()
    env['XDG_RUNTIME_DIR'] = runtime_dir()
    env.setdefault('PATH', '/usr/local/bin:/usr/bin:/bin')
    return env


def start_link(run=subprocess.run):
    """Starts your own hearth-link.service (the unit the image installs). Nothing else."""
    if not os.path.exists(PROGRAM):
        return {'ok': False, 'error': "Hearth Link isn't part of this Hearth OS"}
    prog = shutil.which('systemctl', path=clean_env()['PATH']) or '/usr/bin/systemctl'
    try:
        r = run([prog, '--user', 'start', UNIT], capture_output=True, text=True, timeout=20, env=clean_env())
    except (OSError, subprocess.TimeoutExpired):
        return {'ok': False, 'error': "Couldn't start Hearth Link"}
    if r.returncode != 0:
        log('hearth link: start: %s' % text(r.stderr, 160))
        return {'ok': False, 'error': "Couldn't start Hearth Link: see Settings > Hearth Link"}
    return {'ok': True}


# ---- sync between your devices (link_sync.py)
def sync_paths():
    return link_sync.Paths(home(), settings_dir())


def sync_info(link=None):
    """The switches, and plugins on your other devices that aren't here (with the Plugins switch on)."""
    p = sync_paths()
    st = call('status', {}, link)
    peers = st['data']['peers'] if st.get('ok') else []
    return {'switches': link_sync.switches(p), 'available': link_sync.available(p, peers)}


def set_sync(name, on):
    try:
        return {'ok': True, 'switches': link_sync.set_switch(sync_paths(), name, on)}
    except ValueError as e:
        return {'ok': False, 'error': str(e)}
    except OSError as e:
        return {'ok': False, 'error': "Couldn't save that: %s" % (e.strerror or e)}


def sync_round(link=None):
    """One round, when a switch is on and Hearth Link is running (it carries the changes)."""
    p = sync_paths()
    if not any(link_sync.switches(p).values()):
        return {'ok': True, 'skipped': True}
    st = call('status', {}, link)
    if not st.get('ok'):
        return {'ok': False, 'error': st.get('error') or NOT_RUNNING}
    r = link_sync.tick(p, st['data']['me']['id'])
    for e in r['errors']:
        log('hearth link: sync: %s' % text(e, 200))
    return dict(r, ok=True)


def fetch_plugin(folder, link=None):
    """A Decky plugin from one of your devices that has it, packed for Decky's own install (with its prompt):
    {'ok', 'artifact', 'name', 'version', 'hash'}. Only with the Plugins switch on."""
    p = sync_paths()
    if not link_sync.switches(p).get('plugins'):
        return {'ok': False, 'error': 'Turn on Sync Decky plugins first'}
    if not link_sync.valid_folder(folder) or folder in link_sync.HEARTH_PLUGINS:
        return {'ok': False, 'error': "That isn't a plugin Hearth Link copies"}
    st = call('status', {}, link)
    if not st.get('ok'):
        return {'ok': False, 'error': st.get('error') or NOT_RUNNING}
    peers = st['data']['peers']
    want = next((a for a in link_sync.available(p, peers) if a['folder'] == folder), None)
    if want is None:
        return {'ok': False, 'error': "None of your devices has that plugin (or it's here already)"}
    order = [x['id'] for x in peers if x['id'] == want['from'] and x['online']] + [x['id'] for x in peers if x['online'] and x['id'] != want['from']]
    if not order:
        return {'ok': False, 'error': '%s is offline' % want['fromName']}
    err = "Couldn't get that plugin"
    for peer in order[:4]:
        r = (link or (lambda c, a: link_call(c, a, timeout=120, limit=MAX_PLUGIN_ANSWER)))('decky.fetch', {'peer': _peer(peer), 'folder': folder})
        if r is None:
            return {'ok': False, 'error': NOT_RUNNING}
        if r.get('ok') is True:
            try:
                return link_sync.pack_zip(p, folder, r.get('data'))
            except OSError as e:
                return {'ok': False, 'error': "Couldn't keep it here: %s" % (e.strerror or e)}
        err = text(r.get('error') or err, 200)
    log('hearth link: plugin from another device: %s' % err)
    return {'ok': False, 'error': err}


# ---- Home server (docs/HOME-SERVER.md): Game Mode's Quick Access tile. Asks Mantel's home server helper, as you, for
# its short status (quick), and changes only Light mode (quick-set lightMode on|off, saved only: the timers read it from
# your settings file) or lets jobs paused for your game run now (resume on|off, a flag in your runtime folder). No
# password is ever asked (Game Mode can't answer one), nothing else is sent, every call has a timeout, and when the
# helper isn't there or fails the panel simply doesn't show the tile: it never stops Game Mode or this plugin.
HOME_SERVER = '/usr/share/nimbus/desktop/shell/hearth-home-server'
HOME_SERVER_CALLS = ('quick', 'quick-set', 'resume')
HOME_SERVER_TIMEOUT = 10


def home_server_args(args):
    """The checked command for the helper, or None."""
    if not isinstance(args, list) or not args or args[0] not in HOME_SERVER_CALLS:
        return None
    if args == ['quick']:
        return args
    if len(args) == 3 and args[:2] == ['quick-set', 'lightMode'] and args[2] in ('on', 'off'):
        return args
    if len(args) == 2 and args[0] == 'resume' and args[1] in ('on', 'off'):
        return args
    return None


def _strs(v, n=3, k=120):
    return [text(x, k) for x in (v if isinstance(v, list) else [])][:n]


def home_short(v):
    """The tile's fields only, checked."""
    if not isinstance(v, dict):
        return {'available': False}
    u = v.get('usage') if isinstance(v.get('usage'), dict) else {}
    b = v.get('backups') if isinstance(v.get('backups'), dict) else {}
    return {'available': v.get('available') is True, 'host': text(v.get('host'), 64), 'lightMode': v.get('lightMode') is not False,
            'playing': v.get('playing') is True, 'resumed': v.get('resumed') is True, 'paused': _strs(v.get('paused'), 4, 20),
            'shares': _num(v.get('shares')) or 0, 'people': _num(v.get('people')) or 0,
            'usage': {'used': _num(u.get('used')) or 0, 'total': _num(u.get('total')) or 0},
            'backups': {'count': _num(b.get('count')) or 0, 'lastOk': _num(b.get('lastOk')) or 0, 'waiting': _strs(b.get('waiting')),
                        'failed': _strs(b.get('failed')), 'running': b.get('running') is True},
            'alerts': _strs(v.get('alerts'), 3, 200), 'setupDone': v.get('setupDone') is True,
            'ai': ai_short(v.get('ai')), 'pictures': app_short(v.get('pictures')), 'voices': app_short(v.get('voices')),
            'remote': remote_short(v.get('remote'))}


def remote_short(r):
    """Use this PC from anywhere: whether a device is streaming this PC through Moonlight now, and its name."""
    r = r if isinstance(r, dict) else {}
    return {'on': r.get('on') is True, 'streaming': r.get('on') is True and r.get('streaming') is True,
            'who': text(r.get('who'), 40), 'since': _num(r.get('since')) or 0}


def ai_short(a):
    """The AI service in a word (stage 3): off, ready, unloaded or paused for your game."""
    a = a if isinstance(a, dict) else {}
    st = a.get('state') if a.get('state') in ('off', 'ready', 'unloaded', 'paused') else 'off'
    return {'on': a.get('on') is True and st != 'off', 'state': st}


def app_short(a):
    """AI pictures or AI voices in a word: off, ready or paused for your game."""
    a = a if isinstance(a, dict) else {}
    st = a.get('state') if a.get('state') in ('off', 'ready', 'paused') else 'off'
    return {'on': a.get('on') is True and st != 'off', 'state': st}


def home_server(args, run=subprocess.run):
    """One call to the home server helper: {'available': False} when it isn't there, didn't answer or refused."""
    a = home_server_args(args)
    if a is None:
        return {'available': False, 'error': NOT_ALLOWED}
    prog = os.environ.get('HEARTH_HOME_SERVER') or HOME_SERVER
    if not os.path.exists(prog):
        return {'available': False}
    env = clean_env()
    py = shutil.which('python3', path=env['PATH']) or '/usr/bin/python3'
    try:
        r = run([py, prog] + a, capture_output=True, text=True, timeout=HOME_SERVER_TIMEOUT, env=env)
    except (OSError, subprocess.SubprocessError):
        return {'available': False, 'error': "Home server didn't answer"}
    lines = (r.stdout or '').strip().splitlines()
    last = lines[-1] if lines else ''
    if last.startswith('error: '):
        return {'available': a[0] != 'quick', 'ok': False, 'error': text(last[7:], 200)}
    try:
        v = json.loads(last)
    except ValueError:
        return {'available': False}
    if a[0] == 'quick':
        return home_short(v)
    return {'available': True, 'ok': True}


# ---- Your servers (docs/SERVER-APPS.md): a paired Hearth PC in Server mode, in short, for the Ally's Quick Access.
# Only `hearth-device-status devices` (what Hearth Link already has from your paired devices), trimmed again here.
DEVICE_STATUS = '/usr/share/nimbus/desktop/shell/hearth-device-status'


def server_short(dev):
    st = (dev or {}).get('status') if isinstance(dev, dict) else None
    srv = st.get('server') if isinstance(st, dict) else None
    if not isinstance(srv, dict):
        return None
    status = srv.get('status') if isinstance(srv.get('status'), dict) else {}
    return {'name': text(dev.get('name') or st.get('name'), 64), 'online': dev.get('online') is True, 'mode': text(st.get('mode'), 12),
            'title': text(status.get('title'), 60), 'level': text(status.get('level'), 10),
            'services': [{'title': text(t.get('title'), 40), 'chip': text(t.get('chip'), 40), 'state': text(t.get('state'), 12),
                          'big': text(t.get('big'), 20), 'unit': text(t.get('unit'), 40)}
                         for t in (srv.get('services') or [])[:10] if isinstance(t, dict)],
            'alerts': [text(a, 120) for a in (srv.get('alerts') or [])[:3] if isinstance(a, str)],
            'apps': [{'name': text(a.get('name'), 40), 'state': text(a.get('state'), 12)} for a in (srv.get('apps') or [])[:10] if isinstance(a, dict)],
            'playing': srv.get('playing') is True}


def servers(run=subprocess.run):
    """Your paired devices that use Server mode: [] when there are none or the helper isn't there."""
    prog = os.environ.get('HEARTH_DEVICE_STATUS') or DEVICE_STATUS
    if not os.path.exists(prog):
        return []
    env = clean_env()
    py = shutil.which('python3', path=env['PATH']) or '/usr/bin/python3'
    try:
        r = run([py, prog, 'devices'], capture_output=True, text=True, timeout=HOME_SERVER_TIMEOUT, env=env)
        v = json.loads((r.stdout or '').strip().splitlines()[-1]) if r.returncode == 0 and (r.stdout or '').strip() else {}
    except (OSError, subprocess.SubprocessError, ValueError, IndexError):
        return []
    out = [server_short(d) for d in (v.get('devices') or []) if isinstance(v, dict)]
    return [x for x in out if x][:4]
# ---- end Home server


# ---- Discord (docs/DISCORD.md): Quick Access › Hearth Link › Discord. Since 1.6 Discord replaces Hearth Friends.
# Only hearth-discord's own commands (DISCORD_ARGS), with a timeout; Hearth Settings' Discord page for the setup. Steam
# Game Mode has no notification server, so desktop notifications (Discord's) are taken by `hearth-discord
# notify-bridge` (only when nobody else serves them) and shown by the panel as toasts. Nothing of them is logged.
DISCORD = '/usr/share/nimbus/desktop/shell/hearth-discord'
DISCORD_TIMEOUT = 20


def discord_args(args):
    """The only hearth-discord commands the plugin runs."""
    if args == ['status'] or args == ['open', '--full']:
        return list(args)
    if isinstance(args, list) and len(args) == 3 and args[0] == 'set' and args[1] in ('enabled', 'askToJoin') and args[2] in ('on', 'off'):
        return list(args)
    return None


def discord_short(v):
    if not isinstance(v, dict):
        return {'available': False}
    inv = v.get('invite') if isinstance(v.get('invite'), dict) else None
    return {'available': True, 'client': v.get('client') if v.get('client') in ('official', 'web', 'dorion') else None,
            'opens': v.get('opens') if v.get('opens') in ('official', 'web', 'dorion') else None,
            'appId': bool(v.get('appId')), 'enabled': v.get('enabled') is not False, 'askToJoin': v.get('askToJoin') is not False,
            'running': v.get('running') is True,
            'invite': {'pin': text(inv.get('pin'), 4), 'playTogether': inv.get('playTogether') is True, 'title': text(inv.get('title'), 80)} if inv else None}


def discord(args, run=subprocess.run):
    a = discord_args(args)
    if a is None:
        return {'available': False, 'error': NOT_ALLOWED}
    prog = os.environ.get('HEARTH_DISCORD') or DISCORD
    if not os.path.exists(prog):
        return {'available': False}
    env = clean_env()
    py = shutil.which('python3', path=env['PATH']) or '/usr/bin/python3'
    if a[0] == 'open':
        try:
            subprocess.Popen([py, prog] + a, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=env, start_new_session=True)
        except OSError:
            return {'available': True, 'ok': False, 'error': "Discord didn't start"}
        return {'available': True, 'ok': True}
    try:
        r = run([py, prog] + a, capture_output=True, text=True, timeout=DISCORD_TIMEOUT, env=env)
    except (OSError, subprocess.SubprocessError):
        return {'available': False, 'error': "Discord's helper didn't answer"}
    lines = (r.stdout or '').strip().splitlines()
    last = lines[-1] if lines else ''
    if last.startswith('error: '):
        return {'available': True, 'ok': False, 'error': text(last[7:], 200)}
    try:
        return discord_short(json.loads(last))
    except ValueError:
        return {'available': False}


def discord_setup(run=subprocess.Popen):
    """Hearth Settings › Discord in a window (pasting the application ID, which Discord)."""
    env = clean_env()
    prog = shutil.which('hearth-settings', path=env['PATH']) or '/usr/bin/hearth-settings'
    try:
        run([prog, 'discord'], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=env, start_new_session=True)
    except OSError:
        return {'ok': False, 'error': "Hearth Settings didn't open"}
    return {'ok': True}


TOASTS = []          # the last notifications from the bridge: {seq, app, title, body}
TOAST_SEQ = [0]


def toast_take(line):
    """One line from the bridge into TOASTS (at most 20 kept, newest last). Bad lines are dropped."""
    try:
        v = json.loads(line)
    except ValueError:
        return None
    if isinstance(v, dict) and isinstance(v.get('closed'), int):
        # The app took its notification back (the disc came out): its buttons go.
        for t in TOASTS:
            if t.get('id') == v['closed']:
                t['actions'] = []
        return None
    if not isinstance(v, dict) or not (v.get('title') or v.get('body')):
        return None
    TOAST_SEQ[0] += 1
    t = {'seq': TOAST_SEQ[0], 'app': text(v.get('app'), 40), 'title': text(v.get('title'), 120), 'body': text(v.get('body'), 240)}
    if isinstance(v.get('id'), int):
        t['id'] = v['id']
    acts = v.get('actions') if isinstance(v.get('actions'), list) else []
    t['actions'] = [[text(a[0], 20), text(a[1], 40)] for a in acts if isinstance(a, list) and len(a) == 2 and re.fullmatch(r'[\w.-]{1,20}', str(a[0]))][:3]
    TOASTS.append(t)
    del TOASTS[:-20]
    return t


def toasts_since(seq):
    try:
        n = int(seq)
    except (TypeError, ValueError):
        n = 0
    return [t for t in TOASTS if t['seq'] > n]
# ---- end Discord


# ---- Rooms (Mantel with rooms, board 8: docs/mockups/rooms/rooms-8-handheld.png; docs/ROOMS.md)
# The handheld in Game Mode: the rooms row, walking into a room (the same ~/.config/nimbus/activities.json Mantel keeps,
# merged in alone through hearth_settings_io: only "current", or the room's own "power", is written, and only when you
# press), what that room sets that Game Mode can do (its sound output and its fan and power mode), the volume and
# brightness, Desktop Mode, and which helpers are running. Nothing here changes by itself (red flag 9).
ROOM_COLORS = ('#f2b01e', '#ff8a3d', '#e8344e', '#8b5cf6', '#2f6bff', '#14b8c6', '#16b97a')
ROOM_ICONS = ('display', 'couch', 'car', 'pad', 'moon', 'tv', 'home', 'doc', 'film', 'palette', 'globe', 'chat', 'rocket', 'leaf', 'steam')
ROOM_POWER = ('power-saver', 'balanced', 'performance')
POWER_HELPERS = ('.local/share/hearth/parts/mantel/shell/hearth-power', '/usr/share/nimbus/desktop/shell/hearth-power',
                 '/usr/local/share/nimbus/desktop/shell/hearth-power')
HEX = re.compile(r'^#[0-9a-fA-F]{6}$')


def activities_path():
    return os.environ.get('HEARTH_ACTIVITIES_JSON') or os.path.join(home(), '.config', 'nimbus', 'activities.json')


def parse_rooms(obj):
    """activities.js parse(), the parts the panel needs: {current, rooms: [{id, name, icon, color, line, sink, power}]}."""
    o = obj if isinstance(obj, dict) else {}
    rooms = []
    for k, a in o.items():
        if not k.startswith('act:') or not isinstance(a, dict) or not k[4:]:
            continue
        rid = k[4:]
        name = str(a.get('name') or '').strip()
        rooms.append({'id': rid, 'name': name or ('Desk' if rid == 'default' else 'Room'),
                      'icon': a.get('icon') if a.get('icon') in ROOM_ICONS else ('display' if rid == 'default' else 'desktops'),
                      'color': a['color'].lower() if isinstance(a.get('color'), str) and HEX.match(a['color']) else '',
                      'line': str(a.get('line') or '').strip() or ('Mouse and keyboard' if rid == 'default' and not name else ''),
                      'sink': a.get('sink') if isinstance(a.get('sink'), str) else '',
                      'power': a.get('power') if a.get('power') in ROOM_POWER else '',
                      'order': a.get('order') if isinstance(a.get('order'), (int, float)) and not isinstance(a.get('order'), bool) else (-1 if rid == 'default' else 0)})
    if not any(r['id'] == 'default' for r in rooms):
        rooms.append({'id': 'default', 'name': 'Desk', 'icon': 'display', 'color': '', 'line': 'Mouse and keyboard', 'sink': '', 'power': '', 'order': -1})
    rooms.sort(key=lambda r: (r['order'], r['name']))
    cur = o.get('current') if isinstance(o.get('current'), str) else 'default'
    if not any(r['id'] == cur for r in rooms):
        cur = 'default'
    return {'current': cur, 'rooms': rooms}


def read_rooms():
    p = activities_path()
    try:
        with open(p, 'rb') as f:
            raw = f.read()
    except FileNotFoundError:
        return parse_rooms({})
    except OSError as e:
        return dict(parse_rooms({}), error="Couldn't read your rooms: %s" % e.strerror)
    try:
        obj = json.loads(raw.decode('utf-8'))
    except (ValueError, UnicodeDecodeError):
        return dict(parse_rooms({}), error="Your rooms file couldn't be read; Mantel puts back its last good copy. Nothing was changed")
    return parse_rooms(obj)


def power_helper():
    for p in POWER_HELPERS:
        full = p if p.startswith('/') else os.path.join(home(), p)
        if os.path.isfile(full):
            return full
    return None


def power_call(args, run=subprocess.run):
    h = power_helper()
    if not h:
        return {'error': "Hearth's power helper isn't on this device"}
    try:
        r = run(['python3', h] + list(args), capture_output=True, text=True, timeout=20, env=clean_env())
    except (OSError, subprocess.SubprocessError) as e:
        return {'error': str(e)[:200]}
    out = (r.stdout or '').strip().splitlines()
    for line in out:
        if line.startswith('error: '):
            return {'error': line[7:][:200]}
    for line in reversed(out):
        if line.startswith('{'):
            try:
                v = json.loads(line)
                return v if isinstance(v, dict) else {}
            except ValueError:
                break
    return {} if r.returncode == 0 else {'error': 'no answer from hearth-power'}


def running(name, run=subprocess.run):
    try:
        return run(['pgrep', '-x', name], capture_output=True, timeout=5).returncode == 0
    except (OSError, subprocess.SubprocessError):
        return False


def app_path(part, builtin, run=subprocess.run):
    """Where an app is: the Hearth Store's copy first (red flag 13), else the built-in one; '' when it's neither."""
    finder = '/usr/libexec/hearth/hearth-part'
    if os.path.exists(finder):
        try:
            r = run([finder, 'path', part, builtin], capture_output=True, text=True, timeout=5, env=clean_env())
            p = (r.stdout or '').strip().splitlines()
            if r.returncode == 0 and p and os.path.exists(p[-1]):
                return p[-1]
        except (OSError, subprocess.SubprocessError):
            pass
    store = os.path.join(home(), '.local', 'bin', os.path.basename(builtin))
    for p in (store, builtin):
        if os.path.exists(p):
            return p
    return ''


def sound_level(run=subprocess.run):
    """The default output's volume, 0-100, or None."""
    try:
        r = run(['wpctl', 'get-volume', '@DEFAULT_AUDIO_SINK@'], capture_output=True, text=True, timeout=5, env=clean_env())
        m = re.search(r'Volume:\s*([\d.]+)', r.stdout or '')
        return round(float(m.group(1)) * 100) if m else None
    except (OSError, subprocess.SubprocessError, ValueError):
        return None


def screen_level(run=subprocess.run):
    """The built-in screen's brightness, 0-100, or None (no backlight)."""
    try:
        r = run(['brightnessctl', '-m', '-c', 'backlight'], capture_output=True, text=True, timeout=5)
        f = (r.stdout or '').strip().split(',')
        return int(f[3].rstrip('%')) if r.returncode == 0 and len(f) >= 4 else None
    except (OSError, subprocess.SubprocessError, ValueError):
        return None


def rooms_state(run=subprocess.run):
    """Everything the Rooms panel shows, read live (red flag 18): the rooms, the power mode and limit, volume,
    brightness, and whether Hearth Game Fixer and Desktop Mode are running."""
    st = read_rooms()
    pw = power_call(['status'], run=run)
    mode = pw.get('mode') if isinstance(pw.get('mode'), dict) else {}
    tdp = pw.get('tdp') if isinstance(pw.get('tdp'), dict) else {}
    st['power'] = {'supported': bool(mode.get('supported')), 'mode': mode.get('active') if mode.get('active') in ROOM_POWER else '',
                   'watts': tdp.get('watts') if tdp.get('supported') and isinstance(tdp.get('watts'), (int, float)) else None,
                   'error': pw.get('error', '')}
    st['volume'] = sound_level(run=run)
    st['brightness'] = screen_level(run=run)
    st['fixer'] = {'running': running('hearth-game-fixer', run=run), 'path': app_path('hearth-game-fixer', '/usr/bin/hearth-game-fixer', run=run)}
    st['remotePlay'] = app_path('hearth-pc-remote-play', '/usr/bin/hearth-pc-remote-play', run=run)
    st['desktop'] = running('quickshell', run=run)
    return st


def rooms_walk(rid, run=subprocess.run):
    """Walk into room RID: "current" in activities.json (merged in alone), then what Game Mode can do of what the room
    sets: its sound output (when it's connected) and its fan and power mode. Mantel does the rest when it starts."""
    st = read_rooms()
    if st.get('error'):
        return {'ok': False, 'error': st['error']}
    room = next((r for r in st['rooms'] if r['id'] == rid), None)
    if not room:
        return {'ok': False, 'error': "That room isn't there any more"}
    try:
        hio.merge_json(activities_path(), {'current': rid})
    except OSError as e:
        return {'ok': False, 'error': "Couldn't save the room you're in: %s" % (e.strerror or e)}
    said = []
    if room['sink']:
        try:
            r = run(['pactl', 'set-default-sink', room['sink']], capture_output=True, text=True, timeout=5, env=clean_env())
            if r.returncode != 0:
                said.append("%s's sound output isn't connected; sound stays where it was" % room['name'])
        except (OSError, subprocess.SubprocessError):
            said.append("Sound stays where it was")
    if room['power']:
        r = power_call(['mode', room['power']], run=run)
        if r.get('error'):
            said.append("Fan and power stay as they were: %s" % r['error'])
    log('rooms: walked into %s' % room['name'])
    return {'ok': True, 'note': '. '.join(said)}


def rooms_power(run=subprocess.run):
    """Fan and power for the room you're in: the next of Quiet, Balanced and Performance, kept with the room and used
    now. Only when you press it."""
    st = read_rooms()
    if st.get('error'):
        return {'ok': False, 'error': st['error']}
    room = next((r for r in st['rooms'] if r['id'] == st['current']), None)
    pw = power_call(['status'], run=run)
    mode = pw.get('mode') if isinstance(pw.get('mode'), dict) else {}
    if not mode.get('supported'):
        return {'ok': False, 'error': pw.get('error') or "This device has no power modes Hearth can change"}
    now = room['power'] or mode.get('active') or 'balanced'
    nxt = ROOM_POWER[(ROOM_POWER.index(now) + 1) % 3] if now in ROOM_POWER else 'balanced'
    r = power_call(['mode', nxt], run=run)
    if r.get('error'):
        return {'ok': False, 'error': r['error']}
    try:
        def put(d):
            k = 'act:' + room['id']
            e = dict(d.get(k)) if isinstance(d.get(k), dict) else {'name': room['name'], 'icon': room['icon'], 'order': room['order']}
            e['power'] = nxt
            d[k] = e
        hio.update_json(activities_path(), put)
    except OSError as e:
        return {'ok': False, 'error': "It's on now, but couldn't be kept with %s: %s" % (room['name'], e.strerror or e)}
    return {'ok': True, 'mode': nxt}


def rooms_level(kind, value, run=subprocess.run):
    """Volume or brightness, 0-100, as you slide it."""
    try:
        v = max(0, min(100, int(value)))
    except (TypeError, ValueError):
        return False
    cmd = {'volume': ['wpctl', 'set-volume', '@DEFAULT_AUDIO_SINK@', '%d%%' % v],
           'brightness': ['brightnessctl', '-q', '-c', 'backlight', 'set', '%d%%' % max(1, v)]}.get(kind)
    if not cmd:
        return False
    try:
        return run(cmd, capture_output=True, timeout=5, env=clean_env()).returncode == 0
    except (OSError, subprocess.SubprocessError):
        return False


def rooms_desktop(popen=subprocess.Popen):
    """Desktop Mode (Mantel): the session closes Steam properly first."""
    prog = shutil.which('nimbus-mode', path=clean_env()['PATH']) or ('/usr/bin/nimbus-mode' if os.path.exists('/usr/bin/nimbus-mode') else None)
    if not prog:
        return False
    try:
        popen([prog, 'desktop'], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=clean_env(), start_new_session=True)
    except OSError:
        return False
    log('rooms: going to Desktop Mode')
    return True
# ---- end Rooms


async def _bg(fn, *a):
    return await asyncio.get_running_loop().run_in_executor(None, fn, *a)


class Plugin:
    async def hearth_os(self):
        """Whether this is Hearth OS (the frontend shows the Hearth OS panel instead of the plugin when not)."""
        return hearth_only.status(log, 'Hearth Link')

    async def status(self):
        return await _bg(status)

    async def call(self, cmd, args=None):
        return await _bg(call, cmd, args)

    async def storage(self):
        return await _bg(storage)

    async def start_link(self):
        return await _bg(start_link)

    async def sync_info(self):
        return await _bg(sync_info)

    async def set_sync(self, name, on):
        r = await _bg(set_sync, name, on)
        if r.get('ok') and on:
            await _bg(sync_round)
        return r

    async def fetch_plugin(self, folder):
        return await _bg(fetch_plugin, folder)

    # ---- Rooms (board 8)
    async def rooms(self):
        return await _bg(rooms_state)

    async def rooms_walk(self, rid):
        return await _bg(rooms_walk, rid)

    async def rooms_power(self):
        return await _bg(rooms_power)

    async def rooms_level(self, kind, value):
        return await _bg(rooms_level, kind, value)

    async def rooms_desktop(self):
        return await _bg(rooms_desktop)

    async def home_server(self):
        return await _bg(home_server, ['quick'])

    async def home_server_light(self, on):
        return await _bg(home_server, ['quick-set', 'lightMode', 'on' if on is True else 'off'])

    async def home_server_resume(self, on):
        return await _bg(home_server, ['resume', 'on' if on is True else 'off'])

    async def servers(self):
        return await _bg(servers)

    # ---- Discord
    async def discord(self):
        return await _bg(discord, ['status'])

    async def discord_set(self, key, on):
        return await _bg(discord, ['set', key if key in ('enabled', 'askToJoin') else '', 'on' if on is True else 'off'])

    async def discord_open(self):
        return await _bg(discord, ['open', '--full'])

    async def discord_setup(self):
        return await _bg(discord_setup)

    async def discord_toasts(self, seq=0):
        return toasts_since(seq)

    async def notification_action(self, nid, key):
        """A toast's or Quick Access's button for a notification ("A disc was inserted": Play disc, Eject): sent to the
        app through the bridge. Only buttons the notification itself has."""
        t = next((x for x in TOASTS if x.get('id') == nid), None)
        if not t or not any(a[0] == key for a in t.get('actions', [])):
            return {'ok': False}
        p = getattr(self, '_bridge', None)
        if not p or not p.stdin:
            return {'ok': False}
        p.stdin.write(('action %d %s\n' % (int(nid), key)).encode())
        await p.stdin.drain()
        t['actions'] = []
        return {'ok': True}

    async def _notify_bridge(self):
        """Discord's (and other apps') notifications while Steam Game Mode runs: hearth-discord notify-bridge, only
        while Hearth's core service answers (it runs next to Steam in Steam Game Mode and nowhere else) and only when
        nobody else serves notifications. It ending (Desktop Mode, someone else serves them, no D-Bus) is fine."""
        prog = os.environ.get('HEARTH_DISCORD') or DISCORD
        while os.path.exists(prog):
            await self._bridge_once(prog)
            await asyncio.sleep(15)

    async def _bridge_once(self, prog):
        core = os.path.join(runtime_dir(), 'hearth', 'core.sock')
        if not os.path.exists(core):
            return
        try:
            env = clean_env()
            p = await asyncio.create_subprocess_exec(shutil.which('python3', path=env['PATH']) or '/usr/bin/python3', prog, 'notify-bridge', '--while', core,
                                                     stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE,
                                                     stderr=asyncio.subprocess.DEVNULL, env=env)
            self._bridge = p
            while True:
                line = await p.stdout.readline()
                if not line:
                    break
                toast_take(line.decode('utf-8', 'replace'))
        except Exception as e:  # never stops the plugin
            log('discord: notifications: %s' % text(type(e).__name__, 60))
    # ---- end Discord

    async def _main(self):
        if not hearth_only.status(log, 'Hearth Link')['ok']:
            return   # not Hearth OS: nothing starts (the panel says why)
        log('Hearth Link plugin loaded')
        self._notify = asyncio.get_running_loop().create_task(self._notify_bridge())
        self._sync = asyncio.get_running_loop().create_task(self._sync_loop())
        self._loaded = asyncio.get_running_loop().create_task(hearth_only.mark_loaded_later(decky))

    async def _sync_loop(self):
        while True:
            try:
                await _bg(sync_round)
            except Exception as e:  # never stops the plugin
                log('hearth link: sync round: %s' % text(e, 200))
            await asyncio.sleep(SYNC_EVERY)

    async def _unload(self):
        t = getattr(self, '_sync', None)
        if t:
            t.cancel()
        n = getattr(self, '_notify', None)
        if n:
            n.cancel()
        b = getattr(self, '_bridge', None)
        if b and b.returncode is None:
            try:
                b.terminate()
            except ProcessLookupError:
                pass

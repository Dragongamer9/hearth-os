#!/usr/bin/env python3
"""Your own devices, the one way every Hearth helper asks for them (docs/TAILSCALE-MOVE.md).

The Hearth network (Hearth Link's net.status: a 10.77 address and a `<device>.hearth` name for each of your devices)
first; Tailscale's `status --json` only while the PC still has it. Each device says which it came from ("hearth" or
"tailscale"), so everything works during the move and the Tailscale half is this one file's to delete at the end.

    import hearth_net
    hearth_net.peers()        -> [{name, host, address, online, via, relay}]   (your other devices)
    hearth_net.me()           -> {name, host, address, via} or {}
    hearth_net.reach_ok(ip)   -> True for an address on one of your own networks ("Your devices only")
    hearth_net.name_of(ip)    -> the device's name for an address, or ""
    hearth_net.send_file(peer, path) -> {saved, ...}: a file to one of your devices over Hearth Link (Taildrop's
                                replacement; raises RuntimeError with a plain reason)
    hearth_net.urls(port)     -> [(device name, url)]: where one of your devices' services would answer, by its
                                .hearth name first (then its address), for finding a server by itself

Never raises: no Hearth Link, no Tailscale, a broken answer: fewer devices, never an error. Reads only.
HEARTH_NET_FIXTURE (a folder with net.json and/or tailscale.json) answers instead, for tests and CI's pictures.
"""
import ipaddress
import json
import os
import shutil
import subprocess

# "Your devices only": the Hearth network, and Tailscale's ranges while it's there.
MINE = [ipaddress.ip_network(n) for n in ('10.77.0.0/16', '100.64.0.0/10', 'fd7a:115c:a1e0::/48')]
TIMEOUT = 6


def _fixture(name):
    d = os.environ.get('HEARTH_NET_FIXTURE')
    if not d:
        return None
    try:
        with open(os.path.join(d, name)) as f:
            return json.load(f)
    except (OSError, ValueError):
        return {}


def _json_of(cmd):
    try:
        out = subprocess.run(cmd, capture_output=True, text=True, timeout=TIMEOUT, stdin=subprocess.DEVNULL).stdout
        v = json.loads(out or '{}')
        return v if isinstance(v, dict) else {}
    except (OSError, ValueError, subprocess.SubprocessError):
        return {}


def hearth_status():
    """Hearth Link's net.status ({} when it isn't running or the network is off)."""
    f = _fixture('net.json')
    if f is not None:
        return f
    if not shutil.which('hearth-link'):
        return {}
    return _json_of(['hearth-link', 'call', 'net.status'])


def tailscale_status():
    """Tailscale's own status ({} without it: it's on its way out)."""
    f = _fixture('tailscale.json')
    if f is not None:
        return f
    if not shutil.which('tailscale'):
        return {}
    return _json_of(['tailscale', 'status', '--json'])


def short(name):
    """'chris-hearth.hearth', 'chris-hearth.tail1234.ts.net.' and 'Chris-Hearth' are all 'chris-hearth'."""
    return str(name or '').strip().rstrip('.').split('.')[0].lower()


def _from_hearth(st):
    if st.get('running') is not True or not isinstance(st.get('peers'), list):
        return []
    out = []
    for p in st['peers']:
        if not isinstance(p, dict):
            continue
        out.append({'name': str(p.get('name') or short(p.get('host'))), 'host': str(p.get('host') or ''),
                    'address': str(p.get('address') or ''), 'online': p.get('connected') is True,
                    'relay': p.get('relay') if isinstance(p.get('relay'), bool) else None, 'via': 'hearth'})
    return out


def _from_tailscale(st):
    if st.get('BackendState') not in (None, 'Running'):
        return []
    s = st.get('Self') if isinstance(st.get('Self'), dict) else {}
    me = s.get('UserID')
    peers = st.get('Peer') if isinstance(st.get('Peer'), dict) else {}
    out = []
    for p in peers.values():
        if not isinstance(p, dict):
            continue
        if me is not None and p.get('UserID') not in (None, me):
            continue          # only your own account's devices, as before
        ips = p.get('TailscaleIPs') or []
        out.append({'name': str(p.get('HostName') or short(p.get('DNSName'))), 'host': str(p.get('DNSName') or '').rstrip('.'),
                    'address': str(ips[0]) if ips else '', 'online': p.get('Online') is True, 'relay': None, 'via': 'tailscale',
                    'os': str(p.get('OS') or '').lower()})
    return out


def peers():
    """Your other devices: the Hearth network's, then Tailscale's that the Hearth network doesn't have (by name)."""
    h = _from_hearth(hearth_status())
    seen = {short(p['name']) for p in h} | {short(p['host']) for p in h if p['host']}
    t = [p for p in _from_tailscale(tailscale_status()) if short(p['name']) not in seen and short(p['host']) not in seen]
    return h + t


def me():
    st = hearth_status()
    if st.get('running') is True:
        return {'name': short(st.get('host')), 'host': str(st.get('host') or ''), 'address': str(st.get('address') or ''), 'via': 'hearth'}
    ts = tailscale_status()
    s = ts.get('Self') if isinstance(ts.get('Self'), dict) else {}
    if ts.get('BackendState') == 'Running' and s:
        ips = s.get('TailscaleIPs') or []
        return {'name': str(s.get('HostName') or ''), 'host': str(s.get('DNSName') or '').rstrip('.'),
                'address': str(ips[0]) if ips else '', 'via': 'tailscale'}
    return {}


def hearth_ip4():
    """This device's own Hearth network address (10.77.x.x), or '' when the Hearth network isn't running here."""
    st = hearth_status()
    a = str(st.get('address') or '') if st.get('running') is True else ''
    try:
        return a if ipaddress.ip_address(a) in MINE[0] else ''
    except ValueError:
        return ''


def hearth_ip4_safe():
    """hearth_ip4() for a service: never raises (a service always starts)."""
    try:
        return hearth_ip4()
    except Exception:  # noqa: BLE001
        return ''


def reach_ok(addr):
    """An address on one of your own networks (what "Your devices only" lets in)."""
    try:
        a = ipaddress.ip_address(str(addr).split('%')[0].strip('[]'))
    except ValueError:
        return False
    return any(a in n for n in MINE if a.version == n.version)


def name_of(addr):
    a = str(addr or '').strip()
    for p in peers():
        if a and a in (p['address'], p['host']):
            return p['name']
    return ''


def _call(cmd, args, timeout=3700):
    """One Hearth Link call; RuntimeError with its own plain words when it says no."""
    if not shutil.which('hearth-link'):
        raise RuntimeError('Hearth Link isn\'t on this PC')
    try:
        r = subprocess.run(['hearth-link', 'call', cmd, json.dumps(args)], capture_output=True, text=True, timeout=timeout,
                           stdin=subprocess.DEVNULL, env=dict(os.environ, HEARTH_LINK_CALL_TIMEOUT=str(timeout)))
        v = json.loads((r.stdout or '').strip().splitlines()[-1])
    except (OSError, ValueError, IndexError, subprocess.SubprocessError):
        raise RuntimeError('Hearth Link didn\'t answer')
    if r.returncode != 0 or (isinstance(v, dict) and v.get('error') and len(v) == 1):
        raise RuntimeError(str(v.get('error') if isinstance(v, dict) else 'That didn\'t work'))
    return v if isinstance(v, dict) else {}


def send_file(peer, path):
    """A file to one of your own devices (its id, name or .hearth name) over Hearth Link; waits until it's there."""
    return _call('files.send', {'peer': str(peer), 'path': os.path.abspath(path), 'wait': True})


def is_hearth_peer(name):
    """`name` (a device's name, .hearth or Tailscale name) is one of your devices on the Hearth network."""
    n = short(name)
    return bool(n) and any(p['via'] == 'hearth' and n in (short(p['name']), short(p['host'])) for p in peers())


def urls(port, scheme='http', include_self=True, plist=None):
    """Where a service on `port` of your devices would answer: this PC first (127.0.0.1), then each of your devices
    on the Hearth network that's connected, by its .hearth name and then its address (a PC whose names aren't looked
    up here still answers by address), then Tailscale's while it's there. [(device name, url)]."""
    out = [('this PC', '%s://127.0.0.1:%d' % (scheme, port))] if include_self else []
    for p in (plist if plist is not None else peers()):
        if p.get('via') == 'hearth' and p.get('online') is False:
            continue
        for h in (p.get('host'), p.get('address')):
            if h:
                out.append((p.get('name') or short(h), '%s://%s:%d' % (scheme, h, port)))
    return out


if __name__ == '__main__':
    import sys
    what = sys.argv[1] if len(sys.argv) > 1 else 'peers'
    if what == 'peers':
        print(json.dumps(peers(), indent=1))
    elif what == 'me':
        print(json.dumps(me()))
    elif what == 'send' and len(sys.argv) > 3:
        print(json.dumps(send_file(sys.argv[2], sys.argv[3])))
    elif what == 'reach' and len(sys.argv) > 2:
        print('yes' if reach_ok(sys.argv[2]) else 'no')
    else:
        print('hearth_net.py peers | me | reach ADDRESS | send DEVICE FILE', file=sys.stderr)
        sys.exit(2)

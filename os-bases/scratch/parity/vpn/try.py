#!/usr/bin/env python3
"""Which of a work's VPNs connect, set up the way Settings does it (hearth-network vpn-add, vpn-up), to a server of the test's own (server.sh).
Connected means: what's only to be seen through the VPN is seen, and isn't any more once it's off.

  try.py ADDRESS-OF-THE-SERVER HEARTH-NETWORK [KIND...]      as root, in the system that's tried. One line for each: KIND: works | doesn't, why"""
import json
import os
import re
import subprocess
import sys
import time

server, helper = sys.argv[1:3]
only = sys.argv[3:]
KEY = 'a key that is shared by everybody'
ways = [
    ('openconnect', {'type': 'openconnect', 'protocol': 'anyconnect'}, None),
    ('openconnect, name and password given when it connects', {'type': 'openconnect', 'protocol': 'anyconnect'}, {'user': 'sam', 'password': 'correct horse'}),
    ('l2tp', {'type': 'l2tp', 'user': 'sam', 'password': 'correcthorse', 'psk': KEY}, None),
    ('ipsec, name and password', {'type': 'ipsec', 'user': 'sam', 'password': 'correct horse'}, None),
    ('ipsec, shared key', {'type': 'ipsec', 'psk': KEY}, None),
    ('sstp', {'type': 'sstp', 'user': 'sam', 'password': 'correcthorse', 'gateway': server + ':4443'}, None),
    ('pptp', {'type': 'pptp', 'user': 'sam', 'password': 'correcthorse'}, None),
]


def run(cmd, text='', most=120):
    try:
        r = subprocess.run(cmd, input=text, capture_output=True, text=True, timeout=most)
        return r.returncode, (r.stdout + r.stderr).strip()
    except subprocess.TimeoutExpired:
        return 124, 'no answer in %d seconds' % most


def ask(*a, req=None):
    code, out = run(['python3', helper, *a], json.dumps(req) if req is not None else '')
    try:
        return json.loads(out.splitlines()[-1])
    except (ValueError, IndexError):
        return {'ok': False, 'error': '%s: %s' % (code, out[-300:])}


def seen():
    return 'only for the work' in run(['curl', '-s', '-m', '4', 'http://10.66.0.1/'])[1]


def log(since):
    out = run(['journalctl', '-q', '--no-pager', '-o', 'cat', '--since', '@%d' % since, '-u', 'NetworkManager', '-t', 'nm-l2tp-service', '-t', 'charon-nm', '-t', 'pppd', '-t', 'openconnect', '-t', 'charon'])[1]
    lines = [l for l in out.splitlines() if re.search(r'vpn|ppp|l2tp|ipsec|ike|auth|secret|fail|error|openconnect', l, re.I) and 'manager: ' not in l]
    return '\n'.join('      ' + l[:210] for l in lines[-22:])


def one(name, req, given):
    if seen():
        return False, 'the page is seen without a VPN: the test is wrong', ''
    t = int(time.time()) - 1
    r = ask('vpn-add', req=dict({'gateway': server}, **dict(req, name='work ' + str(t))))
    if not r.get('uuid'):
        return False, 'not set up: %s' % r.get('error', r), ''
    u = r['uuid']
    up = ask('vpn-up', u, req=given) if given else ask('vpn-up', u)
    ok = seen()
    for _ in range(5):
        if ok or not up.get('ok'):
            break
        time.sleep(1)
        ok = seen()
    said = log(t)
    ask('vpn-down', u)
    time.sleep(2)
    gone = not seen()
    ask('vpn-remove', u)
    if ok and gone:
        return True, '', ''
    return False, 'connected, and still so after it was turned off' if ok else 'said: %s' % (up.get('error') or up), said


bad = 0
for name, req, given in ways:
    if only and req['type'] not in only:
        continue
    ok, why, said = one(name, req, given)
    bad += not ok
    print('%s: %s' % (name, 'works' if ok else "doesn't. " + why))
    if said:
        print(said)
    sys.stdout.flush()
sys.exit(1 if bad and os.environ.get('MUST') else 0)

#!/usr/bin/env python3
"""Servers for tests/secure.c: one that's in order, and others that each have one thing wrong with them. Everything is made here, for this run only.

    secure.py RUNNER secure.exe [MORE COMMANDS WITH @GOOD@ …]"""
import gzip
import http.server
import os
import re
import ssl
import subprocess
import sys
import tempfile
import threading

D = tempfile.mkdtemp()
BIG = b''.join(b'%07d\n' % i for i in range(300000))


def sh(*a):
    r = subprocess.run(a, cwd=D, capture_output=True, text=True)
    if r.returncode:
        sys.exit('%s\n%s' % (' '.join(a), r.stderr))


class Answers(http.server.BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'

    def log_message(self, *a):
        pass

    def say(self, code, body=b'', *heads):
        self.send_response(code)
        for h in heads:
            self.send_header(*h)
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        if self.command != 'HEAD':
            self.wfile.write(body)

    def do_GET(self):
        p = self.path
        if p == '/hello':
            self.say(200, b'hello from here\n', ('Last-Modified', 'Sun, 06 Nov 1994 08:49:37 GMT'), ('X-Two', 'a'), ('X-Two', 'b'))
        elif p == '/big':
            self.send_response(200)
            self.send_header('Transfer-Encoding', 'chunked')
            self.end_headers()
            for i in range(0, len(BIG), 50000):
                b = BIG[i:i + 50000]
                self.wfile.write(b'%x\r\n%s\r\n' % (len(b), b))
            self.wfile.write(b'0\r\n\r\n')
        elif p == '/packed':
            if 'gzip' in self.headers.get('Accept-Encoding', ''):
                self.say(200, gzip.compress(BIG), ('Content-Encoding', 'gzip'))
            else:
                self.say(200, b'not asked')
        elif p == '/moved':
            self.say(302, b'over there', ('Location', 'hello'))
        elif p == '/to-plain':
            self.say(302, b'', ('Location', 'http://127.0.0.1:%d/hello' % PORTS['PLAIN']))
        elif p == '/round':
            self.say(302, b'', ('Location', '/round'))
        elif p == '/set':
            self.say(200, b'', ('Set-Cookie', 'taste=good; Path=/; Secure'))
        elif p == '/get':
            self.say(200, self.headers.get('Cookie', 'none').encode())
        elif p == '/who':
            if self.headers.get('Authorization') == 'Basic bWU6c2VjcmV0':
                self.say(200, b'you')
            else:
                self.say(401, b'who?', ('WWW-Authenticate', 'Basic realm="here"'))
        elif p == '/cut':
            self.send_response(200)
            self.send_header('Content-Length', '1000')
            self.end_headers()
            self.wfile.write(b'only this')
            self.close_connection = True
        elif p == '/ca.crl':
            self.say(200, open(D + '/ca.crl.der', 'rb').read())
        else:
            self.say(404, b'nothing here')

    do_HEAD = do_GET

    def do_POST(self):
        b = self.rfile.read(int(self.headers.get('Content-Length', 0)))
        self.say(200, b'%s %s %s' % (self.headers.get('Content-Type', '-').encode(), self.headers.get('X-Mine', '-').encode(), b))


class Server(http.server.ThreadingHTTPServer):
    daemon_threads = True

    def finish_request(self, s, a):
        try:
            if CONTEXTS.get(self.server_port):
                s = CONTEXTS[self.server_port].wrap_socket(s, server_side=True)
            super().finish_request(s, a)
        except OSError:
            pass    # (one that refuses us hangs up: that's what's tested)


PORTS, CONTEXTS = {}, {}


def serve(name, cert=None, **how):
    s = Server(('127.0.0.1', 0), Answers)
    PORTS[name] = s.server_port
    if cert:
        c = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        c.load_cert_chain(D + '/' + cert + '.pem', D + '/' + cert + '.key')
        for k, v in how.items():
            setattr(c, k, v)
        CONTEXTS[s.server_port] = c
    threading.Thread(target=s.serve_forever, daemon=True).start()


serve('PLAIN')
open(D + '/ca.conf', 'w').write('''[ca]
default_ca = it
[it]
database = %(d)s/index
serial = %(d)s/serial
new_certs_dir = %(d)s
default_md = sha256
policy = any
default_crl_days = 30
crlnumber = %(d)s/crlnumber
crl_extensions = list
unique_subject = no
copy_extensions = none
[list]
authorityKeyIdentifier = keyid
[any]
commonName = supplied
[top]
basicConstraints = critical,CA:TRUE
keyUsage = critical,keyCertSign,cRLSign
subjectKeyIdentifier = hash
[between]
basicConstraints = critical,CA:TRUE,pathlen:0
keyUsage = critical,keyCertSign,cRLSign
subjectKeyIdentifier = hash
authorityKeyIdentifier = keyid
[here]
subjectAltName = DNS:localhost,IP:127.0.0.1
extendedKeyUsage = serverAuth
authorityKeyIdentifier = keyid
[listed]
subjectAltName = DNS:localhost,IP:127.0.0.1
extendedKeyUsage = serverAuth
crlDistributionPoints = URI:http://127.0.0.1:%(p)d/ca.crl
[elsewhere]
subjectAltName = DNS:other.example
extendedKeyUsage = serverAuth
[visitor]
subjectAltName = DNS:localhost,IP:127.0.0.1
extendedKeyUsage = clientAuth
''' % {'d': D, 'p': PORTS['PLAIN']})
open(D + '/index', 'w').close()
for f in 'serial', 'crlnumber':
    open(D + '/' + f, 'w').write('1000\n')
for ca in 'ca', 'stranger':
    sh('openssl', 'req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-keyout', ca + '.key', '-out', ca + '.pem', '-days', '30', '-subj', '/O=Tests/CN=The one for tests ' + ca, '-addext', 'keyUsage=critical,keyCertSign,cRLSign')


def made(name, kind, ca='ca', start=None, end=None, key=('ec', '-pkeyopt', 'ec_paramgen_curve:prime256v1')):
    sh('openssl', 'req', '-newkey', key[0], *key[1:], '-nodes', '-keyout', name + '.key', '-out', name + '.csr', '-subj', '/CN=' + name)
    sh('openssl', 'ca', '-batch', '-notext', '-config', 'ca.conf', '-cert', ca + '.pem', '-keyfile', ca + '.key', '-in', name + '.csr', '-out', name + '.pem', '-extensions', kind, '-startdate', start or '20200101000000Z', '-enddate', end or '20991231235959Z')


made('between', 'between', key=('rsa:2048',))
made('good', 'here', 'between')
open(D + '/good.pem', 'a').write(open(D + '/between.pem').read())
made('old', 'here', end='20210101000000Z')
made('elsewhere', 'elsewhere')
made('unknown', 'here', 'stranger')
made('stranger2', 'here', 'stranger')
open(D + '/stranger2.pem', 'a').write(open(D + '/stranger.pem').read())
made('visitor', 'visitor')
made('listed', 'listed')
made('revoked', 'listed')
sh('openssl', 'ca', '-config', 'ca.conf', '-cert', 'ca.pem', '-keyfile', 'ca.key', '-revoke', 'revoked.pem')
sh('openssl', 'ca', '-config', 'ca.conf', '-cert', 'ca.pem', '-keyfile', 'ca.key', '-gencrl', '-out', 'ca.crl')
sh('openssl', 'crl', '-in', 'ca.crl', '-outform', 'DER', '-out', 'ca.crl.der')
serve('GOOD', 'good')
serve('GOOD12', 'good', maximum_version=ssl.TLSVersion.TLSv1_2)
serve('STRANGER', 'stranger2')
for n in 'old', 'elsewhere', 'unknown', 'visitor', 'listed', 'revoked':
    serve(n.upper(), n)
env = dict(os.environ, SSL_CERT_FILE=D + '/ca.pem', **{'PORT_' + k: str(v) for k, v in PORTS.items()})
for k in [k for k in env if k.lower().endswith('_proxy')]:
    del env[k]
code = subprocess.run(sys.argv[1:3], env=env, timeout=100).returncode
# (and programs people use: each line of MORE is one, with what it has to say after " => " and the code it ends with after " = ")
for l in filter(str.strip, os.environ.get('MORE', '').splitlines()):
    what, want, end = re.fullmatch(r'\s*(.*?) => (.*) = (\d+|!0)\s*', l).groups()
    a = [re.sub(r'@(\w+)@', lambda m: str(PORTS[m.group(1)]), x) for x in what.split()]
    r = subprocess.run(a, env=env, timeout=60, capture_output=True, text=True)
    ok = re.search(want, r.stdout + r.stderr) and (r.returncode != 0 if end == '!0' else r.returncode == int(end))
    print(('right: ' if ok else 'WRONG: ') + ' '.join(a) + ('' if ok else ' ended with %d\n%s' % (r.returncode, (r.stdout + r.stderr)[-900:])))
    if not ok:
        code = code if code not in (0, 74) else 9
sys.exit(code)

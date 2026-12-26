#!/usr/bin/env python3
"""A pretend hearthos.fun on a bad line, for tests.d/77-updates-whole.sh: https, files from a folder (going on from the middle works), but
connections are cut off, stand still, are refused for a moment, and one server can't go on from the middle.
  badnet.py FOLDER CERT KEY PORT LOG
What each address does the first times it's asked: FOLDER/trouble.json, {"/path": ["cut", "still", "503", "norange", "slow"...]}, then it works.
FOLDER/moved.json, {"/a/": "https://other/b/"}: what's under the first is sent on to the second (as GitHub does with a release's files).
Every answer is a line in LOG: PATH FROM SENT WHAT"""
import json
import os
import ssl
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

FOLDER, CERT, KEY, PORT, LOG = sys.argv[1:6]
lock, asked = threading.Lock(), {}


class One(BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'

    def log_message(self, *a):
        pass

    def do_GET(self):
        path = self.path.split('?')[0]
        try:
            with open(os.path.join(FOLDER, 'trouble.json')) as f:
                what = json.load(f).get(path, [])
        except (OSError, ValueError):
            what = []
        with lock:
            n = asked[path] = asked.get(path, 0) + 1
        how = what[n - 1] if n <= len(what) else 'fine'
        file = os.path.join(FOLDER, path.lstrip('/'))
        try:
            with open(os.path.join(FOLDER, 'moved.json')) as f:
                to = next((b + path[len(a):] for a, b in json.load(f).items() if path.startswith(a)), None)
        except (OSError, ValueError):
            to = None
        if to:
            self.send_response(302)
            self.send_header('Location', to)
            self.send_header('Content-Length', '0')
            self.end_headers()
            with lock, open(LOG, 'a') as f:
                f.write('%s 0 0 sent-on\n' % path)
            return
        start, sent, close = 0, 0, True
        try:
            if how == '503' or '..' in path or not os.path.isfile(file):
                self.send_response(503 if how == '503' else 404)
                self.send_header('Content-Length', '0')
                self.end_headers()
                close = False
                return
            size = os.path.getsize(file)
            r = self.headers.get('Range', '')
            if r.startswith('bytes=') and how != 'norange':
                start = int(r[6:].split('-')[0] or 0)
                if start >= size:
                    self.send_response(416)
                    self.send_header('Content-Range', 'bytes */%d' % size)
                    self.send_header('Content-Length', '0')
                    self.end_headers()
                    return
                self.send_response(206)
                self.send_header('Content-Range', 'bytes %d-%d/%d' % (start, size - 1, size))
            else:
                self.send_response(200)
            self.send_header('Content-Length', str(size - start))
            self.end_headers()
            stop = {'cut': (size - start) // 3, 'still': (size - start) // 4}.get(how, size)
            with open(file, 'rb') as f:
                f.seek(start)
                while b := f.read(min(1 << 18, max(0, stop - sent))):
                    self.wfile.write(b)
                    sent += len(b)
                    if how == 'slow':
                        time.sleep(0.02)
            if how == 'still':
                self.wfile.flush()
                time.sleep(50)
            close = how in ('cut', 'still')
        except (OSError, ssl.SSLError) as e:
            how += ' (%s)' % type(e).__name__
        finally:
            self.close_connection = close
            with lock, open(LOG, 'a') as f:
                f.write('%s %d %d %s\n' % (path, start, sent, how))


s = ThreadingHTTPServer(('127.0.0.1', int(PORT)), One)
s.daemon_threads = True
c = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
c.load_cert_chain(CERT, KEY)
s.socket = c.wrap_socket(s.socket, server_side=True, do_handshake_on_connect=False)
print('ready', flush=True)
s.serve_forever()

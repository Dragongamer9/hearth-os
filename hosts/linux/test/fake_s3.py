"""A stand-in for Cloudflare R2 on 127.0.0.1 for the model storage tests (test_model_store.py, test_model_mirror.py):
S3's HEAD, GET (with Range), PUT, ListObjectsV2, multipart (start, part, list parts, complete, abort). Every request's
SigV4 signature is checked with the key it knows; a wrong key gets 403 SignatureDoesNotMatch, as R2 answers."""
import datetime
import hashlib
import http.server
import os
import re
import sys
import threading
import urllib.parse

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'desktop', 'shell'))
import hearth_model_store as ms  # noqa: E402

ACCESS = 'AKIAHEARTHTEST000001'
SECRET = 'hearthTestSecretKey/abcdefghijklmnop0123'


class FakeS3:
    def __init__(self, bucket='hearth-models'):
        self.bucket = bucket
        self.objects = {}
        self.uploads = {}
        self.log = []
        self.fail_part_after = None          # stop answering parts after this many (a stopped upload)
        self.parts_put = 0
        self.down = False
        fake = self

        class H(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def _auth_ok(self, body):
                a = self.headers.get('Authorization') or ''
                m = re.match(r'AWS4-HMAC-SHA256 Credential=([^/]+)/(\d{8})/auto/s3/aws4_request, SignedHeaders=([^,]+), Signature=([0-9a-f]{64})$', a)
                if not m or m.group(1) != ACCESS:
                    return False
                names = m.group(3).split(';')
                hd = {n: self.headers.get(n) or '' for n in names if n not in ('host', 'x-amz-date', 'x-amz-content-sha256')}
                when = datetime.datetime.strptime(self.headers.get('x-amz-date'), '%Y%m%dT%H%M%SZ').replace(tzinfo=datetime.timezone.utc)
                ph = self.headers.get('x-amz-content-sha256')
                if body is not None and ph != hashlib.sha256(body).hexdigest():
                    return False
                url = 'http://%s%s' % (self.headers.get('Host'), self.path)
                want = ms.sign(self.command, url, hd, ph, ACCESS, SECRET, now=when)['Authorization']
                return want == a

            def _send(self, code, body=b'', headers=None):
                self.send_response(code)
                for k, v in (headers or {}).items():
                    self.send_header(k, v)
                self.send_header('Content-Length', str(len(body)))
                self.end_headers()
                if self.command != 'HEAD':
                    self.wfile.write(body)

            def _err(self, code, s3code):
                self._send(code, ('<?xml version="1.0"?><Error><Code>%s</Code></Error>' % s3code).encode())

            def handle_one(self):
                n = int(self.headers.get('Content-Length') or 0)
                body = self.rfile.read(n) if n else b''
                fake.log.append((self.command, self.path))
                if fake.down:
                    self.close_connection = True
                    return
                if not self._auth_ok(body):
                    return self._err(403, 'SignatureDoesNotMatch')
                u = urllib.parse.urlsplit(self.path)
                q = dict(urllib.parse.parse_qsl(u.query, keep_blank_values=True))
                parts = urllib.parse.unquote(u.path).lstrip('/').split('/', 1)
                if parts[0] != fake.bucket:
                    return self._err(404, 'NoSuchBucket')
                key = parts[1] if len(parts) > 1 else ''
                c = self.command
                if not key and c == 'GET':
                    keys = sorted(k for k in fake.objects if k.startswith(q.get('prefix', '')))
                    start = int(q.get('continuation-token') or 0)
                    most = int(q.get('max-keys') or 1000)
                    page = keys[start:start + most]
                    more = start + most < len(keys)
                    xml = '<ListBucketResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/">%s<IsTruncated>%s</IsTruncated>%s</ListBucketResult>' % (
                        ''.join('<Contents><Key>%s</Key><Size>%d</Size></Contents>' % (k, len(fake.objects[k])) for k in page),
                        'true' if more else 'false', '<NextContinuationToken>%d</NextContinuationToken>' % (start + most) if more else '')
                    return self._send(200, xml.encode())
                if 'uploads' in q and c == 'POST':
                    uid = 'up%d' % (len(fake.uploads) + 1)
                    fake.uploads[uid] = {'key': key, 'parts': {}}
                    return self._send(200, ('<InitiateMultipartUploadResult><UploadId>%s</UploadId></InitiateMultipartUploadResult>' % uid).encode())
                if 'uploadId' in q:
                    up = fake.uploads.get(q['uploadId'])
                    if not up or up['key'] != key:
                        return self._err(404, 'NoSuchUpload')
                    if c == 'PUT':
                        if fake.fail_part_after is not None and fake.parts_put >= fake.fail_part_after:
                            self.close_connection = True
                            return
                        fake.parts_put += 1
                        et = hashlib.md5(body).hexdigest()
                        up['parts'][int(q['partNumber'])] = (et, body)
                        return self._send(200, b'', {'ETag': '"%s"' % et})
                    if c == 'GET':
                        return self._send(200, ('<ListPartsResult>%s</ListPartsResult>' % ''.join(
                            '<Part><PartNumber>%d</PartNumber><ETag>"%s"</ETag></Part>' % (i, p[0]) for i, p in sorted(up['parts'].items()))).encode())
                    if c == 'POST':
                        nums = [int(x) for x in re.findall(rb'<PartNumber>(\d+)</PartNumber>', body)]
                        fake.objects[key] = b''.join(up['parts'][i][1] for i in nums)
                        del fake.uploads[q['uploadId']]
                        return self._send(200, b'<CompleteMultipartUploadResult/>')
                    if c == 'DELETE':
                        del fake.uploads[q['uploadId']]
                        return self._send(204)
                if c == 'PUT':
                    fake.objects[key] = body
                    return self._send(200, b'', {'ETag': '"%s"' % hashlib.md5(body).hexdigest()})
                if key not in fake.objects:
                    return self._err(404, 'NoSuchKey')
                data = fake.objects[key]
                if c == 'HEAD':
                    self.send_response(200)
                    self.send_header('Content-Length', str(len(data)))
                    self.end_headers()
                    return
                rng = re.match(r'bytes=(\d+)-$', self.headers.get('Range') or '')
                if rng:
                    s = int(rng.group(1))
                    if s >= len(data):
                        return self._err(416, 'InvalidRange')
                    return self._send(206, data[s:])
                return self._send(200, data)

            do_GET = do_PUT = do_POST = do_DELETE = do_HEAD = handle_one

        self.server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), H)
        self.port = self.server.server_address[1]
        self.endpoint = 'http://127.0.0.1:%d' % self.port
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def close(self):
        self.server.shutdown()
        self.server.server_close()


class Files:
    """A plain http server for a model's original source (its files by path)."""
    def __init__(self, files):
        self.files = files
        self.hits = []
        me = self

        class H(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def do_GET(self):
                me.hits.append(self.path)
                data = me.files.get(self.path)
                if data is None:
                    self.send_response(404)
                    self.send_header('Content-Length', '0')
                    self.end_headers()
                    return
                self.send_response(200)
                self.send_header('Content-Length', str(len(data)))
                self.end_headers()
                self.wfile.write(data)
        self.server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), H)
        self.base = 'http://127.0.0.1:%d' % self.server.server_address[1]
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def close(self):
        self.server.shutdown()
        self.server.server_close()

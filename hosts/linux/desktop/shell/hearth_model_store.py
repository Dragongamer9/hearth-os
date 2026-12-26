#!/usr/bin/env python3
"""hearth_model_store: Hearth's model storage (docs/MODEL-STORAGE.md; Settings › Hearth › AI › Model storage).

Your own copy of every AI model file Hearth downloads, in your own private Cloudflare R2 bucket (the owner, Dec 20,
2026: "self host all the AI models"; for you only, never public or shared). Every part of Hearth that downloads model
files asks here first:

  - the file is in your bucket (keyed by where it came from: hf/<repo>/<commit>/<path>, github/<owner>/<repo>/<tag>/<name>,
    ollama/<namespace>/<model>/<digest>): it comes from R2;
  - it isn't, R2 isn't set up, R2 can't be reached or your key is wrong: it comes from its original source, as before,
    and the reason is kept (Settings shows it: red flags 20 and 22);
  - either way the file is checked against the hash its original source published (Hugging Face's SHA-256 or git blob
    hash, whisper.cpp's SHA-1, Ollama's digest, a maker's release SHA-256). A copy from R2 that doesn't match is thrown
    away and the file comes from the source. R2 is only a faster, always-there copy.

Uploads: "Upload what this PC has" sends every model file already on this PC that your bucket doesn't have (multipart
for big files, resumed where it stopped); "Keep uploading new ones" (off until you turn it on) sends each model after
its Get. Uploads run in their own low-priority job and wait while a game runs.

R2 speaks S3: each request is signed here (AWS Signature Version 4, region "auto", Python's standard library only), so
nothing has to be installed. Your Access Key ID and Secret are kept in the system's password store (secret-tool, like
Hearth Forge's Hugging Face and Tripo3D keys), never in a file, never on a command line, never printed. The endpoint,
bucket and the Keep uploading switch are in ~/.config/nimbus/model-storage.json (hearth_settings_io: only the key you
change, .bak kept; nothing changes by itself).

  hearth_model_store.py status                   live: connected?, what's stored, the cost, uploads, last fallbacks
  hearth_model_store.py connect                  {"endpoint","bucket","accessKeyId","secretAccessKey"} on stdin
                                                 (HEARTH_INPUT): kept, then tested
  hearth_model_store.py test | remove            test the connection | forget the keys (your bucket stays as it is)
  hearth_model_store.py set keepUploading on|off
  hearth_model_store.py upload-all | upload-stop the upload job (upload-run is the job itself)
  hearth_model_store.py pictures-restore         your picture models (ComfyUI's models folders) from your bucket onto
                                                 this PC, each checked against its SHA-256
  hearth_model_store.py local                    the model files on this PC and their keys
  hearth_model_store.py fetch KEY DEST (--sha256 H | --sha1 H | --blob H) [--size N]
                                                 one file from R2 only (exit 3: not there / not set up: get it from its
                                                 source, then `got`); for parts not written in Python (Hearth Listen)
  hearth_model_store.py got KEY PATH             a file just got from its source: uploaded when Keep uploading is on
"""
import calendar
import datetime
import fcntl
import hashlib
import hmac
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.realpath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)
try:
    import hearth_settings_io as sio  # noqa: E402  (Mantel's copy; Hearth Forge's copy only reads settings)
except ImportError:  # pragma: no cover
    sio = None

HOME = os.path.expanduser('~')
CONFIG_HOME = os.environ.get('XDG_CONFIG_HOME') or os.path.join(HOME, '.config')
SETTINGS = os.path.join(CONFIG_HOME, 'nimbus', 'model-storage.json')
STATE_DIR = os.path.join(os.environ.get('XDG_STATE_HOME') or os.path.join(HOME, '.local', 'state'), 'hearth', 'model-storage')
STATE = os.path.join(STATE_DIR, 'state.json')
QUEUE = os.path.join(STATE_DIR, 'queue.json')
WORKER_LOCK = os.path.join(STATE_DIR, 'upload.lock')
DEFAULTS = {'endpoint': '', 'bucket': 'hearth-models', 'keepUploading': False}
SECRET_ATTRS = ['hearth-app', 'model-storage', 'key']
REGION = 'auto'
FREE_GB = 10.0
PRICE_GB_MONTH = 0.015
PRICE_GB_MONTH_2027 = 0.0185      # Cloudflare: standard storage for existing pay-as-you-go accounts from March 15, 2027
PART = 64 << 20                      # multipart above this; each part this big (R2: 5 MiB to 5 GiB, all but the last equal)
MAX_PARTS = 10000
EMPTY_SHA = hashlib.sha256(b'').hexdigest()
KEY_RE = re.compile(r'^(hf|github|ollama|url|comfy)/[A-Za-z0-9._+@=:-]+(/[A-Za-z0-9._+@=:-]+)*$')
BUCKET_RE = re.compile(r'^[a-z0-9][a-z0-9-]{1,61}[a-z0-9]$')
ACCESS_RE = re.compile(r'^[A-Za-z0-9]{16,128}$')
SECRET_RE = re.compile(r'^[A-Za-z0-9/+=._-]{16,256}$')
UA = 'Hearth-OS model storage'


class Fail(Exception):
    pass


class NotThere(Exception):
    """The object isn't in the bucket."""


# ------------------------------------------------------------------ settings and keys (only you change them)

def load():
    d = {}
    if os.path.exists(SETTINGS):
        try:
            if sio:
                d = sio.load_json(SETTINGS, {}, repair=False)
            else:
                with open(SETTINGS, encoding='utf-8') as f:
                    d = json.load(f)
        except (OSError, ValueError):
            d = {}
    d = dict(d) if isinstance(d, dict) else {}
    for k, v in DEFAULTS.items():
        d.setdefault(k, v)
    return d


def endpoint_ok(url):
    """Your R2 endpoint: https://<account id>.r2.cloudflarestorage.com (or a jurisdiction's, like .eu.). In the tests:
    a stand-in on this PC (http://127.0.0.1:PORT) when HEARTH_MODEL_STORE_TEST is set."""
    u = urllib.parse.urlparse(url or '')
    h = (u.hostname or '').lower()
    if u.path not in ('', '/') or u.query or u.username:
        return False
    if os.environ.get('HEARTH_MODEL_STORE_TEST') and u.scheme == 'http' and h == '127.0.0.1':
        return True
    return u.scheme == 'https' and bool(re.fullmatch(r'[a-f0-9]{32}(\.[a-z]{2,4})?\.r2\.cloudflarestorage\.com', h))


def _secret_tool(args, input_text=None, timeout=20):
    if os.environ.get('HEARTH_MODEL_STORE_KEYS'):        # tests only: a file standing in for the password store
        return _fake_secret(args, input_text)
    if not shutil.which('secret-tool'):
        return 127, ''
    try:
        p = subprocess.run(['secret-tool'] + args, input=input_text, capture_output=True, text=True, timeout=timeout)
        return p.returncode, p.stdout
    except (OSError, subprocess.SubprocessError):
        return 127, ''


def _fake_secret(args, input_text):
    path = os.environ['HEARTH_MODEL_STORE_KEYS']
    try:
        with open(path) as f:
            d = json.load(f)
    except (OSError, ValueError):
        d = {}
    name = args[-1]
    if args[0] == 'lookup':
        return (0, d[name]) if name in d else (1, '')
    if args[0] == 'store':
        d[name] = input_text or ''
    elif args[0] == 'clear':
        d.pop(name, None)
    with open(path, 'w') as f:
        json.dump(d, f)
    return 0, ''


def keys():
    """(access key id, secret) from the password store, or ('', '')."""
    a = _secret_tool(['lookup'] + SECRET_ATTRS + ['access-key-id'])
    s = _secret_tool(['lookup'] + SECRET_ATTRS + ['secret-access-key'])
    if a[0] != 0 or s[0] != 0:
        return '', ''
    return a[1].strip(), s[1].strip()


def config():
    """Everything a request needs, or None when model storage isn't set up (then every part uses its source)."""
    d = load()
    if not d.get('endpoint'):
        return None
    if not endpoint_ok(d['endpoint']) or not BUCKET_RE.fullmatch(str(d.get('bucket') or '')):
        return None
    ak, sk = keys()
    if not ak or not sk:
        return None
    return {'endpoint': d['endpoint'].rstrip('/'), 'bucket': d['bucket'], 'access': ak, 'secret': sk,
            'keepUploading': d.get('keepUploading') is True}


# ------------------------------------------------------------------ AWS Signature Version 4 (S3, as R2 takes it)

def _q(s, safe='-_.~'):
    return urllib.parse.quote(s, safe=safe)


def sign(method, url, headers, payload_hash, access, secret, now=None, region=REGION, service='s3'):
    """The headers to send: HEADERS plus x-amz-date, x-amz-content-sha256 and Authorization (SigV4)."""
    u = urllib.parse.urlsplit(url)
    t = now or datetime.datetime.now(datetime.timezone.utc)
    amz = t.strftime('%Y%m%dT%H%M%SZ')
    day = amz[:8]
    h = {k.lower(): ' '.join(str(v).strip().split()) for k, v in headers.items()}
    h['host'] = u.netloc
    h['x-amz-date'] = amz
    h['x-amz-content-sha256'] = payload_hash
    names = sorted(h)
    canon_headers = ''.join('%s:%s\n' % (n, h[n]) for n in names)
    signed = ';'.join(names)
    pairs = urllib.parse.parse_qsl(u.query, keep_blank_values=True)
    canon_query = '&'.join('%s=%s' % (_q(k), _q(v)) for k, v in sorted(pairs))
    canon_uri = _q(urllib.parse.unquote(u.path) or '/', safe='-_.~/')
    canon = '\n'.join([method, canon_uri, canon_query, canon_headers, signed, payload_hash])
    scope = '%s/%s/%s/aws4_request' % (day, region, service)
    to_sign = '\n'.join(['AWS4-HMAC-SHA256', amz, scope, hashlib.sha256(canon.encode()).hexdigest()])
    k = hmac.new(('AWS4' + secret).encode(), day.encode(), hashlib.sha256).digest()
    for part in (region, service, 'aws4_request'):
        k = hmac.new(k, part.encode(), hashlib.sha256).digest()
    sig = hmac.new(k, to_sign.encode(), hashlib.sha256).hexdigest()
    out = {k2: v for k2, v in h.items() if k2 != 'host'}
    out['Authorization'] = 'AWS4-HMAC-SHA256 Credential=%s/%s, SignedHeaders=%s, Signature=%s' % (access, scope, signed, sig)
    return out


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *a, **k):
        return None              # a signed request is never sent anywhere else


_OPENER = urllib.request.build_opener(_NoRedirect)


def key_ok(key):
    return bool(KEY_RE.fullmatch(key or '')) and '..' not in key.split('/') and len(key) <= 900


def object_url(c, key='', query=''):
    path = '/%s' % c['bucket'] + ('/' + _q(key, safe='-_.~/') if key else '')
    return c['endpoint'] + path + ('?' + query if query else '')


def request(c, method, key='', query='', body=None, headers=None, timeout=30, payload_hash=None):
    """One signed request: the response (the caller closes it). HTTP errors raise urllib.error.HTTPError."""
    if key and not key_ok(key):
        raise Fail('not a model storage key: %s' % key)
    url = object_url(c, key, query)
    if payload_hash is None:
        payload_hash = hashlib.sha256(body).hexdigest() if isinstance(body, (bytes, bytearray)) else EMPTY_SHA
    hd = dict(headers or {})
    if isinstance(body, (bytes, bytearray)):
        hd['Content-Length'] = str(len(body))
    signed = sign(method, url, hd, payload_hash, c['access'], c['secret'])
    signed['User-Agent'] = UA
    req = urllib.request.Request(url, data=body, method=method, headers=signed)
    return _OPENER.open(req, timeout=timeout)


def why(e):
    """An error from R2 in plain words."""
    if isinstance(e, urllib.error.HTTPError):
        code = ''
        try:
            code = (ET.fromstring(e.read(65536)).findtext('Code') or '')
        except (ET.ParseError, OSError, ValueError):
            pass
        if e.code in (401, 403) or code in ('InvalidAccessKeyId', 'SignatureDoesNotMatch', 'AccessDenied'):
            return 'R2 didn\'t take your key (%s): check the Access Key ID and Secret, and that the token can read and write the bucket' % (code or e.code)
        if code == 'NoSuchBucket' or (e.code == 404 and not code):
            return 'R2 has no bucket by that name in this account'
        return 'R2 answered %s%s' % (e.code, ' (%s)' % code if code else '')
    if isinstance(e, (urllib.error.URLError, OSError)):
        return 'R2 can\'t be reached (%s)' % (getattr(e, 'reason', None) or e)
    return str(e)


def head(c, key):
    """(size, etag) of an object, or None when it isn't there."""
    try:
        with request(c, 'HEAD', key, timeout=20) as r:
            return int(r.headers.get('Content-Length') or 0), (r.headers.get('ETag') or '').strip('"')
    except urllib.error.HTTPError as e:
        if e.code == 404:
            return None
        raise


def listing(c, prefix='', most=0):
    """Every object (key → size) in the bucket under PREFIX (ListObjectsV2, 1000 at a time)."""
    out, token = {}, ''
    while True:
        q = 'list-type=2&max-keys=1000' + ('&prefix=' + _q(prefix) if prefix else '') + ('&continuation-token=' + _q(token) if token else '')
        with request(c, 'GET', '', q, timeout=30) as r:
            root = ET.fromstring(r.read(32 << 20))
        ns = root.tag.split('}')[0] + '}' if root.tag.startswith('{') else ''
        for el in root.findall(ns + 'Contents'):
            out[el.findtext(ns + 'Key') or ''] = int(el.findtext(ns + 'Size') or 0)
        token = root.findtext(ns + 'NextContinuationToken') or ''
        if (root.findtext(ns + 'IsTruncated') or '').lower() != 'true' or not token or (most and len(out) >= most):
            return out


def put_small(c, key, data):
    with request(c, 'PUT', key, body=data, headers={'Content-Type': 'application/octet-stream'}, timeout=300):
        pass


def get_bytes(c, key, limit=64 << 20):
    try:
        with request(c, 'GET', key, timeout=60) as r:
            return r.read(limit)
    except urllib.error.HTTPError as e:
        if e.code == 404:
            raise NotThere(key)
        raise


# ------------------------------------------------------------------ state (progress, last fallbacks), not settings

def _read(path, default):
    try:
        with open(path, encoding='utf-8') as f:
            v = json.load(f)
        return v if isinstance(v, type(default)) else default
    except (OSError, ValueError):
        return default


def _write(path, v):
    os.makedirs(os.path.dirname(path), mode=0o700, exist_ok=True)
    fd, tmp = tempfile.mkstemp(dir=os.path.dirname(path), prefix='.tmp-')
    with os.fdopen(fd, 'w') as f:
        json.dump(v, f)
    os.replace(tmp, path)


def state():
    return _read(STATE, {})


def state_set(**kw):
    os.makedirs(STATE_DIR, mode=0o700, exist_ok=True)
    with open(os.path.join(STATE_DIR, '.state.lock'), 'w') as lk:
        fcntl.flock(lk, fcntl.LOCK_EX)
        s = state()
        s.update(kw)
        _write(STATE, s)
    return s


def note_fallback(key, reason):
    """Why a file came from its source instead of R2: kept (the last 20) for Settings to show."""
    try:
        s = state()
        fb = [f for f in s.get('fallbacks') or [] if isinstance(f, dict)][-19:]
        fb.append({'key': key, 'why': reason[:300], 'at': int(time.time())})
        state_set(fallbacks=fb)
    except OSError:
        pass


def game_running():
    """Game Mode or a game is running: gamescope, or Hearth's hearth-playing file (as Hearth Forge and the home server)."""
    if os.environ.get('HEARTH_MODEL_STORE_PLAYING'):           # tests: a file that stands for "a game is running"
        return os.path.exists(os.environ['HEARTH_MODEL_STORE_PLAYING'])
    try:
        for pid in os.listdir('/proc'):
            if pid.isdigit():
                try:
                    with open('/proc/%s/comm' % pid) as f:
                        if f.read().strip() in ('gamescope', 'gamescope-wl'):
                            return True
                except OSError:
                    pass
    except OSError:
        pass
    rt = os.environ.get('XDG_RUNTIME_DIR') or '/run/user/%d' % os.getuid()
    return os.path.exists(os.path.join(rt, 'hearth-playing'))


# ------------------------------------------------------------------ getting a file: R2 first, then its source

def _hasher(check):
    if check.get('sha256'):
        return hashlib.sha256(), check['sha256'].lower()
    if check.get('sha1'):
        return hashlib.sha1(), check['sha1'].lower()
    if check.get('blob'):
        return hashlib.sha1(b'blob %d\0' % int(check.get('size') or 0)), check['blob'].lower()
    if re.fullmatch(r'[0-9a-f]{8,63}', check.get('sha256Prefix') or ''):
        # a maker who puts the start of the SHA-256 in the file's name (torch hub's way): checked as Hearth Forge does
        return hashlib.sha256(), 'prefix:' + check['sha256Prefix']
    return None, ''


def _matches(h, want):
    d = h.hexdigest()
    return d.startswith(want[7:]) if want.startswith('prefix:') else d == want


def from_r2(key, dest, check, progress=None, c=None):
    """KEY from your bucket to DEST, checked against CHECK ({sha256 | sha1 | blob, size}); True when it came. Never
    raises: anything wrong is kept as the reason and False comes back (the caller gets it from its source)."""
    c = c or config()
    if not c:
        return False
    h, want = _hasher(check)
    if not h or not want:
        note_fallback(key, 'Hearth has no published hash for it, so a copy from R2 couldn\'t be checked')
        return False
    size = int(check.get('size') or 0)
    part = dest + '.r2part'
    try:
        os.makedirs(os.path.dirname(dest) or '.', exist_ok=True)
        got = os.path.getsize(part) if os.path.isfile(part) else 0
        if size and got > size or (got and not size):
            os.remove(part)
            got = 0
        if got:
            with open(part, 'rb') as f:
                for chunk in iter(lambda: f.read(8 << 20), b''):
                    h.update(chunk)
        hd = {'Range': 'bytes=%d-' % got} if got else {}
        try:
            r = request(c, 'GET', key, headers=hd, timeout=60)
        except urllib.error.HTTPError as e:
            if e.code == 404:
                note_fallback(key, 'not in your bucket yet')
                return False
            if e.code == 416 and got:
                r = None
            else:
                raise
        if r is not None:
            with r, open(part, 'ab' if got and r.status == 206 else 'wb') as out:
                if got and r.status != 206:
                    h, _ = _hasher(check)
                    got = 0
                for chunk in iter(lambda: r.read(4 << 20), b''):
                    got += len(chunk)
                    if size and got > size:
                        raise Fail('R2\'s copy is bigger than the file its source published')
                    h.update(chunk)
                    out.write(chunk)
                    if progress:
                        progress(len(chunk))
        if size and got != size:
            raise Fail('R2\'s copy stopped at %d of %d bytes' % (got, size))
        if not _matches(h, want):
            os.remove(part)
            note_fallback(key, 'R2\'s copy didn\'t match the hash its source published: thrown away, got from the source')
            return False
        os.replace(part, dest)
        return True
    except (urllib.error.URLError, OSError, Fail, ValueError) as e:
        note_fallback(key, why(e))
        return False


def get(key, dest, check, original, progress=None):
    """KEY to DEST: from R2 when it's there (checked), else ORIGINAL() gets it from its source as before (and checks it
    itself). After a source download, it's uploaded when Keep uploading is on. 'r2' or 'source'."""
    if key_ok(key) and os.environ.get('HEARTH_MODEL_STORE_OFF') != '1' and from_r2(key, dest, check, progress):
        return 'r2'
    original()
    if key_ok(key):
        got(key, dest)
    return 'source'


def got(key, path):
    """A file just got from its source: queued and sent (in the upload job) when Keep uploading is on."""
    try:
        d = load()
        if d.get('keepUploading') is not True or not d.get('endpoint') or not key_ok(key) or not os.path.isfile(path):
            return False
        os.makedirs(STATE_DIR, mode=0o700, exist_ok=True)
        with open(os.path.join(STATE_DIR, '.queue.lock'), 'w') as lk:
            fcntl.flock(lk, fcntl.LOCK_EX)
            q = [x for x in _read(QUEUE, []) if isinstance(x, dict) and x.get('key') != key]
            q.append({'key': key, 'path': os.path.realpath(path)})
            _write(QUEUE, q)
        start_job('queue')
        return True
    except OSError:
        return False


def got_hub(hub):
    """After huggingface_hub downloaded into HUB (its own cache layout): each file queued like `got`."""
    files = []
    _hub_files(hub, files, set())
    return sum(1 for x in files if got(x['key'], x['path']))


# Hugging Face's own cache (~/.cache/huggingface/hub, what huggingface_hub's snapshot_download reads): seeded from R2
def hf_seed(repo, files, commit, hub):
    """Each of FILES ([{path, size, sha256 | blob}], at COMMIT) that's in your bucket goes into Hugging Face's cache
    (blobs/<hash> and the snapshot's link), so huggingface_hub finds it there and downloads only what's left. The
    number of files that came from R2."""
    c = config()
    if not c or not re.fullmatch(r'[0-9a-f]{40}', commit or ''):
        return 0
    base = os.path.join(hub, 'models--' + repo.replace('/', '--'))
    n = 0
    for f in files:
        etag = f.get('sha256') or f.get('blob')
        if not etag:
            continue
        snap = os.path.join(base, 'snapshots', commit, *f['path'].split('/'))
        if os.path.exists(snap):
            continue
        blob = os.path.join(base, 'blobs', etag)
        if not os.path.isfile(blob) and not from_r2('hf/%s/%s/%s' % (repo, commit, f['path']), blob, f, c=c):
            continue
        os.makedirs(os.path.dirname(snap), exist_ok=True)
        os.symlink(os.path.relpath(blob, os.path.dirname(snap)), snap)
        n += 1
    if n:
        os.makedirs(os.path.join(base, 'refs'), exist_ok=True)
        with open(os.path.join(base, 'refs', 'main'), 'w') as fh:
            fh.write(commit)
    return n


def hf_list(repo, rev, token=''):
    """(commit, [{path, size, sha256, blob}]) of a Hugging Face repo at REV, from Hugging Face's API."""
    url = 'https://huggingface.co/api/models/%s/revision/%s?blobs=true' % (repo, _q(rev or 'main'))
    req = urllib.request.Request(url, headers={'User-Agent': UA, **({'Authorization': 'Bearer ' + token} if token else {})})
    with urllib.request.urlopen(req, timeout=60) as r:
        info = json.load(r)
    out = []
    for s in info.get('siblings') or []:
        p = s.get('rfilename') or ''
        if p and not p.startswith('/') and '..' not in p.split('/'):
            lfs = s.get('lfs') or {}
            out.append({'path': p, 'size': int(lfs.get('size') or s.get('size') or 0), 'sha256': (lfs.get('sha256') or '').lower(),
                        'blob': (s.get('blobId') or '').lower()})
    return info.get('sha') or '', out


# ------------------------------------------------------------------ Ollama: its layers from R2, handed to Ollama

OLLAMA_REGISTRY = os.environ.get('HEARTH_OLLAMA_REGISTRY', 'https://registry.ollama.ai')
DIGEST_RE = re.compile(r'^sha256:[0-9a-f]{64}$')


def ollama_name(model):
    """'qwen3:8b' → ('library', 'qwen3', '8b'); 'user/model:tag' → ('user', 'model', 'tag'); else None (hf.co/… names
    and other registries are pulled by Ollama itself)."""
    m = re.fullmatch(r'(?:([a-z0-9][a-z0-9._-]{0,60})/)?([a-z0-9][a-z0-9._-]{0,100})(?::([A-Za-z0-9._-]{1,60}))?', model or '')
    if not m or '.' in (m.group(1) or ''):
        return None
    return m.group(1) or 'library', m.group(2), m.group(3) or 'latest'


def ollama_manifest(ns, name, tag, c=None):
    """The model's manifest: from ollama.com, or (when ollama.com can't be reached) your bucket's copy. (manifest, where)."""
    url = '%s/v2/%s/%s/manifests/%s' % (OLLAMA_REGISTRY, ns, name, tag)
    try:
        req = urllib.request.Request(url, headers={'User-Agent': UA, 'Accept': 'application/vnd.docker.distribution.manifest.v2+json'})
        with urllib.request.urlopen(req, timeout=30) as r:
            return json.loads(r.read(4 << 20)), 'ollama.com'
    except (OSError, ValueError) as e:
        if isinstance(e, urllib.error.HTTPError) and e.code == 404:
            raise Fail('ollama.com has no model called %s/%s:%s' % (ns, name, tag))
        c = c or config()
        if not c:
            raise Fail('ollama.com can\'t be reached (%s)' % e)
        try:
            return json.loads(get_bytes(c, 'ollama/%s/%s/manifests/%s.json' % (ns, name, tag))), 'R2'
        except (NotThere, OSError, ValueError):
            raise Fail('ollama.com can\'t be reached (%s), and your bucket has no copy of %s:%s' % (e, name, tag))


def ollama_layers(man):
    out = []
    for l in [man.get('config') or {}] + list(man.get('layers') or []):
        if DIGEST_RE.fullmatch(str(l.get('digest') or '')):
            out.append({'digest': l['digest'], 'size': int(l.get('size') or 0)})
    return out


def ollama_prefill(model, ollama='http://127.0.0.1:11434', step=lambda s: None):
    """Before Ollama pulls MODEL: each of its layers your bucket has goes to Ollama (POST /api/blobs, which checks the
    digest too), so Ollama's own pull finds them there and downloads only what's left. Layers it got from ollama.com
    are fetched again afterwards by the upload job only when Keep uploading is on (Ollama keeps its own files where
    only it can read them). How many layers came from R2."""
    c = config()
    n = ollama_name(model)
    if not c or not n:
        return 0
    man, _where = ollama_manifest(*n, c=c)
    count = 0
    for l in ollama_layers(man):
        try:
            with urllib.request.urlopen(urllib.request.Request(ollama + '/api/blobs/' + l['digest'], method='HEAD'), timeout=10):
                continue                      # Ollama already has it
        except urllib.error.HTTPError:
            pass
        except OSError:
            return count
        tmp = os.path.join(STATE_DIR, 'ollama', l['digest'].replace(':', '-'))
        step('getting %s from your R2 bucket' % l['digest'][7:19])
        if not from_r2('ollama/%s/%s/%s' % (n[0], n[1], l['digest'].replace(':', '-')), tmp, {'sha256': l['digest'][7:], 'size': l['size']}, c=c):
            continue
        try:
            with open(tmp, 'rb') as f:
                req = urllib.request.Request(ollama + '/api/blobs/' + l['digest'], data=f, method='POST',
                                             headers={'Content-Length': str(l['size']), 'Content-Type': 'application/octet-stream'})
                with urllib.request.urlopen(req, timeout=3600):
                    count += 1
        except OSError as e:
            note_fallback('ollama/%s/%s' % (n[0], n[1]), 'Ollama didn\'t take the layer from R2 (%s)' % e)
        finally:
            try:
                os.remove(tmp)
            except OSError:
                pass
    return count


def ollama_after_pull(model):
    """After Ollama pulled MODEL: queued for upload when Keep uploading is on (its layers fetched again by the job)."""
    n = ollama_name(model)
    d = load()
    if not n or d.get('keepUploading') is not True or not d.get('endpoint'):
        return False
    os.makedirs(STATE_DIR, mode=0o700, exist_ok=True)
    with open(os.path.join(STATE_DIR, '.queue.lock'), 'w') as lk:
        fcntl.flock(lk, fcntl.LOCK_EX)
        q = [x for x in _read(QUEUE, []) if isinstance(x, dict)]
        q.append({'ollama': '%s/%s:%s' % n})
        _write(QUEUE, q)
    start_job('queue')
    return True


# ------------------------------------------------------------------ the model files on this PC, and their keys

def _forge_dir():
    return os.environ.get('HEARTH_FORGE_DIR') or os.path.join(HOME, 'Hearth', 'Forge')


def _hub_files(hub, out, seen):
    """Hugging Face's layout (models--A--B/snapshots/<commit>/<path>): hf/A/B/<commit>/<path>."""
    try:
        repos = sorted(os.listdir(hub))
    except OSError:
        return
    for d in repos:
        if not d.startswith('models--'):
            continue
        repo = d[8:].replace('--', '/', 1)
        snaps = os.path.join(hub, d, 'snapshots')
        try:
            commits = sorted(os.listdir(snaps))
        except OSError:
            continue
        for commit in commits:
            if not re.fullmatch(r'[0-9a-f]{40}', commit):
                continue
            root = os.path.join(snaps, commit)
            for dirpath, _dirs, files in os.walk(root):
                for f in files:
                    if f.endswith(('.part', '.r2part', '.incomplete', '.lock')):
                        continue
                    p = os.path.join(dirpath, f)
                    rel = os.path.relpath(p, root).replace(os.sep, '/')
                    key = 'hf/%s/%s/%s' % (repo, commit, rel)
                    real = os.path.realpath(p)
                    if key_ok(key) and key not in seen and os.path.isfile(real):
                        seen.add(key)
                        out.append({'key': key, 'path': real, 'size': os.path.getsize(real), 'part': 'Hugging Face'})


def local_files(hash_new=False):
    """Every model file Hearth knows how to key: [{key, path, size, part}]. Ollama's models are listed separately
    (ollama_local): their files are Ollama's own. Your own picture models (ComfyUI's models folders) are keyed by their
    SHA-256, worked out once per file (HASH_NEW: now; else one not worked out yet gets a key that's never there)."""
    out, seen = [], set()
    forge = _forge_dir()
    _hub_files(os.path.join(forge, 'models', 'hub'), out, seen)
    for x in out:
        x['part'] = 'Hearth Forge'
    hf_home = os.environ.get('HF_HOME') or os.path.join(os.environ.get('XDG_CACHE_HOME') or os.path.join(HOME, '.cache'), 'huggingface')
    _hub_files(os.path.join(hf_home, 'hub'), out, seen)
    # Voice Studio's own caches (OmniVoice in its HF_HOME, faster-whisper's model in its whisper folder)
    vs = os.path.join(os.environ.get('XDG_DATA_HOME') or os.path.join(HOME, '.local', 'share'), 'nimbus', 'voice-studio', 'models')
    for hub in (os.path.join(vs, 'hf', 'hub'), os.path.join(vs, 'whisper')):
        n0 = len(out)
        _hub_files(hub, out, seen)
        for x in out[n0:]:
            x['part'] = 'Voice Studio'
    # Hearth Forge's files from a maker's own GitHub release (models.json "urls")
    direct = os.path.join(forge, 'models', 'direct')
    for u in _forge_urls():
        p = os.path.join(direct, u['name'])
        key = github_key(u['url'])
        if key and os.path.isfile(p) and key not in seen:
            seen.add(key)
            out.append({'key': key, 'path': p, 'size': os.path.getsize(p), 'part': 'Hearth Forge'})
    # Hearth Listen's whisper.cpp models
    listen = os.environ.get('HEARTH_LISTEN_DATA') or os.path.join(os.environ.get('XDG_DATA_HOME') or os.path.join(HOME, '.local', 'share'), 'hearth', 'listen')
    try:
        for f in sorted(os.listdir(os.path.join(listen, 'models'))):
            if re.fullmatch(r'ggml-[A-Za-z0-9._-]+\.bin', f):
                p = os.path.join(listen, 'models', f)
                out.append({'key': listen_key(f[5:-4]), 'path': p, 'size': os.path.getsize(p), 'part': 'Hearth Listen'})
    except OSError:
        pass
    # Colibri's uncensored GGUF builds (Hearth's list, /usr/share/hearth/ai-models.json)
    for x in colibri_local():
        if x['key'] not in seen:
            seen.add(x['key'])
            out.append(x)
    # ComfyUI's Wan 2.2 and LTX-2.5 video files (Settings › Home server › AI pictures › Video)
    comfy = os.environ.get('HEARTH_COMFY_DIR') or os.path.join(HOME, 'ComfyUI')
    for folder, repo_of in (('unet', _wan_unet_repo), ('text_encoders', _wan_shared), ('vae', _wan_shared),
                            ('diffusion_models', _ltx), ('text_encoders', _ltx), ('vae', _ltx), ('latent_upscale_models', _ltx)):
        try:
            names = sorted(os.listdir(os.path.join(comfy, 'models', folder)))
        except OSError:
            continue
        for f in names:
            key = repo_of(f)
            p = os.path.join(comfy, 'models', folder, f)
            if key and os.path.isfile(p) and key not in seen:
                seen.add(key)
                out.append({'key': key, 'path': p, 'size': os.path.getsize(p), 'part': 'AI pictures (ComfyUI)'})
    out += picture_files(comfy, {x['path'] for x in out}, hash_new)
    return out


# Your own picture models: what you put in ComfyUI's models folders yourself (Hearth Imagine and Hearth Forge use
# them; Hearth never downloads one: docs/HOME-SERVER.md). They have no maker Hearth knows, so each is kept under its
# own SHA-256: comfy/<folder>/<sha256>/<name>, and comes back from your bucket checked against it (comfy-restore).
PICTURE_FOLDERS = ('checkpoints', 'loras', 'vae', 'upscale_models', 'controlnet', 'clip', 'clip_vision', 'unet',
                   'diffusion_models', 'text_encoders', 'embeddings', 'hypernetworks', 'style_models', 'gligen', 'photomaker')
PICTURE_EXT = ('.safetensors', '.ckpt', '.pt', '.pth', '.bin', '.gguf', '.sft', '.onnx')
HASHES = os.path.join(STATE_DIR, 'hashes.json')


def _hash_cached(p, work):
    st = os.stat(p)
    tag = '%d:%d' % (st.st_size, st.st_mtime_ns)
    cache = _read(HASHES, {})
    hit = cache.get(p)
    if isinstance(hit, dict) and hit.get('tag') == tag:
        return hit.get('sha256')
    if not work:
        return None
    h = hashlib.sha256()
    with open(p, 'rb') as f:
        for chunk in iter(lambda: f.read(8 << 20), b''):
            h.update(chunk)
    cache = _read(HASHES, {})
    cache[p] = {'tag': tag, 'sha256': h.hexdigest()}
    _write(HASHES, cache)
    return h.hexdigest()


def picture_files(comfy, skip=(), hash_new=False):
    out = []
    for folder in PICTURE_FOLDERS:
        base = os.path.join(comfy, 'models', folder)
        for dirpath, _dirs, files in os.walk(base):
            for f in sorted(files):
                p = os.path.join(dirpath, f)
                if p in skip or not f.lower().endswith(PICTURE_EXT) or os.path.islink(p) or not os.path.isfile(p):
                    continue
                rel = os.path.relpath(p, base).replace(os.sep, '/')
                if not re.fullmatch(r'[A-Za-z0-9._+@=:-]+(/[A-Za-z0-9._+@=:-]+)*', rel):
                    rel = re.sub(r'[^A-Za-z0-9._+@=:/-]', '_', rel)
                sha = _hash_cached(p, hash_new)
                key = 'comfy/%s/%s/%s' % (folder, sha or 'not-checked-yet', rel)
                if key_ok(key):
                    out.append({'key': key, 'path': p, 'size': os.path.getsize(p), 'part': 'Your picture models', 'sha256': sha or ''})
    return out


def pictures_in_bucket(have):
    """[{key, folder, sha256, rel, size}] of every picture model in your bucket."""
    out = []
    for k, size in have.items():
        m = re.fullmatch(r'comfy/([a-z_]+)/([0-9a-f]{64})/(.+)', k)
        if m and m.group(1) in PICTURE_FOLDERS and '..' not in m.group(3).split('/'):
            out.append({'key': k, 'folder': m.group(1), 'sha256': m.group(2), 'rel': m.group(3), 'size': size})
    return out


def restore_run():
    """Your picture models from your bucket onto this PC (ComfyUI's models folders): each one that isn't here, checked
    against its SHA-256; one already there under that name is never replaced. Waits while a game runs."""
    c = config()
    if not c:
        state_set(restore={'running': False, 'error': 'Model storage isn\'t set up'})
        return {'error': 'not set up'}
    comfy = os.environ.get('HEARTH_COMFY_DIR') or os.path.join(HOME, 'ComfyUI')
    st = {'running': True, 'done': 0, 'total': 0, 'files': 0, 'got': 0, 'error': '', 'current': ''}
    try:
        want = [x for x in pictures_in_bucket(listing(c, 'comfy/'))
                if not os.path.exists(os.path.join(comfy, 'models', x['folder'], *x['rel'].split('/')))]
        st.update(total=sum(x['size'] for x in want), files=len(want))
        state_set(restore=dict(st))
        wait = _waiter()
        bad = []
        for x in want:
            wait()
            st['current'] = x['rel']
            state_set(restore=dict(st))
            dest = os.path.join(comfy, 'models', x['folder'], *x['rel'].split('/'))

            def prog(n):
                st['done'] += n
            if from_r2(x['key'], dest, {'sha256': x['sha256'], 'size': x['size']}, prog, c=c):
                st['got'] += 1
            else:
                bad.append(x['rel'])
        st.update(running=False, current='', error=('%d didn\'t come (see When your bucket couldn\'t help)' % len(bad)) if bad else '')
    except (Fail, urllib.error.URLError, OSError, ET.ParseError) as e:
        st.update(running=False, current='', error=why(e))
    state_set(restore=dict(st))
    return st


def listen_key(model_id):
    return 'hf/ggerganov/whisper.cpp/main/ggml-%s.bin' % model_id


def github_key(url):
    m = re.fullmatch(r'https://github\.com/([A-Za-z0-9_.-]+)/([A-Za-z0-9_.-]+)/releases/download/([A-Za-z0-9_.+-]+)/([A-Za-z0-9_.+-]+)', url or '')
    return 'github/%s/%s/%s/%s' % m.groups() if m else ''


def _forge_urls():
    for p in (os.environ.get('HEARTH_FORGE_MODELS') or '', os.path.join(os.environ.get('XDG_DATA_HOME') or os.path.join(HOME, '.local', 'share'), 'hearth', 'forge', 'models.json')):
        if p and os.path.isfile(p):
            cat = _read(p, {})
            return [u for m in cat.get('models') or [] if isinstance(m, dict) for u in m.get('urls') or [] if isinstance(u, dict) and u.get('url') and u.get('name')]
    return []


def _wan_unet_repo(name):
    m = re.fullmatch(r'Wan2\.2-(I2V|T2V)-A14B-(HighNoise|LowNoise)-[A-Za-z0-9_]+\.gguf', name)
    return 'hf/QuantStack/Wan2.2-%s-A14B-GGUF/main/%s/%s' % (m.group(1), m.group(2), name) if m else ''


def _wan_shared(name):
    return {'umt5_xxl_fp8_e4m3fn_scaled.safetensors': 'hf/Comfy-Org/Wan_2.1_ComfyUI_repackaged/main/split_files/text_encoders/umt5_xxl_fp8_e4m3fn_scaled.safetensors',
            'wan_2.1_vae.safetensors': 'hf/Comfy-Org/Wan_2.1_ComfyUI_repackaged/main/split_files/vae/wan_2.1_vae.safetensors'}.get(name, '')


def _ltx(name):
    folder = {'ltx-2.5-22b-distilled-transformer-nvfp4.safetensors': 'diffusion_models',
              'gemma4-12b-with-proj-ltx-2.5-comfy-int8-convrot.safetensors': 'text_encoders',
              'ltx-2.5-video-vae-bf16.safetensors': 'vae', 'ltx-2.5-audio-vae-bf16.safetensors': 'vae',
              'ltx-2.5-latent-spatial-upscaler-x2-bf16-1.0.safetensors': 'latent_upscale_models'}.get(name)
    return 'hf/Lightricks/LTX-2.5/main/%s/%s' % (folder, name) if folder else ''


def colibri_builds():
    """Every uncensored GGUF build Colibri can download (Hearth's list, /usr/share/hearth/ai-models.json): one per
    model and size (quant), as hearth-colibri's extra_models names them: [{id, repo, files, bytes}]."""
    lst = _read(os.environ.get('HEARTH_AI_MODELS') or '/usr/share/hearth/ai-models.json', {})
    out = []
    for m in lst.get('models') or []:
        if not isinstance(m, dict) or m.get('group', 'uncensored') != 'uncensored' or not isinstance(m.get('repo'), str):
            continue
        for q in m.get('quants') or []:
            if not isinstance(q, dict) or not q.get('files'):
                continue
            qid = '%s-%s' % (m.get('id', ''), re.sub(r'[^a-z0-9._-]+', '-', str(q.get('quant', '')).lower()).strip('-'))
            out.append({'id': qid, 'repo': m['repo'], 'files': list(q['files']), 'bytes': [int(b) for b in q.get('bytes') or []]})
    return out


def colibri_local():
    out = []
    try:
        import hearth_ai_engines as eng
        models = eng.models_dir()
    except Exception:  # noqa: BLE001  (Hearth Forge's copy has no engines file: no Colibri there)
        return out
    for b in colibri_builds():
        for f in b['files']:
            p = os.path.join(models, 'gguf', b['id'], os.path.basename(f))
            if os.path.isfile(p):
                out.append({'key': colibri_key(b['repo'], 'main', f), 'path': p, 'size': os.path.getsize(p), 'part': 'Colibri'})
    return out


def colibri_key(repo, rev, path):
    return 'hf/%s/%s/%s' % (repo, rev or 'main', path)


def ollama_local(ollama='http://127.0.0.1:11434'):
    """The Ollama models on this PC (its /api/tags), or [] when Ollama isn't running."""
    try:
        with urllib.request.urlopen(ollama + '/api/tags', timeout=3) as r:
            tags = json.loads(r.read(4 << 20))
    except (OSError, ValueError):
        return []
    return [m.get('name') for m in tags.get('models') or [] if isinstance(m, dict) and ollama_name(m.get('name') or '')]


# ------------------------------------------------------------------ uploading (its own job; waits while you play)

def upload_file(c, key, path, size, progress=lambda n: None, wait=lambda: None, resume=None):
    """PATH to KEY: one PUT when small, else multipart (each part's ETag kept in the state, so a stopped upload carries
    on with the parts R2 already has)."""
    if size <= PART:
        wait()
        with open(path, 'rb') as f:
            data = f.read()
        put_small(c, key, data)
        progress(len(data))
        return
    part_size = max(PART, -(-size // MAX_PARTS))
    up = (resume or {}).get(key) or {}
    upload_id = up.get('uploadId') if up.get('size') == size else None
    done = {}
    if upload_id:
        try:
            with request(c, 'GET', key, 'uploadId=' + _q(upload_id), timeout=60) as r:
                root = ET.fromstring(r.read(8 << 20))
            ns = root.tag.split('}')[0] + '}' if root.tag.startswith('{') else ''
            for p in root.findall(ns + 'Part'):
                done[int(p.findtext(ns + 'PartNumber'))] = (p.findtext(ns + 'ETag') or '').strip('"')
        except (urllib.error.HTTPError, ET.ParseError):
            upload_id, done = None, {}
    if not upload_id:
        with request(c, 'POST', key, 'uploads=', headers={'Content-Type': 'application/octet-stream'}, timeout=60) as r:
            root = ET.fromstring(r.read(1 << 20))
        ns = root.tag.split('}')[0] + '}' if root.tag.startswith('{') else ''
        upload_id = root.findtext(ns + 'UploadId') or ''
        if not upload_id:
            raise Fail('R2 didn\'t start the upload')
    uploads = dict(state().get('multipart') or {})
    uploads[key] = {'uploadId': upload_id, 'size': size}
    state_set(multipart=uploads)
    n = -(-size // part_size)
    with open(path, 'rb') as f:
        for i in range(1, n + 1):
            if i in done:
                progress(min(part_size, size - (i - 1) * part_size))
                continue
            wait()
            f.seek((i - 1) * part_size)
            data = f.read(part_size)
            with request(c, 'PUT', key, 'partNumber=%d&uploadId=%s' % (i, _q(upload_id)), body=data, timeout=600) as r:
                done[i] = (r.headers.get('ETag') or '').strip('"')
            progress(len(data))
    body = '<CompleteMultipartUpload>%s</CompleteMultipartUpload>' % ''.join(
        '<Part><PartNumber>%d</PartNumber><ETag>"%s"</ETag></Part>' % (i, done[i]) for i in sorted(done))
    with request(c, 'POST', key, 'uploadId=' + _q(upload_id), body=body.encode(), headers={'Content-Type': 'application/xml'}, timeout=600) as r:
        r.read(1 << 20)
    uploads = dict(state().get('multipart') or {})
    uploads.pop(key, None)
    state_set(multipart=uploads)


def _waiter():
    said = [False]

    def wait():
        while game_running():
            if not said[0]:
                said[0] = True
                state_set(upload=dict(state().get('upload') or {}, waiting=True))
            time.sleep(float(os.environ.get('HEARTH_MODEL_STORE_WAIT') or 20))
        if said[0]:
            said[0] = False
            state_set(upload=dict(state().get('upload') or {}, waiting=False))
    return wait


def _ollama_items(c, names, have):
    """Each layer of each Ollama model that your bucket hasn't got: fetched from ollama.com (checked against its digest)
    and uploaded. Plus each model's manifest, so it can come back when ollama.com can't be reached."""
    items = []
    for model in names:
        n = ollama_name(model)
        if not n:
            continue
        try:
            man, _w = ollama_manifest(*n, c=c)
        except Fail:
            continue
        for l in ollama_layers(man):
            key = 'ollama/%s/%s/%s' % (n[0], n[1], l['digest'].replace(':', '-'))
            if key not in have:
                items.append({'key': key, 'size': l['size'], 'ollama': n, 'digest': l['digest'], 'part': 'Ollama'})
        mkey = 'ollama/%s/%s/manifests/%s.json' % n
        if mkey not in have:
            items.append({'key': mkey, 'size': 0, 'manifest': json.dumps(man).encode(), 'part': 'Ollama'})
    return items


def _ollama_fetch(it, dest):
    ns, name, _tag = it['ollama']
    url = '%s/v2/%s/%s/blobs/%s' % (OLLAMA_REGISTRY, ns, name, it['digest'])
    h = hashlib.sha256()
    with urllib.request.urlopen(urllib.request.Request(url, headers={'User-Agent': UA}), timeout=120) as r, open(dest, 'wb') as out:
        for chunk in iter(lambda: r.read(4 << 20), b''):
            h.update(chunk)
            out.write(chunk)
    if 'sha256:' + h.hexdigest() != it['digest']:
        os.remove(dest)
        raise Fail('ollama.com\'s layer didn\'t match its digest')


def upload_run(mode='all'):
    """The upload job: everything missing from your bucket ('all'), or what's queued after a Get ('queue')."""
    os.makedirs(STATE_DIR, mode=0o700, exist_ok=True)
    lk = open(WORKER_LOCK, 'w')
    try:
        fcntl.flock(lk, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        if mode == 'queue':
            return {'running': True}            # the running job takes the queue too
        raise Fail('An upload is already running')
    c = config()
    if not c:
        state_set(upload={'running': False, 'error': 'Model storage isn\'t set up', 'at': int(time.time())})
        return {'error': 'not set up'}
    stop = os.path.join(STATE_DIR, 'stop')
    try:
        os.remove(stop)
    except OSError:
        pass
    st = {'running': True, 'mode': mode, 'done': 0, 'total': 0, 'files': 0, 'sent': 0, 'current': '', 'error': '', 'waiting': False,
          'started': int(time.time())}
    state_set(upload=st)
    try:
        have = listing(c)
        rounds = 0
        while True:
            rounds += 1
            if mode == 'all' and rounds == 1:
                items = [x for x in local_files(hash_new=True) if have.get(x['key']) != x['size']]
                items += _ollama_items(c, ollama_local(), have)
            else:
                with open(os.path.join(STATE_DIR, '.queue.lock'), 'w') as ql:
                    fcntl.flock(ql, fcntl.LOCK_EX)
                    q = [x for x in _read(QUEUE, []) if isinstance(x, dict)]
                    _write(QUEUE, [])
                items = []
                for x in q:
                    if x.get('ollama'):
                        items += _ollama_items(c, [x['ollama']], have)
                    elif key_ok(x.get('key', '')) and os.path.isfile(x.get('path', '')):
                        size = os.path.getsize(x['path'])
                        if have.get(x['key']) != size:
                            items.append({'key': x['key'], 'path': x['path'], 'size': size, 'part': ''})
                if not items and (mode == 'all' or rounds > 1):
                    break
            st['total'] += sum(x['size'] for x in items)
            st['files'] += len(items)
            state_set(upload=dict(st))
            wait = _waiter()
            for x in items:
                if os.path.exists(stop):
                    raise Fail('stopped')
                st['current'] = x['key']
                state_set(upload=dict(st))
                last = [0.0]

                def prog(n):
                    st['done'] += n
                    if time.time() - last[0] > 1:
                        last[0] = time.time()
                        state_set(upload=dict(st))
                    if os.path.exists(stop):
                        raise Fail('stopped')
                if x.get('manifest') is not None:
                    put_small(c, x['key'], x['manifest'])
                elif x.get('ollama'):
                    tmp = os.path.join(STATE_DIR, 'ollama-up', x['digest'].replace(':', '-'))
                    os.makedirs(os.path.dirname(tmp), exist_ok=True)
                    try:
                        wait()
                        _ollama_fetch(x, tmp)
                        upload_file(c, x['key'], tmp, x['size'], prog, wait, state().get('multipart'))
                    finally:
                        if os.path.exists(tmp):
                            os.remove(tmp)
                else:
                    upload_file(c, x['key'], x['path'], x['size'], prog, wait, state().get('multipart'))
                have[x['key']] = x['size']
                st['sent'] += 1
            if mode == 'all':
                mode = 'queue'                   # and anything got meanwhile
        st.update(running=False, current='', at=int(time.time()))
        state_set(upload=dict(st), bucket={'bytes': sum(have.values()), 'objects': len(have), 'at': int(time.time())})
        return st
    except (Fail, urllib.error.URLError, OSError, ET.ParseError) as e:
        st.update(running=False, current='', at=int(time.time()),
                  error='Stopped: what was sent stays, press Upload again to carry on' if str(e) == 'stopped' else why(e))
        state_set(upload=dict(st))
        return st
    finally:
        lk.close()


def start_job(mode):
    """The upload job in its own low-priority unit (it carries on when Settings closes), or as its own process."""
    me = os.path.realpath(__file__)
    if os.environ.get('HEARTH_MODEL_STORE_INLINE'):          # tests: run it here
        return restore_run() if mode == 'restore' else upload_run(mode)
    argv = [sys.executable or 'python3', me, 'upload-run', mode]
    if shutil.which('systemd-run') and not os.environ.get('HEARTH_MODEL_STORE_NO_UNIT'):
        p = subprocess.run(['systemd-run', '--user', '--collect', '--unit=hearth-model-upload-%d' % int(time.time()),
                            '--property=Nice=15', '--property=IOSchedulingClass=idle'] + argv,
                           capture_output=True, text=True, timeout=30)
        if p.returncode == 0:
            return {'started': True}
    subprocess.Popen(argv, start_new_session=True, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return {'started': True}


def upload_running():
    if not os.path.exists(WORKER_LOCK):
        return False
    try:
        with open(WORKER_LOCK, 'a') as lk:
            fcntl.flock(lk, fcntl.LOCK_EX | fcntl.LOCK_NB)
            return False
    except OSError:
        return True


# ------------------------------------------------------------------ Settings' commands

def cost(gb, price=PRICE_GB_MONTH):
    """Dollars a month for GB stored: the first 10 GB are free (operations are within R2's free monthly allowance for
    this use; downloads from R2 cost nothing)."""
    return round(max(0.0, gb - FREE_GB) * price, 2)


def status():
    d = load()
    s = state()
    up = dict(s.get('upload') or {})
    up['running'] = bool(up.get('running')) and upload_running()
    loc = local_files()
    out = {'setUp': bool(d.get('endpoint')), 'endpoint': d.get('endpoint') or '', 'bucket': d.get('bucket') or DEFAULTS['bucket'],
           'keepUploading': d.get('keepUploading') is True, 'keyHint': '', 'connected': False, 'why': '',
           'upload': up, 'fallbacks': list(reversed((s.get('fallbacks') or [])[-5:])), 'freeGb': FREE_GB,
           'pricePerGbMonth': PRICE_GB_MONTH, 'pricePerGbMonth2027': PRICE_GB_MONTH_2027,
           'local': {'files': len(loc), 'bytes': sum(x['size'] for x in loc), 'missing': 0, 'missingBytes': 0}}
    if not d.get('endpoint'):
        out['why'] = 'Every model comes from its own maker, as before. Connect your bucket below'
        return out
    ak, sk = keys()
    out['keyHint'] = ('…' + ak[-4:]) if ak else ''
    c = config()
    if not c:
        out['why'] = ('Your key isn\'t in the password store any more: connect again' if not ak or not sk
                      else 'The endpoint or bucket name isn\'t right: connect again')
        return out
    try:
        have = listing(c)
    except (urllib.error.URLError, OSError, ET.ParseError, Fail) as e:
        out['why'] = why(e) + '. Until it\'s back, models come from their own sources'
        return out
    out['connected'] = True
    b = sum(have.values())
    out['stored'] = {'objects': len(have), 'bytes': b, 'gb': round(b / 1e9, 2), 'costMonth': cost(b / 1e9), 'costMonth2027': cost(b / 1e9, PRICE_GB_MONTH_2027)}
    miss = [x for x in loc if have.get(x['key']) != x['size']]
    out['local']['missing'] = len(miss)
    out['local']['missingBytes'] = sum(x['size'] for x in miss)
    allb = b + out['local']['missingBytes']
    out['afterUpload'] = {'gb': round(allb / 1e9, 2), 'costMonth': cost(allb / 1e9), 'costMonth2027': cost(allb / 1e9, PRICE_GB_MONTH_2027)}
    out['ollama'] = len(ollama_local())
    comfy = os.environ.get('HEARTH_COMFY_DIR') or os.path.join(HOME, 'ComfyUI')
    pics = pictures_in_bucket(have)
    away = [x for x in pics if not os.path.exists(os.path.join(comfy, 'models', x['folder'], *x['rel'].split('/')))]
    out['pictures'] = {'inBucket': len(pics), 'bytes': sum(x['size'] for x in pics), 'notHere': len(away),
                       'notHereBytes': sum(x['size'] for x in away), 'here': len([x for x in loc if x['part'] == 'Your picture models'])}
    out['restore'] = dict(state().get('restore') or {})
    return out


def test():
    c = config()
    if not c:
        return {'ok': False, 'why': 'Not set up: put in the endpoint and your key first'}
    try:
        listing(c, most=1)
    except (urllib.error.URLError, OSError, ET.ParseError, Fail) as e:
        return {'ok': False, 'why': why(e)}
    return {'ok': True, 'why': 'Connected to %s' % c['bucket']}


def connect(text):
    """Endpoint, bucket and your key (on stdin, never on a command line): the key to the password store, the rest to
    model-storage.json, then tested. A wrong one is kept so you can fix it, and says why."""
    try:
        v = json.loads(text or '{}')
    except ValueError:
        raise Fail('nothing readable came')
    ep = str(v.get('endpoint') or '').strip().rstrip('/')
    bucket = str(v.get('bucket') or DEFAULTS['bucket']).strip()
    ak = str(v.get('accessKeyId') or '').strip()
    sk = str(v.get('secretAccessKey') or '').strip()
    if not endpoint_ok(ep):
        raise Fail('That isn\'t an R2 endpoint: it looks like https://<your account id>.r2.cloudflarestorage.com (Cloudflare › R2 › your bucket › Settings › S3 API)')
    if not BUCKET_RE.fullmatch(bucket):
        raise Fail('That isn\'t a bucket name (lowercase letters, numbers and dashes)')
    old_ak, old_sk = keys()
    if (ak or not old_ak) and not ACCESS_RE.fullmatch(ak):
        raise Fail('That isn\'t an Access Key ID (letters and numbers, from Cloudflare › R2 › Manage API tokens)')
    if (sk or not old_sk) and not SECRET_RE.fullmatch(sk):
        raise Fail('That isn\'t a Secret Access Key (shown once when you made the token)')
    if sio is None:
        raise Fail('Settings can\'t be saved from this copy')
    for name, val in (('access-key-id', ak), ('secret-access-key', sk)):
        if val:
            code, _ = _secret_tool(['store', '--label=Hearth model storage (Cloudflare R2): ' + name] + SECRET_ATTRS + [name], val)
            if code != 0:
                raise Fail('The system\'s password store didn\'t keep your key (is secret-tool installed and your keyring unlocked?)')
    sio.merge_json(SETTINGS, {'endpoint': ep, 'bucket': bucket}, who='you')
    r = test()
    r['saved'] = True
    return r


def remove():
    """Forget the keys and the endpoint (your bucket and what's in it stay); Keep uploading goes off with it."""
    for name in ('access-key-id', 'secret-access-key'):
        _secret_tool(['clear'] + SECRET_ATTRS + [name])
    if sio:
        sio.merge_json(SETTINGS, {'endpoint': '', 'keepUploading': False}, who='you')
    return {'removed': True}


def set_key(key, value):
    if key != 'keepUploading' or value not in ('on', 'off'):
        raise Fail('set keepUploading on|off')
    if value == 'on' and not load().get('endpoint'):
        raise Fail('Connect your R2 bucket first')
    sio.merge_json(SETTINGS, {'keepUploading': value == 'on'}, who='you')
    return {'keepUploading': value == 'on'}


def upload_all():
    if not config():
        raise Fail('Connect your R2 bucket first')
    if upload_running():
        return {'running': True}
    return start_job('all')


def upload_stop():
    os.makedirs(STATE_DIR, mode=0o700, exist_ok=True)
    open(os.path.join(STATE_DIR, 'stop'), 'w').close()
    return {'stopping': True}


def _check_args(rest):
    check, i = {}, 0
    while i < len(rest):
        k = rest[i]
        if k in ('--sha256', '--sha1', '--blob', '--size') and i + 1 < len(rest):
            check[k[2:]] = int(rest[i + 1]) if k == '--size' else rest[i + 1].lower()
            i += 2
        else:
            raise Fail('fetch KEY DEST (--sha256 H | --sha1 H | --blob H) [--size N]')
    return check


def main(argv):
    try:
        cmd = argv[0] if argv else ''
        if cmd == 'status':
            r = status()
        elif cmd == 'test':
            r = test()
        elif cmd == 'connect':
            r = connect(os.environ.get('HEARTH_INPUT') or sys.stdin.read())
        elif cmd == 'remove':
            r = remove()
        elif cmd == 'set' and len(argv) == 3:
            r = set_key(argv[1], argv[2])
        elif cmd == 'upload-all':
            r = upload_all()
        elif cmd == 'upload-stop':
            r = upload_stop()
        elif cmd == 'pictures-restore':
            if not config():
                raise Fail('Connect your R2 bucket first')
            r = start_job('restore')
        elif cmd == 'upload-run' and argv[1:2] == ['restore']:
            r = restore_run()
        elif cmd == 'upload-run':
            r = upload_run(argv[1] if len(argv) > 1 and argv[1] in ('all', 'queue') else 'all')
        elif cmd == 'local':
            r = {'files': local_files()}
        elif cmd == 'fetch' and len(argv) >= 3:
            if not key_ok(argv[1]):
                raise Fail('not a model storage key')
            ok = from_r2(argv[1], argv[2], _check_args(argv[3:]))
            print(json.dumps({'from': 'r2' if ok else 'source'}))
            return 0 if ok else 3
        elif cmd == 'got' and len(argv) == 3:
            r = {'queued': got(argv[1], argv[2])}
        else:
            raise Fail('status | connect | test | remove | set keepUploading on|off | upload-all | upload-stop | pictures-restore | local | fetch | got')
    except (Fail, OSError, ValueError) as e:
        print('error: %s' % e)
        return 1
    print(json.dumps(r))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))

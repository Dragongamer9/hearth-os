#!/usr/bin/env python3
"""hearth-forge: Hearth Forge's helper (docs/mockups/checklists/hearth-forge.md; hosts/hearth-ui/apps/forge).

Built into the app (include_str!, so a Hearth Store update of the app updates this too) and written by it to
~/.local/share/hearth/forge/hearth-forge.py, next to models.json, the list of every model.

On the Nvidia PC it is Hearth Forge's own user service (hearth-forge.service, as you, written by the app into
~/.config/systemd/user only when you set it up; no [Install], started by its timer only while it's on, never part of
starting the PC, the session or Game Mode; low priority; waits while you play). It listens on 127.0.0.1 and this PC's
addresses for your own devices only (its Hearth network address, Tailscale's while it's there; port 8191), and it:
  - gets a model only when you press Get: each file from the model's own Hugging Face repo at its pinned revision,
    checked against the SHA-256 Hugging Face lists for it (git's own hash for the small files), kept in
    ~/Hearth/Forge/models (Hugging Face's own folder layout, so each model's code finds it with nothing downloaded);
  - installs each model's own code (its runner: the maker's repo at a pinned git commit, checked, with the maker's
    own pinned requirements and the Python its maker names) in its own environment in ~/Hearth/Forge/runtimes/<runner>,
    with PyTorch's CUDA 12.8 build (the RTX 50s need it) and its parts built for this card, only when you press Get;
  - makes each model you ask for, one at a time, each in a program of its own that ends when it's done (so the
    graphics card's memory is given back), through the model's own code (forge_runners.py, next to this file), with
    the maker's low-memory or offload settings on a card smaller than the maker's figure; a refiner's first shape
    made by another model first, a shape-only model painted by Hunyuan3D 2.0 after, a splat kept and a mesh made from
    it; and keeps every one in ~/Hearth/Forge/<name> with its photo, words and settings.

On any device the app also runs it for Tripo3D online (`tripo`: your own key, read from the system's password store
by this program itself, never printed or written anywhere), for the small preview of a model (`preview`) and for the
exports (`export`, through Blender: .glb .obj .fbx .stl .usdz, fewer faces, smaller textures, solid / flat bottom /
hollow for printing).

  hearth-forge.py on | off | status            the service (on: written, its timer enabled, started)
  hearth-forge.py serve                         the service itself
  hearth-forge.py run JOBDIR [--as MODEL --out coarse.glb --textures none]
                                                one model being made (inside its runner's Python)
  hearth-forge.py paint JOBDIR                  its shape painted by Hunyuan3D 2.0 (inside Hunyuan3D 2.0's Python)
  hearth-forge.py preview MADEDIR               preview.json and stats.json from model.glb
  hearth-forge.py export MADEDIR FORMAT OUT [--faces N] [--texture PX] [--solid] [--flat] [--hollow MM] [--height M]
  hearth-forge.py tripo balance | make JOBDIR
"""
import base64
import fnmatch
import hashlib
import http.server
import json
import math
import os
import random
import re
import shutil
import signal
import socket
import socketserver
import struct
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
import zlib

HERE = os.path.dirname(os.path.realpath(__file__))
PORT = int(os.environ.get('HEARTH_FORGE_PORT', '8191'))
HOME = os.path.expanduser('~')
FORGE = os.environ.get('HEARTH_FORGE_DIR') or os.path.join(HOME, 'Hearth', 'Forge')
MODELS = os.path.join(FORGE, 'models')
HUB = os.path.join(MODELS, 'hub')
LOCK = os.path.join(MODELS, 'forge-lock.json')
DATA = os.environ.get('HEARTH_FORGE_DATA') or os.path.join(os.environ.get('XDG_DATA_HOME') or os.path.join(HOME, '.local', 'share'), 'hearth', 'forge')
STATE = os.path.join(os.environ.get('XDG_STATE_HOME') or os.path.join(HOME, '.local', 'state'), 'hearth', 'forge.json')
RUNTIMES = os.path.join(FORGE, 'runtimes')
HF = os.environ.get('HEARTH_FORGE_HF', 'https://huggingface.co')
TORCH_INDEX = 'https://download.pytorch.org/whl/cu128'
COMFY = os.environ.get('HEARTH_FORGE_COMFY', 'http://127.0.0.1:8188')
TRIPO = os.environ.get('HEARTH_FORGE_TRIPO', 'https://api.tripo3d.ai/v2/openapi')
UNIT = 'hearth-forge.service'
TIMER = 'hearth-forge.timer'
NAME_RE = re.compile(r'^[a-z0-9][a-z0-9.-]{0,63}$')
REPO_RE = re.compile(r'^[A-Za-z0-9][A-Za-z0-9_.-]{0,95}/[A-Za-z0-9][A-Za-z0-9_.-]{0,95}$')
COMMIT_RE = re.compile(r'^[0-9a-f]{40}$')
TS_IP_RE = re.compile(r'^100\.\d{1,3}\.\d{1,3}\.\d{1,3}$')


class Fail(Exception):
    """What went wrong, in plain words, and what fixes it ("fix", shown as buttons beside the error: a gated model's
    page and Forge › Settings for the key; Get the build tools for a part Hearth hasn't prebuilt)."""

    def __init__(self, msg='', fix=None):
        super().__init__(msg)
        self.fix = dict(fix or {})


# ------------------------------------------------------------------ small things

def catalog():
    p = os.environ.get('HEARTH_FORGE_MODELS') or os.path.join(HERE, 'models.json')
    with open(p, encoding='utf-8') as f:
        return json.load(f)


def model_of(mid, cat=None):
    for m in (cat or catalog())['models']:
        if m['id'] == mid:
            return m
    raise Fail('Hearth Forge doesn\'t know a model called %s' % mid)


def read_json(p, default):
    try:
        with open(p, encoding='utf-8') as f:
            v = json.load(f)
        return v if isinstance(v, type(default)) else default
    except (OSError, ValueError):
        return default


def write_json(p, v):
    """Written whole and atomically (a temporary file, fsynced, renamed); the old one kept as .bak."""
    d = os.path.dirname(p)
    os.makedirs(d, exist_ok=True)
    fd, tmp = tempfile.mkstemp(dir=d, prefix='.' + os.path.basename(p) + '.')
    try:
        with os.fdopen(fd, 'w', encoding='utf-8') as f:
            json.dump(v, f, indent=1, ensure_ascii=False)
            f.write('\n')
            f.flush()
            os.fsync(f.fileno())
        if os.path.exists(p):
            try:
                shutil.copy2(p, p + '.bak')
            except OSError:
                pass
        os.replace(tmp, p)
    except BaseException:
        try:
            os.unlink(tmp)
        except OSError:
            pass
        raise


def set_progress(d, v):
    """A job's progress.json (its stage, percent, timing, the texture step's sub-step), written whole: a monster job's
    steps ("pipeline", run_monster's) are kept whoever writes it (the model's own program writes its stages here too)."""
    p = os.path.join(d, 'progress.json')
    v = dict(v)
    if 'pipeline' not in v:
        pl = read_json(p, {}).get('pipeline')
        if pl:
            v['pipeline'] = pl
    write_json(p, v)


_state_lock = threading.Lock()


def state():
    return read_json(STATE, {})


def state_set(fn):
    """Install and download progress, the queue: state, never a setting (merged under one lock)."""
    with _state_lock:
        d = state()
        fn(d)
        write_json(STATE, d)
        return d


def cmd(args, timeout=60, cwd=None, env=None):
    """(exit code, output) of a program; never a shell."""
    try:
        p = subprocess.run(args, capture_output=True, text=True, timeout=timeout, cwd=cwd, env=env, stdin=subprocess.DEVNULL)
        return p.returncode, (p.stdout or '') + (p.stderr or '')
    except (OSError, subprocess.SubprocessError) as e:
        return 127, str(e)


def secret(key):
    """A key from the system's password store (secret-tool, the app's own entry), or ''. Never printed or kept."""
    if not shutil.which('secret-tool'):
        return ''
    code, out = cmd(['secret-tool', 'lookup', 'hearth-app', 'forge', 'key', key], 20)
    return out.strip() if code == 0 else ''


def game_running():
    """Game Mode or a game is running: gamescope, or Hearth's hearth-playing file (as the home server's)."""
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


def slug(s):
    s = re.sub(r'[^a-z0-9]+', '-', (s or '').lower()).strip('-')
    return (s[:40].strip('-') or 'model')


def free_gb(path):
    try:
        st = os.statvfs(path if os.path.exists(path) else HOME)
        return st.f_bavail * st.f_frsize / 1e9
    except OSError:
        return 0.0


def folder_bytes(p):
    total = 0
    for root, _dirs, files in os.walk(p):
        for f in files:
            try:
                total += os.lstat(os.path.join(root, f)).st_size
            except OSError:
                pass
    return total


# ------------------------------------------------------------------ getting a model (only when you press Get)

def hf_get(url, token='', timeout=60):
    req = urllib.request.Request(url, headers={'User-Agent': 'Hearth-Forge'})
    if token:
        req.add_header('Authorization', 'Bearer ' + token)
    return urllib.request.urlopen(req, timeout=timeout)


def gated(repo, token):
    """A model whose maker asks you to accept its licence on Hugging Face first: what's missing, in plain words, with
    its page and Forge › Settings (your key) as buttons. Without a key it's the key; with one, the licence."""
    page = '%s/%s' % (HF, repo)
    if not token:
        msg = '%s asks for your Hugging Face key: accept its licence on its page, then add your key in Settings' % repo
    else:
        msg = '%s hasn\'t let your Hugging Face key in yet: accept its licence on its page (some take a day to approve)' % repo
    return Fail(msg, {'kind': 'gated', 'page': page, 'key': bool(token)})


def hf_files(repo, rev, token=''):
    """The repo's files at this revision with their hashes: (commit, [{path, size, sha256 | blob}])."""
    if not REPO_RE.fullmatch(repo):
        raise Fail('not a Hugging Face repo: %s' % repo)
    url = '%s/api/models/%s/revision/%s?blobs=true' % (HF, repo, urllib.parse.quote(rev or 'main', safe=''))
    try:
        with hf_get(url, token) as r:
            info = json.load(r)
    except urllib.error.HTTPError as e:
        if e.code in (401, 403):
            raise gated(repo, token)
        if e.code == 404:
            raise Fail('%s isn\'t on Hugging Face (or isn\'t open to you)' % repo)
        raise Fail('Hugging Face said %s for %s' % (e.code, repo))
    except (urllib.error.URLError, OSError, ValueError) as e:
        raise Fail('Hugging Face can\'t be reached: %s' % e)
    commit = info.get('sha') or ''
    if not COMMIT_RE.fullmatch(commit):
        raise Fail('Hugging Face didn\'t say which commit %s is' % repo)
    if rev and COMMIT_RE.fullmatch(rev) and commit != rev:
        raise Fail('%s at %s isn\'t the revision Hearth pinned' % (repo, rev))
    out = []
    for s in info.get('siblings') or []:
        path = s.get('rfilename') or ''
        if not path or path.startswith('/') or '..' in path.split('/'):
            continue
        lfs = s.get('lfs') or {}
        out.append({'path': path, 'size': int(lfs.get('size') or s.get('size') or 0),
                    'sha256': (lfs.get('sha256') or '').lower(), 'blob': (s.get('blobId') or '').lower()})
    return commit, out


def wanted(files, include):
    return [f for f in files if any(fnmatch.fnmatchcase(f['path'], pat) for pat in include)]


def snap_dir(repo, commit):
    return os.path.join(HUB, 'models--' + repo.replace('/', '--'), 'snapshots', commit)


def file_ok(path, f):
    """The file is there and is what Hugging Face says (its SHA-256, or git's blob hash for a small file)."""
    try:
        if os.path.getsize(path) != f['size'] and f['size']:
            return False
    except OSError:
        return False
    if f['sha256']:
        h = hashlib.sha256()
    elif f['blob']:
        h = hashlib.sha1(b'blob %d\0' % os.path.getsize(path))
    else:
        return False
    with open(path, 'rb') as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b''):
            h.update(chunk)
    return h.hexdigest() == (f['sha256'] or f['blob'])


def shell_dir():
    """Mantel's helpers: the Mantel this sign-in runs (the Store's copy when there is one: $XDG_RUNTIME_DIR/
    hearth-mantel-shell, as Hearth's apps find it), else the image's."""
    rt = os.environ.get('XDG_RUNTIME_DIR') or '/run/user/%d' % os.getuid()
    try:
        with open(os.path.join(rt, 'hearth-mantel-shell')) as f:
            d = f.read().strip()
        if os.path.isabs(d) and os.path.isfile(os.path.join(d, 'hearth_model_store.py')):
            return d
    except OSError:
        pass
    return os.environ.get('HEARTH_SHELL_DIR') or '/usr/share/nimbus/desktop/shell'


def model_store():
    """Your own copy of every model in your Cloudflare R2 bucket (Mantel's hearth_model_store.py; Settings › Hearth ›
    AI › Model storage), or None: then everything comes from its source as before."""
    try:
        d = shell_dir()
        if d not in sys.path:
            sys.path.append(d)                 # after Hearth Forge's own files
        import hearth_model_store
        return hearth_model_store
    except Exception:  # noqa: BLE001  (missing (an older Mantel) or broken never stops a Get: red flag 22)
        return None


def download(repo, commit, f, dest, token, progress):
    """One file: from your R2 bucket when it's there, else from Hugging Face to a .part beside it; either way its hash
    is worked out as it comes and it's kept only when it matches what Hugging Face lists."""
    os.makedirs(os.path.dirname(dest), exist_ok=True)
    ms = model_store()
    key = 'hf/%s/%s/%s' % (repo, commit, f['path'])
    if ms and ms.from_r2(key, dest, f, progress):
        return
    part = dest + '.part'
    url = '%s/%s/resolve/%s/%s' % (HF, repo, commit, urllib.parse.quote(f['path']))
    h = hashlib.sha256() if f['sha256'] else hashlib.sha1(b'blob %d\0' % f['size'])
    got = 0
    try:
        r = hf_get(url, token, timeout=120)
    except urllib.error.HTTPError as e:
        if e.code in (401, 403):
            raise gated(repo, token)
        raise Fail('Hugging Face said %s for %s' % (e.code, f['path']))
    with r, open(part, 'wb') as out:
        for chunk in iter(lambda: r.read(1 << 20), b''):
            out.write(chunk)
            h.update(chunk)
            got += len(chunk)
            progress(len(chunk))
    if h.hexdigest() != (f['sha256'] or f['blob']):
        os.unlink(part)
        raise Fail('%s from %s didn\'t match its SHA-256: not kept' % (f['path'], repo))
    os.replace(part, dest)
    if ms:
        ms.got(key, dest)


def lock():
    return read_json(LOCK, {})


def installed(m, lk=None):
    lk = lk if lk is not None else lock()
    e = lk.get(m['id']) or {}
    if not e.get('done') or not m.get('files'):
        return False
    if not all(os.path.isfile(os.path.join(MODELS, 'direct', u['name'])) for u in m.get('urls') or []):
        return False
    return all(os.path.isdir(snap_dir(s['repo'], s['commit'])) for s in e.get('sources', []))


SCAN_INCLUDE = ['*.json', '*.safetensors', '*.txt', '*.model', '*.py', '*.pt', '*.yaml']
SCAN_KEY = re.compile(r'["\']?(?:[a-z_]*(?:model|name|path|repo|pretrained)[a-z_]*)["\']?\s*[:=]\s*["\']?([A-Za-z0-9][A-Za-z0-9_.-]{0,95}/[A-Za-z0-9][A-Za-z0-9_.-]{0,95})["\']?', re.I)


def scan_repos(m, plan):
    """The Hugging Face repos a model's own config files name ("scan" in models.json): keys like model_name,
    pretrained_model_name_or_path, repo; never a path that's a file or folder in the model itself."""
    out = []
    for repo, commit, need in plan:
        d = snap_dir(repo, commit)
        for f in need:
            if not any(fnmatch.fnmatchcase(f['path'], pat) for pat in m.get('scan') or []) or f['size'] > 2 << 20:
                continue
            try:
                with open(os.path.join(d, *f['path'].split('/')), encoding='utf-8', errors='replace') as fh:
                    text = fh.read()
            except OSError:
                continue
            for hit in SCAN_KEY.findall(text):
                first = hit.split('/')[0]
                if REPO_RE.fullmatch(hit) and not os.path.exists(os.path.join(d, first)) and not hit.endswith(('.json', '.yaml', '.safetensors', '.pt', '.ckpt', '.png')) and hit not in out:
                    out.append(hit)
    return out


def get_model(mid, cat=None):
    """Get: every file the model needs, checked, then its code (runner). Runs in the service's own thread."""
    cat = cat or catalog()
    m = model_of(mid, cat)
    if m.get('noSource') or not m.get('files'):
        raise Fail(m.get('noSource') or 'Hearth doesn\'t know where its files are')
    for rid in [m.get('runner')] + list(m.get('alsoRunners') or []):
        if rid:
            runner_preflight(rid, cat)
    token = secret('huggingface')
    lk = lock()
    prev = (lk.get(mid) or {}).get('sources') or []
    plan = []
    for i, src in enumerate(m['files']):
        rev = src.get('revision') or next((p['commit'] for p in prev if p.get('repo') == src['repo']), '')
        commit, files = hf_files(src['repo'], rev, token)
        need = wanted(files, src['include'])
        if not need:
            raise Fail('%s has none of the files Hearth expects' % src['repo'])
        plan.append((src['repo'], commit, need))
    total = sum(f['size'] for _, _, need in plan for f in need)
    if free_gb(MODELS) * 1e9 < total * 1.05 + 2e9:
        raise Fail('Not enough free space: it needs %.1f GB' % (total / 1e9))
    done = [0]
    last = [0.0]

    def progress(n):
        done[0] += n
        if time.time() - last[0] > 1:
            last[0] = time.time()
            set_job(mid, progress=round(100.0 * done[0] / max(total, 1), 1), step='downloading %.1f of %.1f GB' % (done[0] / 1e9, total / 1e9))

    def fetch(items):
        for repo, commit, need in items:
            d = snap_dir(repo, commit)
            for f in need:
                dest = os.path.join(d, *f['path'].split('/'))
                if file_ok(dest, f):
                    progress(f['size'])
                    continue
                while game_running():
                    set_job(mid, step='waiting while you play')
                    time.sleep(20)
                download(repo, commit, f, dest, token, progress)
            refs = os.path.join(HUB, 'models--' + repo.replace('/', '--'), 'refs')
            os.makedirs(refs, exist_ok=True)
            with open(os.path.join(refs, 'main'), 'w') as fh:
                fh.write(commit)
    fetch(plan)
    # files that aren't on Hugging Face (Puppeteer's optical-flow weights, from their maker's own release): each checked
    # against the SHA-256 its maker puts in its name (torch hub's way), or the full one when Hearth has it
    for u in m.get('urls') or []:
        dest = os.path.join(MODELS, 'direct', u['name'])
        if not re.fullmatch(r'https://github\.com/[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+/releases/download/\S+', u.get('url', '')) or '/' in u['name']:
            raise Fail('Hearth only gets files from a maker\'s own GitHub release')
        ms = model_store()
        gkey = ms.github_key(u['url']) if ms else ''
        if not os.path.isfile(dest) and gkey and ms.from_r2(gkey, dest, {'sha256': u.get('sha256') or '', 'sha256Prefix': u.get('sha256Prefix') or ''}):
            set_job(mid, step='%s from your R2 bucket' % u['name'])
        if not os.path.isfile(dest):
            set_job(mid, step='downloading %s' % u['name'])
            os.makedirs(os.path.dirname(dest), exist_ok=True)
            with urllib.request.urlopen(urllib.request.Request(u['url'], headers={'User-Agent': 'Hearth-Forge'}), timeout=600) as r, open(dest + '.part', 'wb') as f:
                shutil.copyfileobj(r, f)
            h = hashlib.sha256(open(dest + '.part', 'rb').read()).hexdigest()
            if not (h == u.get('sha256') or (u.get('sha256Prefix') and h.startswith(u['sha256Prefix']))):
                os.unlink(dest + '.part')
                raise Fail('%s isn\'t the file its maker made (its SHA-256 doesn\'t match): not kept' % u['name'])
            os.replace(dest + '.part', dest)
            if gkey:
                ms.got(gkey, dest)
    extra = []
    # the other Hugging Face repos the model's own config files name (TRELLIS.2's DINOv3 and BiRefNet, …): got too,
    # each checked the same way; one Hugging Face doesn't have is skipped, one that asks for a licence stops the Get
    seen = {r for r, _, _ in plan}
    for repo in scan_repos(m, plan):
        if repo in seen:
            continue
        seen.add(repo)
        rev = next((p['commit'] for p in prev if p.get('repo') == repo), '')
        try:
            commit, files = hf_files(repo, rev, token)
        except Fail as e:
            if 'isn\'t on Hugging Face' in str(e):
                continue
            raise
        need = wanted(files, SCAN_INCLUDE)
        if need:
            extra.append((repo, commit, need))
    if extra:
        fetch(extra)
        plan += extra
    for rid in [m.get('runner')] + list(m.get('alsoRunners') or []):
        if rid:
            set_job(mid, step='getting its own code', progress=100)
            install_runner(rid, cat, lambda s: set_job(mid, step=s))

    total += sum(f['size'] for _, _, need in extra for f in need)

    def keep(d):
        d[mid] = {'done': True, 'at': int(time.time()), 'bytes': total,
                  'sources': [{'repo': r, 'commit': c, 'files': len(n)} for r, c, n in plan]}
    with _state_lock:
        lk = lock()
        keep(lk)
        write_json(LOCK, lk)


def remove_model(mid):
    """The model's own files go (a file another installed model still uses stays). Made models always stay."""
    lk = lock()
    e = lk.pop(mid, None)
    if not e:
        raise Fail('It isn\'t installed')
    used = {(s['repo'], s['commit']) for k, v in lk.items() for s in (v.get('sources') or [])}
    for s in e.get('sources', []):
        if (s['repo'], s['commit']) in used:
            continue
        d = snap_dir(s['repo'], s['commit'])
        if os.path.isdir(d) and not os.path.islink(d) and os.path.realpath(d).startswith(os.path.realpath(HUB) + os.sep):
            shutil.rmtree(d)
    write_json(LOCK, lk)


# ------------------------------------------------------------------ a model's own code (its runner)

UV_PIN = 'uv==0.13.5'
SKIP_ALWAYS = ('torch', 'torchvision', 'torchaudio', 'triton', 'xformers')
NAME_OF = re.compile(r'^\s*([A-Za-z0-9][A-Za-z0-9._-]*)')
GIT_PINNED = re.compile(r'git\+\S+@[0-9a-f]{40}(?:#\S*)?(?:\s|$)')


def runner_dir(rid):
    if not NAME_RE.fullmatch(rid):
        raise Fail('bad runner name')
    return os.path.join(RUNTIMES, rid)


def runner_python(rid):
    return os.path.join(runner_dir(rid), 'venv', 'bin', 'python')


def runner_src(rid, r=None):
    """Where the model's own code runs from: its repo, or the folder in it the maker names (Lyra 2.0: Lyra-2)."""
    r = r if r is not None else (catalog()['runners'].get(rid) or {})
    return os.path.join(runner_dir(rid), 'src', *[x for x in (r.get('root') or '').split('/') if x and x != '..'])


def runner_ready(rid, cat=None):
    """Its runtime is installed for this commit and this install list: a changed pip list (transformers <4.50 for
    Hunyuan3D 2, Nov 28) installs again into the same venv. A ready.json from before the list was kept counts as the
    list it was made with."""
    r = ((cat or catalog())['runners'].get(rid)) or {}
    ready = read_json(os.path.join(runner_dir(rid), 'ready.json'), {})
    if ready.get('commit') != r.get('commit') or not os.path.isfile(runner_python(rid)):
        return False
    return 'pip' not in ready or list(ready.get('pip') or []) == list(r.get('pip') or [])


def prebuilt_wanted(r, ready):
    """Parts this PC couldn't build (no CUDA toolkit) that Hearth has prebuilt (Actions › Hearth Forge parts), not tried
    yet with these files."""
    pre = {x['part']: x for x in r.get('prebuilt') or []}
    tried = set(ready.get('prebuiltTried') or [])
    # Only a missing part whose prebuilt file hasn't been tried: one that installed and one that didn't never makes
    # every make try again.
    return any(pre[m]['sha256'] not in tried for m in ready.get('missing') or [] if m in pre)


def ensure_prebuilt(rid, cat, step):
    """Before a make: an installed runner missing parts this PC couldn't build gets Hearth's prebuilt ones (once per
    set of files; nothing else in it is touched), so Hunyuan3D 2 paints textures again with no CUDA toolkit here."""
    r = cat['runners'].get(rid) or {}
    path = os.path.join(runner_dir(rid), 'ready.json')
    ready = read_json(path, {})
    if not ready or not prebuilt_wanted(r, ready):
        return
    missing = list(ready.get('missing') or [])
    got = install_prebuilt(rid, r, runner_python(rid), missing, step)
    ready['missing'] = [m for m in missing if m not in got]
    ready['built'] = list(ready.get('built') or []) + got
    ready['prebuiltTried'] = sorted(set(ready.get('prebuiltTried') or []) | {x['sha256'] for x in r.get('prebuilt') or [] if x['part'] in missing})
    write_json(path, ready)


def install_prebuilt(rid, r, py, missing, step):
    """Each missing part's prebuilt wheel (built for this runner's Python and PyTorch, for the RTX 30s to 50s), downloaded
    from Hearth's own forge-parts release, checked against the SHA-256 in models.json, then installed. Returns the parts
    it installed."""
    import hashlib
    got = []
    folder = os.path.join(runner_dir(rid), 'prebuilt')
    os.makedirs(folder, exist_ok=True)
    for x in r.get('prebuilt') or []:
        if x['part'] not in missing:
            continue
        url = x['url']
        if not url.startswith('https://github.com/Dragongamer9/hearth-os/releases/download/'):
            continue
        path = os.path.join(folder, url.rsplit('/', 1)[-1])
        step('getting %s, prebuilt' % x['part'].rsplit('/', 1)[-1])
        try:
            if not (os.path.isfile(path) and hashlib.sha256(open(path, 'rb').read()).hexdigest() == x['sha256']):
                with urllib.request.urlopen(urllib.request.Request(url, headers={'User-Agent': 'Hearth-Forge'}), timeout=600) as resp, open(path + '.part', 'wb') as f:
                    shutil.copyfileobj(resp, f)
                if hashlib.sha256(open(path + '.part', 'rb').read()).hexdigest() != x['sha256']:
                    os.unlink(path + '.part')
                    continue
                os.replace(path + '.part', path)
            code, out = cmd([py, '-m', 'pip', '--disable-pip-version-check', '--no-input', 'install', '--no-deps', '--force-reinstall', path], 900)
            if code == 0 and x.get('into'):
                # A part Hunyuan3D 2 loads from its own folder ("from .mesh_processor import ..."): the built module is
                # put there too, next to the maker's slower Python copy, which Python then passes over.
                code = 0 if place_from_wheel(path, os.path.join(runner_src(rid, r), *[p for p in x['into'].split('/') if p and p != '..'])) else 1
            if code == 0:
                got.append(x['part'])
        except (OSError, urllib.error.URLError):
            continue
    return got


def place_from_wheel(wheel, folder):
    """The compiled modules at a wheel's top level (name*.so, nothing in sub-folders, no odd names), copied into folder.
    True when at least one was put there."""
    import zipfile
    if not os.path.isdir(folder):
        return False
    n = 0
    with zipfile.ZipFile(wheel) as z:
        for name in z.namelist():
            if '/' in name or not name.endswith('.so') or not re.fullmatch(r'[A-Za-z_][A-Za-z0-9_]{0,63}', name.split('.', 1)[0]):
                continue
            tmp = os.path.join(folder, '.' + name + '.part')
            with z.open(name) as src, open(tmp, 'wb') as f:
                shutil.copyfileobj(src, f)
            os.chmod(tmp, 0o755)
            os.replace(tmp, os.path.join(folder, name))
            n += 1
    return n > 0


def req_name(line):
    m = NAME_OF.match(line)
    return m.group(1).lower().replace('_', '-').split('[')[0] if m else ''


def filter_requirements(text, r):
    """The maker's own requirements, as Hearth installs them: (now, built after, dropped). Index and option lines go
    (only PyPI and PyTorch's own index are used), PyTorch's own packages go (the CUDA 12.8 build is installed first and
    kept by a constraint), "skip" drops the maker's demo-only parts, "replace" pins a line the maker left unpinned (or raises a pin
    that no longer works on this Linux: Hunyuan3D 2.1's onnxruntime 1.16.3), and
    a git requirement that doesn't name a commit is refused: nothing installs that could change under it."""
    skip = {s.lower().replace('_', '-') for s in list(SKIP_ALWAYS) + list(r.get('skip') or [])}
    skip -= {req_name(x) for x in r.get('torch') or []}
    late_names = {s.lower().replace('_', '-') for s in r.get('late') or [] if not s.startswith(('git+', 'http'))}
    rep = r.get('replace') or {}
    now, late, dropped = [], [], []
    for raw in text.splitlines():
        line = raw.split(' #', 1)[0].strip() if not raw.strip().startswith('#') else ''
        if not line:
            continue
        line = rep.get(line, line)
        if line.startswith('-'):
            dropped.append(line)
            continue
        if line.startswith(('./', '../')):
            late.append(line)
            continue
        if 'git+' in line:
            if not GIT_PINNED.search(line + ' '):
                raise Fail('%s isn\'t pinned to a commit: Hearth won\'t install it' % line)
            (late if r.get('lateGit') or req_name(line.split('@')[0]) in late_names else now).append(line)
            continue
        name = req_name(line)
        if name in skip or name.startswith('nvidia-'):
            dropped.append(line)
        elif name in late_names:
            late.append(line)
        else:
            now.append(line)
    return now, late, dropped


def nvcc():
    """NVIDIA's CUDA compiler for the parts a model builds: (path, version) or ('', ''). The build tools Forge gets
    for itself (Get the build tools) count too."""
    for c in (shutil.which('nvcc') or '', '/usr/local/cuda/bin/nvcc', '/usr/lib/nvidia-cuda-toolkit/bin/nvcc', os.path.join(build_tools_dir(), 'bin', 'nvcc')):
        if c and os.path.isfile(c):
            code, out = cmd([c, '--version'], 30)
            m = re.search(r'release (\d+)\.(\d+)', out)
            if code == 0 and m:
                return c, '%s.%s' % m.groups()
    return '', ''


def build_tools_dir():
    return os.path.join(RUNTIMES, '.buildtools')


def cxx():
    """A C++ compiler for nvcc and the parts' C++ (Hearth OS has none of its own): the build tools' one first."""
    own = os.path.join(build_tools_dir(), 'bin', 'x86_64-conda-linux-gnu-g++')
    return own if os.path.isfile(own) else (shutil.which('g++') or '')


def tools_env(cc):
    """What a build needs to find the compilers: CUDA_HOME, and for the build tools' own ones CC/CXX, nvcc's host
    compiler and where their headers and libraries are (conda keeps CUDA's in targets/x86_64-linux)."""
    env = {'CUDA_HOME': os.path.dirname(os.path.dirname(cc))}
    bt = build_tools_dir()
    if cc.startswith(bt + os.sep):
        tg = os.path.join(bt, 'targets', 'x86_64-linux')
        cpp = cxx()
        env.update(CC=os.path.join(bt, 'bin', 'x86_64-conda-linux-gnu-gcc'), CXX=cpp, CUDAHOSTCXX=cpp, NVCC_CCBIN=cpp,
                   CPATH=os.pathsep.join([os.path.join(tg, 'include'), os.path.join(bt, 'include')]),
                   LIBRARY_PATH=os.pathsep.join([os.path.join(tg, 'lib'), os.path.join(tg, 'lib', 'stubs'), os.path.join(bt, 'lib')]),
                   PATH=os.path.join(bt, 'bin') + os.pathsep + os.environ.get('PATH', ''))
    return env


# NVIDIA's CUDA 12.8 compiler and a C++ compiler for a part Hearth hasn't prebuilt, from conda-forge (NVIDIA's own
# CUDA packages and GCC there), into ~/Hearth/Forge/runtimes/.buildtools: Forge's own folder, no admin password, the
# system untouched (Hearth OS has no compilers, and Debian 13's CUDA toolkit is 12.4, too old for the RTX 50s).
MICROMAMBA = ('https://github.com/mamba-org/micromamba-releases/releases/download/2.3.3-0/micromamba-linux-64',
              '9496f94a8b78c536573c93d946ec9bba74bd9ff79ee55aaa4b546e30db8f511b')
BUILD_TOOLS_PKGS = ['cuda-version=12.8', 'cuda-nvcc', 'cuda-cudart-dev', 'cuda-cccl', 'cuda-nvrtc-dev', 'cuda-nvtx-dev',
                    'cuda-profiler-api', 'libcublas-dev', 'libcusparse-dev', 'libcusolver-dev', 'libcurand-dev',
                    'libcufft-dev', 'gcc_linux-64=13', 'gxx_linux-64=13']
TOOLS = {'busy': False, 'step': '', 'error': ''}


def build_tools_state():
    cc, ccv = nvcc()
    return dict(TOOLS, ready=bool(cc and cxx()), nvcc=ccv, own=os.path.isfile(os.path.join(build_tools_dir(), 'bin', 'nvcc')))


def get_build_tools(step=lambda s: None):
    """micromamba (pinned, checked by its SHA-256) makes the build tools' folder; a new one is made beside it and
    only swapped in when it works, so a stopped download never leaves half a toolchain."""
    d = build_tools_dir()
    os.makedirs(RUNTIMES, exist_ok=True)
    if free_gb(RUNTIMES) < 8:
        raise Fail('Not enough free space for the build tools: they need about 8 GB free')
    mm = os.path.join(RUNTIMES, '.micromamba')
    url, sha = MICROMAMBA
    if not (os.path.isfile(mm) and hashlib.sha256(open(mm, 'rb').read()).hexdigest() == sha):
        step('getting micromamba')
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers={'User-Agent': 'Hearth-Forge'}), timeout=600) as r, open(mm + '.part', 'wb') as f:
                shutil.copyfileobj(r, f)
        except (OSError, urllib.error.URLError) as e:
            raise Fail('Couldn\'t download micromamba (it gets the build tools): %s' % e)
        if hashlib.sha256(open(mm + '.part', 'rb').read()).hexdigest() != sha:
            os.unlink(mm + '.part')
            raise Fail('micromamba isn\'t the file Hearth checked (its SHA-256 doesn\'t match): not used')
        os.chmod(mm + '.part', 0o755)
        os.replace(mm + '.part', mm)
    new = d + '.new'
    shutil.rmtree(new, ignore_errors=True)
    step('getting NVIDIA\'s CUDA 12.8 compiler and GCC 13 (about 3 GB)')
    code, out = cmd([mm, 'create', '-y', '-q', '-p', new, '-c', 'conda-forge', '--override-channels'] + BUILD_TOOLS_PKGS, 3 * 3600,
                    env=dict(os.environ, MAMBA_ROOT_PREFIX=os.path.join(RUNTIMES, '.mamba')))
    if code != 0 or not os.path.isfile(os.path.join(new, 'bin', 'nvcc')):
        shutil.rmtree(new, ignore_errors=True)
        raise Fail('The build tools didn\'t install: ' + out.strip()[-240:])
    old = d + '.old'
    shutil.rmtree(old, ignore_errors=True)
    if os.path.isdir(d):
        os.rename(d, old)
    os.rename(new, d)
    shutil.rmtree(old, ignore_errors=True)


def start_build_tools():
    with _jobs_lock:
        if TOOLS.get('busy'):
            return
        TOOLS.update(busy=True, step='starting', error='')

    def go():
        try:
            get_build_tools(lambda st: TOOLS.update(step=st))
            TOOLS.update(busy=False, step='')
        except Exception as e:  # noqa: BLE001
            TOOLS.update(busy=False, step='', error=str(e)[:300] or type(e).__name__)
    threading.Thread(target=go, daemon=True, name='build-tools').start()


def norm_item(x):
    x = x.strip()
    return (x[2:] if x.startswith('./') else x).rstrip('/')


def covered_by(r, item):
    """The prebuilt wheel (models.json "wheels", Actions › Hearth Forge parts) that stands in for a part this runner
    would otherwise compile: one that names the item in "for", or, for a named requirement, has its name."""
    it = norm_item(item)
    for wh in r.get('wheels') or []:
        if any(norm_item(k) == it for k in wh.get('for') or []):
            return wh
        if not item.strip().startswith(('git+', 'http', './', '../')) and req_name(item) == req_name(wh.get('name', '')):
            return wh
    return None


def is_pure(r, item):
    """A part installed after PyTorch only because its setup imports it (SPAR3D's CLIP and AlphaCLIP): plain Python,
    nothing compiled ("pure" in models.json names it)."""
    return any(p in item for p in r.get('pure') or [])


def must_compile(r, extra=()):
    """What this runner would still have to compile on the PC: its parts with no prebuilt wheel (Hunyuan3D 2's
    prebuilt painter parts count as prebuilt; plain-Python ones need no compiler)."""
    pre = {norm_item(x['part']) for x in r.get('prebuilt') or []}
    items = list(r.get('late') or []) + list(r.get('build') or []) + list(extra)
    return [x for x in items if norm_item(x) not in pre and not covered_by(r, x) and not is_pure(r, x)]


def part_label(item):
    item = norm_item(item)
    if '#subdirectory=' in item:
        return item.rsplit('=', 1)[-1].rsplit('/', 1)[-1]
    return item.split('@')[0].rstrip('/').split('/')[-1].replace('.git', '') if '/' in item else item


def tools_fail(r, parts):
    """No dead end: a part Hearth hasn't prebuilt is compiled here, which needs the build tools; Forge gets them."""
    names = ', '.join(sorted({part_label(x) for x in parts}))
    return Fail('%s needs parts Hearth hasn\'t prebuilt yet (%s), so they\'re built on this PC, which needs NVIDIA\'s CUDA '
                'compiler and a C++ compiler. Get the build tools (about 3 GB, in Forge\'s own folder, no password), then Get again'
                % (r['name'], names[:160]), {'kind': 'buildTools'})


def runner_preflight(rid, cat):
    """Before the weights are downloaded: a runner that would need the build tools, on a PC without them, says so now
    (not after 1.7 GB of weights)."""
    r = cat['runners'].get(rid) or {}
    if runner_ready(rid, cat) or r.get('optionalBuild'):
        return
    need = must_compile(r)
    cc, _ = nvcc()
    if need and not (cc and cxx()):
        raise tools_fail(r, need)


def cuda_arch(version):
    """What to build for: the RTX 50s' own sm_120 with CUDA 12.8 or newer; with an older toolkit, 8.9 and its PTX
    (which the card's driver compiles for itself)."""
    try:
        major, minor = (int(x) for x in version.split('.')[:2])
    except ValueError:
        return '8.9+PTX'
    return '12.0' if (major, minor) >= (12, 8) else '8.9+PTX'


def ensure_uv(step):
    """uv (pinned) in a folder of its own: it makes each model's environment with the Python its maker names."""
    d = os.path.join(RUNTIMES, '.uv')
    uv = os.path.join(d, 'bin', 'uv')
    if os.path.isfile(uv):
        return uv
    step('getting uv (Python environments)')
    code, out = cmd(['/usr/bin/python3', '-m', 'venv', d], 600)
    if code != 0:
        raise Fail('Couldn\'t make a Python environment (python3-venv): ' + out.strip()[-200:])
    code, out = cmd([os.path.join(d, 'bin', 'python'), '-m', 'pip', 'install', '--disable-pip-version-check', '--no-input', '--no-cache-dir', UV_PIN], 900)
    if code != 0 or not os.path.isfile(uv):
        raise Fail('uv didn\'t install: ' + out.strip()[-200:])
    return uv


def pip_install_cmd(py, cons, links=()):
    """The pip install command line for a model's runtime. --progress-bar is an install option: it goes after
    'install' (before it, pip stops with "no such option: --progress-bar")."""
    return [py, '-m', 'pip', '--disable-pip-version-check', '--no-input', '--no-cache-dir', 'install', '--progress-bar', 'off',
            '-c', cons] + list(links)


def install_runner(rid, cat, step):
    """The model's own code at its pinned commit (checked) into ~/Hearth/Forge/runtimes/<runner>, a Python environment
    with the Python its maker names, PyTorch's CUDA 12.8 build, the maker's own pinned requirements, then the parts it
    builds (with this PC's CUDA compiler, for this card). Anything wrong: you're told why, and nothing that was working
    is touched (a runtime is only ready when ready.json says so)."""
    r = cat['runners'][rid]
    d = runner_dir(rid)
    if runner_ready(rid, cat):
        return
    if not shutil.which('git'):
        raise Fail('git isn\'t on this PC')
    cc, ccv = nvcc()
    if not cxx():
        cc = ''
    if must_compile(r) and not cc and not r.get('optionalBuild'):
        raise tools_fail(r, must_compile(r))
    os.makedirs(d, exist_ok=True)
    src = os.path.join(d, 'src')
    if os.path.isdir(os.path.join(src, '.git')) and cmd(['git', '-C', src, 'rev-parse', 'HEAD'], 20)[1].strip() != r['commit']:
        shutil.rmtree(src, ignore_errors=True)
    if not os.path.isdir(os.path.join(src, '.git')):
        step('getting %s' % r['name'])
        tmp = src + '.new'
        shutil.rmtree(tmp, ignore_errors=True)
        cmd(['git', 'init', '-q', tmp], 60)
        code, out = cmd(['git', '-C', tmp, 'fetch', '-q', '--depth', '1', r['git'], r['commit']], 1800)
        if code != 0:
            shutil.rmtree(tmp, ignore_errors=True)
            raise Fail('Couldn\'t get %s: %s' % (r['name'], out.strip()[-200:]))
        cmd(['git', '-C', tmp, 'checkout', '-q', '--detach', 'FETCH_HEAD'], 300)
        code, got = cmd(['git', '-C', tmp, 'rev-parse', 'HEAD'], 20)
        if got.strip() != r['commit']:
            shutil.rmtree(tmp, ignore_errors=True)
            raise Fail('%s isn\'t the commit Hearth pinned: not installed' % r['name'])
        if r.get('submodules'):
            step('getting the parts it includes (submodules)')
            code, out = cmd(['git', '-C', tmp, 'submodule', 'update', '--init', '--recursive', '--depth', '1'], 3600)
            if code != 0:
                shutil.rmtree(tmp, ignore_errors=True)
                raise Fail('Couldn\'t get %s\'s submodules: %s' % (r['name'], out.strip()[-200:]))
        os.rename(tmp, src)
    root = runner_src(rid, r)
    venv = os.path.join(d, 'venv')
    py = runner_python(rid)
    if not os.path.isfile(py):
        step('making its Python environment (Python %s)' % r['python'] if r.get('python') else 'making its Python environment')
        if r.get('python'):
            code, out = cmd([ensure_uv(step), 'venv', '--seed', '--python', r['python'], venv], 1800, env=dict(os.environ, UV_PYTHON_INSTALL_DIR=os.path.join(RUNTIMES, '.python')))
        else:
            code, out = cmd(['/usr/bin/python3', '-m', 'venv', venv], 600)
        if code != 0 or not os.path.isfile(py):
            raise Fail('Couldn\'t make its Python environment: ' + out.strip()[-200:])
    env = dict(os.environ, PATH=os.path.join(venv, 'bin') + os.pathsep + os.environ.get('PATH', ''), VIRTUAL_ENV=venv, MAX_JOBS='4', NATTEN_N_WORKERS='4', FORCE_CUDA='1')
    if cc:
        arch = cuda_arch(ccv)
        env.update(tools_env(cc), TORCH_CUDA_ARCH_LIST=arch, NATTEN_CUDA_ARCH=arch.split('+')[0])
    env.update({k: str(v) for k, v in (r.get('env') or {}).items()})
    torch = r.get('torch') or ['torch==2.7.1', 'torchvision==0.22.1']
    cons = os.path.join(d, 'constraints.txt')
    with open(cons, 'w') as f:
        f.write('\n'.join(x for x in torch if req_name(x) in ('torch', 'torchvision', 'torchaudio')) + '\n')
    links = [a for u in r.get('findLinks') or [] for a in ('--find-links', u)]

    def pip(args, timeout, label, isolated=True):
        step(label)
        base = pip_install_cmd(py, cons, links)
        code, out = cmd(base + ([] if isolated else ['--no-build-isolation']) + args, timeout, cwd=root, env=env)
        if code != 0:
            raise Fail('%s didn\'t work: %s' % (label[0].upper() + label[1:], out.strip()[-240:]))
    if cmd([py, '-m', 'pip', 'show', 'torch'], 120)[0] != 0:
        pip(['--index-url', TORCH_INDEX] + torch, 3 * 3600, 'downloading PyTorch for CUDA 12.8 (a few GB)')
    now, late, dropped = [], [], []
    for rf in r.get('requirements') or []:
        p = os.path.join(root, *rf.split('/'))
        if os.path.realpath(p).startswith(os.path.realpath(src) + os.sep) and os.path.isfile(p):
            with open(p, encoding='utf-8', errors='replace') as f:
                a, b, c = filter_requirements(f.read(), r)
            now += a
            late += b
            dropped += c
    # the maker's own list: what a prebuilt wheel stands in for isn't installed from it (the wheel is, below)
    now = [x for x in now if not covered_by(r, x)]
    late = [x for x in late if not covered_by(r, x)]
    local = [x for x in late if x.startswith(('./', '../'))]
    if must_compile({k: v for k, v in r.items() if k not in ('late', 'build')}, local) and not cc and not r.get('optionalBuild'):
        raise tools_fail(r, local)
    if now:
        req = os.path.join(d, 'requirements-hearth.txt')
        with open(req, 'w') as f:
            f.write('\n'.join(now) + '\n')
        pip(['--no-deps', '-r', req] if r.get('noDeps') else ['-r', req], 3 * 3600, 'installing what %s needs (its own list)' % r['name'])
    if r.get('pip'):
        pip(list(r['pip']), 3600, 'installing what %s needs' % r['name'])
    # parts Hearth built for it (Actions › Hearth Forge parts: PyTorch3D, nvdiffrast, CuMesh…), each checked by its
    # SHA-256; installed without their own dependencies (what they need is in the runner's lists), so nothing can swap
    # the PyTorch build
    for wh in r.get('wheels') or []:
        if not re.fullmatch(r'[0-9a-f]{64}', wh.get('sha256', '')) or not wh['url'].startswith('https://github.com/Dragongamer9/hearth-os/releases/download/'):
            raise Fail('%s for %s isn\'t ready in Hearth yet (Hearth Forge parts): try again after the next Hearth Forge update' % (wh['name'], r['name']))
        path = os.path.join(d, 'prebuilt', wh['url'].rsplit('/', 1)[-1])
        os.makedirs(os.path.dirname(path), exist_ok=True)
        step('getting %s, prebuilt' % wh['name'])
        if not (os.path.isfile(path) and hashlib.sha256(open(path, 'rb').read()).hexdigest() == wh['sha256']):
            with urllib.request.urlopen(urllib.request.Request(wh['url'], headers={'User-Agent': 'Hearth-Forge'}), timeout=900) as resp, open(path + '.part', 'wb') as f:
                shutil.copyfileobj(resp, f)
            if hashlib.sha256(open(path + '.part', 'rb').read()).hexdigest() != wh['sha256']:
                os.unlink(path + '.part')
                raise Fail('%s isn\'t the file Hearth built (its SHA-256 doesn\'t match): not installed' % wh['name'])
            os.replace(path + '.part', path)
        pip(['--no-deps', path], 1800, 'installing %s' % wh['name'])
        if wh.get('into') and not place_from_wheel(path, os.path.join(runner_src(rid, r), *[p for p in wh['into'].split('/') if p and p != '..'])):
            # a part the model loads from its own folder (Step1X-3D's mesh_processor, like Hunyuan3D 2's)
            raise Fail('%s didn\'t go into %s\'s own folder' % (wh['name'], r['name']))
    deferred = [x for x in late if not x.startswith(('./', '../'))]
    names = {req_name(x) for x in deferred if not x.startswith(('git+', 'http'))}
    for item in deferred + [x for x in r.get('late') or [] if x.startswith(('git+', 'http')) or req_name(x) not in names]:
        if covered_by(r, item):
            continue
        if not cc and not is_pure(r, item):
            raise tools_fail(r, [item])
        pip((['--no-deps'] if r.get('lateNoDeps') else []) + [item], 3 * 3600, 'building %s' % part_label(item), isolated=False)
    for h in r.get('hub') or []:
        owner, name = h['repo'].split('/')
        hd = os.path.join(d, 'torch', 'hub', '%s_%s_main' % (owner, name))
        if not os.path.isdir(hd):
            step('getting %s (pinned)' % h['repo'])
            tmp = hd + '.new'
            shutil.rmtree(tmp, ignore_errors=True)
            cmd(['git', 'init', '-q', tmp], 60)
            code, out = cmd(['git', '-C', tmp, 'fetch', '-q', '--depth', '1', 'https://github.com/%s.git' % h['repo'], h['commit']], 1800)
            cmd(['git', '-C', tmp, 'checkout', '-q', '--detach', 'FETCH_HEAD'], 300)
            if code != 0 or cmd(['git', '-C', tmp, 'rev-parse', 'HEAD'], 20)[1].strip() != h['commit']:
                shutil.rmtree(tmp, ignore_errors=True)
                raise Fail('Couldn\'t get %s at the commit Hearth pinned' % h['repo'])
            os.rename(tmp, hd)
    built, missing = [], []
    pre = {norm_item(x['part']) for x in r.get('prebuilt') or []}
    for part in [x for x in late if x.startswith(('./', '../'))] + list(r.get('build') or []):
        part = norm_item(part)
        if covered_by(r, part):
            continue
        # Hearth's prebuilt copy first (Hunyuan3D 2's painter parts); built here only when that doesn't install
        if part in pre and install_prebuilt(rid, r, py, [p['part'] for p in r['prebuilt'] if norm_item(p['part']) == part], step):
            built.append(part)
            continue
        try:
            if not cc:
                raise tools_fail(r, [part])
            pip(['./' + part], 3600, 'building %s' % part, isolated=False)
            built.append(part)
        except Fail:
            if not r.get('optionalBuild'):
                raise
            missing.append(part)
    if r.get('editable'):
        spec = r['editable']
        extra = []
        if r.get('constraints'):
            cp = os.path.join(root, *r['constraints'].split('/'))
            if os.path.isfile(cp):
                keep = os.path.join(d, 'constraints-maker.txt')
                with open(cp, encoding='utf-8', errors='replace') as f, open(keep, 'w') as o:
                    given = {req_name(w.get('name', '')) for w in r.get('wheels') or []} | {req_name(x) for x in r.get('pip') or [] if ' @ ' in x}
                    o.write('\n'.join(x for x in f.read().splitlines() if req_name(x) not in SKIP_ALWAYS and req_name(x) not in given and not req_name(x).startswith('nvidia-') and not x.strip().startswith('-')) + '\n')
                extra = ['-c', keep]
        pip(extra + ([] if r.get('editableDeps') else ['--no-deps']) + ['-e', spec], 3 * 3600, 'installing %s itself' % r['name'], isolated=False)
    for argv in r.get('sh') or []:
        step('running its own setup step (%s)' % ' '.join(argv))
        code, out = cmd(list(argv), 1800, cwd=root, env=env)
        if code != 0:
            raise Fail('Its setup step (%s) didn\'t work: %s' % (' '.join(argv), out.strip()[-200:]))
    code, out = cmd([py, '-c', 'import json, torch; c = torch.cuda.is_available(); print(json.dumps({"torch": torch.__version__, "cuda": c, "gpu": torch.cuda.get_device_name(0) if c else ""}))'], 300)
    info = {}
    try:
        info = json.loads(out.strip().splitlines()[-1]) if code == 0 else {}
    except (ValueError, IndexError):
        pass
    # rembg's own cut-out model (it checks its MD5 itself), now rather than at the first make, where a model uses it
    env2 = dict(os.environ, U2NET_HOME=os.path.join(MODELS, 'u2net'))
    cmd([py, '-c', 'import rembg; rembg.new_session()'], 900, env=env2)
    tried = sorted(x['sha256'] for x in r.get('prebuilt') or [])
    write_json(os.path.join(d, 'ready.json'), {'commit': r['commit'], 'pip': list(r.get('pip') or []), 'built': built, 'missing': missing, 'prebuiltTried': tried, 'dropped': dropped[:80], 'python': r.get('python', 'system'),
                                                'nvcc': ccv, 'arch': env.get('TORCH_CUDA_ARCH_LIST', ''), 'torch': str(info.get('torch', ''))[:40],
                                                'cuda': info.get('cuda') is True, 'at': int(time.time())})


# ------------------------------------------------------------------ the queue and the one being made

_jobs_lock = threading.Lock()
JOBS = {}      # model id -> {step, progress, error} (getting)
WAKE = threading.Event()


def set_job(mid, **kw):
    with _jobs_lock:
        JOBS.setdefault(mid, {}).update(kw)


def queue():
    return state().get('queue') or []


def made_dirs():
    out = []
    try:
        names = os.listdir(FORGE)
    except OSError:
        return out
    for n in names:
        d = os.path.join(FORGE, n)
        if n in ('models', 'exports', 'runtimes') or n.startswith('.') or not os.path.isfile(os.path.join(d, 'ask.json')):
            continue
        out.append(d)
    return out


def made_item(d):
    ask = read_json(os.path.join(d, 'ask.json'), {})
    st = read_json(os.path.join(d, 'stats.json'), {})
    done = read_json(os.path.join(d, 'done.json'), {})
    files = sorted(f for f in os.listdir(d) if not f.startswith('.')) if os.path.isdir(d) else []
    return {'id': os.path.basename(d), 'title': ask.get('title') or os.path.basename(d), 'ask': ask, 'stats': st, 'done': done,
            'files': files, 'at': done.get('at') or ask.get('at') or 0}


def add_job(ask, photos):
    """A new one: its folder in ~/Hearth/Forge with the photos, the words and the settings, then into the queue."""
    title = (ask.get('title') or ask.get('words') or 'A model').strip()[:80]
    base = slug(title)
    name = base
    n = 2
    while os.path.exists(os.path.join(FORGE, name)):
        name = '%s-%d' % (base, n)
        n += 1
    d = os.path.join(FORGE, name)
    os.makedirs(d)
    names = []
    for i, b in enumerate(photos[:6]):
        fn = 'photo.png' if i == 0 else 'photo-%d.png' % (i + 1)
        with open(os.path.join(d, fn), 'wb') as f:
            f.write(b)
        names.append(fn)
    ask = dict(ask, title=title, photos=names, at=int(time.time()))
    write_json(os.path.join(d, 'ask.json'), ask)
    state_set(lambda s: s.setdefault('queue', []).append(name))
    WAKE.set()
    return name


def worker():
    """One at a time, in a program of its own at low priority; waits while you play (it would take the graphics card)."""
    while True:
        q = queue()
        if not q:
            WAKE.wait(30)
            WAKE.clear()
            continue
        name = q[0]
        d, kind = job_dir(name)
        if not os.path.isdir(d):
            state_set(lambda s: s.__setitem__('queue', [x for x in s.get('queue', []) if x != name]))
            continue
        while game_running():
            job_progress(d, kind, 'waiting while you play', 0)
            time.sleep(20)
        try:
            os.unlink(os.path.join(d, 'stop'))
        except OSError:
            pass
        if kind == 'rig':
            run_rig(d)
        elif kind.startswith('move-'):
            run_move(d, kind)
        else:
            run_one(d)
        state_set(lambda s: s.__setitem__('queue', [x for x in s.get('queue', []) if x != name]))


def vram_gb():
    """This PC's graphics card memory in GB (nvidia-smi), 0 without one; HEARTH_FORGE_VRAM in the tests."""
    if os.environ.get('HEARTH_FORGE_VRAM'):
        return float(os.environ['HEARTH_FORGE_VRAM'])
    return float(gpu().get('vramTotal') or 0) / 1e9


def too_big(m, vram):
    return ('%s needs a graphics card with %d GB (%s\'s own figure) and has no low-memory mode, so it can\'t be made on this PC\'s %d GB: '
            'make it on a bigger PC of yours (Settings › Where models are made)' % (m['name'], m['vramMin'], m.get('vramWho') or m['maker'], round(vram)))


def runner_env(rid, cat):
    """What a model's own program runs with: only the files Get checked (Hugging Face offline, Hearth's own folder),
    the runtime's own torch hub (its pinned dinov2, StableNormal), the maker's own settings, its code on the path."""
    r = cat['runners'][rid]
    src = runner_src(rid, r)
    env = dict(os.environ, HF_HUB_CACHE=HUB, HF_HOME=os.path.join(MODELS, '.hf-home'), HF_HUB_OFFLINE='1', TRANSFORMERS_OFFLINE='1', HF_HUB_DISABLE_TELEMETRY='1',
               HY3DGEN_MODELS=os.path.join(MODELS, '.none'), U2NET_HOME=os.path.join(MODELS, 'u2net'), TORCH_HOME=os.path.join(runner_dir(rid), 'torch'),
               PYTHONUNBUFFERED='1', PATH=os.path.dirname(runner_python(rid)) + os.pathsep + os.environ.get('PATH', ''))
    env.update({k: str(v) for k, v in (r.get('env') or {}).items()})
    env['PYTHONPATH'] = os.pathsep.join([src] + [os.path.join(src, x) for x in r.get('path') or []])
    return env, src


def spawn(d, rid, args, cat, log='log.txt'):
    """One step in the model's own Python, in a program (and process group) of its own at low priority; Stop ends it
    and everything it started."""
    env, src = runner_env(rid, cat)
    with open(os.path.join(d, log), 'a') as lf:
        p = subprocess.Popen(['nice', '-n', '10', runner_python(rid), os.path.realpath(__file__)] + args, cwd=src, env=env, stdin=subprocess.DEVNULL,
                             stdout=lf, stderr=subprocess.STDOUT, start_new_session=True)
        while p.poll() is None:
            time.sleep(1)
            if os.path.exists(os.path.join(d, 'stop')):
                try:
                    os.killpg(p.pid, signal.SIGTERM)
                except OSError:
                    p.terminate()
    return p.returncode


def log_tail(d, log='log.txt'):
    try:
        with open(os.path.join(d, log), errors='replace') as f:
            tail = f.read()[-600:]
    except OSError:
        tail = ''
    return (tail.strip().splitlines() or ['no reason given'])[-1][:300]


def ready_to_make(m, cat, lk=None):
    return installed(m, lk) and all(runner_ready(x, cat) for x in [m['runner']] + list(m.get('alsoRunners') or []))


def painter_ready(cat, lk=None):
    """Hunyuan3D 2.0's painter: its runtime and its paint files (Hunyuan3D 2.0, 2.0 mini or 2.1 bring them)."""
    if not runner_ready('hunyuan3d2', cat):
        return False
    try:
        return os.path.isdir(os.path.join(snapshot('tencent/Hunyuan3D-2'), 'hunyuan3d-paint-v2-0'))
    except Fail:
        return False


def first_shape(d, ask, m, cat):
    """A refiner's first shape (Hi3D 1.0, UltraShape): the made model you picked (ask "from"), or made now by the
    first of its "coarse" models that's got, shape only, into coarse.glb."""
    src = ask.get('from') or ''
    if src and re.fullmatch(r'[a-z0-9][a-z0-9-]{0,48}', src) and os.path.isfile(os.path.join(FORGE, src, 'model.glb')):
        shutil.copyfile(os.path.join(FORGE, src, 'model.glb'), os.path.join(d, 'coarse.glb'))
        return
    lk = lock()
    for cid in m.get('coarse') or []:
        c = model_of(cid, cat)
        if ready_to_make(c, cat, lk):
            set_progress(d, {'stage': 'first shape with %s' % c['name'], 'progress': 3})
            code = spawn(d, c['runner'], ['run', d, '--as', cid, '--out', 'coarse.glb', '--textures', 'none'], cat)
            if code != 0 or not os.path.isfile(os.path.join(d, 'coarse.glb')):
                raise Fail('Its first shape (%s) stopped: %s' % (c['name'], log_tail(d)))
            return
    names = ' or '.join(model_of(x, cat)['name'] for x in (m.get('coarse') or [])[:2])
    raise Fail('%s makes another model\'s shape finer: Get %s first, for the shape it starts from' % (m['name'], names))


def make_model(d, ask, step=None):
    """One model made from the job's ask: its picture from the words (Hearth Imagine's ComfyUI), its shape by the
    model's own program, its textures by Hunyuan3D 2.0's painter when the model makes a shape only, and its preview.
    step(name) is told as each part starts ("picture", "shape", "textures"; a monster job's steps). Returns (the
    model's catalog entry, its timing); raises Fail with what went wrong in plain words."""
    step = step or (lambda name: None)
    cat = catalog()
    m = model_of(ask.get('model') or '', cat)
    if not m.get('runner'):
        raise Fail('Hearth Forge can\'t make with %s yet: its own code isn\'t in Hearth Forge (it can be got and kept)' % m['name'])
    if not installed(m):
        raise Fail('Get %s first (Models)' % m['name'])
    if not ready_to_make(m, cat):
        raise Fail('%s\'s own code isn\'t installed yet: press Get again (Models)' % m['name'])
    for rid in {m['runner'], 'hunyuan3d2'}:  # the painter is Hunyuan3D 2's, whichever model makes the shape
        try:
            ensure_prebuilt(rid, cat, lambda st: set_progress(d, {'stage': st, 'progress': 1}))
        except (Fail, OSError, KeyError):
            pass
    vram = vram_gb()
    if m.get('vramMin') and vram < float(m['vramMin']):
        raise Fail(too_big(m, vram))
    native = (m.get('run') or {}).get('words') == 'native'
    t = time.time()
    pic_secs = None
    if ask.get('mode') in ('words', 'picture') and not os.path.isfile(os.path.join(d, 'photo.png')) and not native:
        step('picture')
        set_progress(d, {'stage': 'drawing its concept picture' if ask.get('pipeline') == 'monster' else 'making a picture from your words', 'progress': 2})
        picture_from_words(ask, d)
        pic_secs = int(time.time() - t)
    elif ask.get('change') and os.path.isfile(os.path.join(d, 'photo.png')):
        step('picture')
        set_progress(d, {'stage': 'changing the picture with your words', 'progress': 2})
        picture_from_words(ask, d, start=os.path.join(d, 'photo.png'))
        pic_secs = int(time.time() - t)
    open(os.path.join(d, 'log.txt'), 'w').close()
    step('shape')
    # the picture model and the 3D model don't fit together on a 12 GB card (the owner's, Nov 28)
    comfy_free()
    if m.get('coarse'):
        first_shape(d, ask, m, cat)
        comfy_free()
    code = spawn(d, m['runner'], ['run', d], cat)
    glb, splat = os.path.join(d, 'model.glb'), os.path.join(d, 'splat.ply')
    if code != 0 or not (os.path.isfile(glb) or os.path.isfile(splat)):
        try:
            with open(os.path.join(d, 'log.txt'), errors='replace') as f:
                oom = out_of_memory_words(f.read()[-4000:])
        except OSError:
            oom = None
        raise Fail(oom or ('It stopped: ' + log_tail(d)))
    res = read_json(os.path.join(d, 'result.json'), {})
    timing = read_json(os.path.join(d, 'progress.json'), {}).get('timing') or {}
    if pic_secs is not None:
        timing['picture'] = pic_secs
    if not os.path.isfile(glb):
        set_progress(d, {'stage': 'making a mesh from its splat', 'progress': 92, 'timing': timing})
        splat_to_mesh(splat, glb, up=(m.get('run') or {}).get('up', 'y'), detail=ask.get('detail', 'high'))
        res['meshFromSplat'] = True
        write_json(os.path.join(d, 'result.json'), res)
    if res.get('note'):
        timing['note'] = res['note'][:200]
    if res.get('shapeOnly') and ask.get('textures', 'pbr') != 'none' and m.get('paint'):
        if painter_ready(cat):
            step('textures')
            t = time.time()
            set_progress(d, {'stage': 'painting its textures (Hunyuan3D 2.0)', 'progress': 60, 'timing': timing})
            shutil.copyfile(glb, os.path.join(d, 'model-shape.glb'))
            comfy_free()
            if spawn(d, m['paint'], ['paint', d], cat) == 0 and os.path.isfile(glb):
                timing['textures'] = int(time.time() - t)
                steps = read_json(os.path.join(d, 'texture-steps.json'), {})
                if isinstance(steps, dict) and steps:
                    timing['textureSteps'] = steps
            else:
                shutil.copyfile(os.path.join(d, 'model-shape.glb'), glb)
                timing['texturesFailed'] = ('Its textures couldn\'t be painted (%s): the shape is kept' % log_tail(d))[:300]
        else:
            timing['note'] = ((timing.get('note', '') + ' · ') if timing.get('note') else '') + 'Shape only: Get Hunyuan3D 2.0 and its painter paints this one'
    make_preview(d)
    return m, timing


def run_one(d):
    ask = read_json(os.path.join(d, 'ask.json'), {})
    if ask.get('pipeline') == 'monster':
        return run_monster(d)
    t0 = time.time()
    try:
        m, timing = make_model(d, ask)
        write_json(os.path.join(d, 'done.json'), {'ok': True, 'at': int(time.time()), 'secs': int(time.time() - t0), 'timing': timing, 'model': m['name']})
        shutil.rmtree(os.path.join(d, '.work'), ignore_errors=True)
    except Exception as e:  # noqa: BLE001 - every reason is told to the person
        write_json(os.path.join(d, 'done.json'), {'ok': False, 'at': int(time.time()), 'error': str(e)[:400]})
    try:
        os.unlink(os.path.join(d, 'progress.json'))
    except OSError:
        pass


PERSON_WORDS = re.compile(r'\b(character|person|people|man|woman|boy|girl|human|agent|soldier|knight|figure|figurine|guard|warrior|hero|zombie)s?\b', re.I)
CREATURE_WORDS = re.compile(r'\b(creature|monster|beast|animal|rat|mouse|wolf|dog|cat|fox|bear|dragon|goblin|orc|elf|dwarf|troll|demon|undead|skeleton|adult|kid|child)s?\b', re.I)


MIN_COVER = 0.20


def is_person(ask):
    """A character, person or creature: its words say so, or it was asked for from Characters."""
    words = '%s %s' % (ask.get('words', ''), ask.get('change', ''))
    return bool(PERSON_WORDS.search(words) or CREATURE_WORDS.search(words) or ask.get('page') in ('characters', 'clothing')
                or ask.get('kind') in ('characters', 'clothing'))


def picture_seed(ask):
    """The picture's seed. The app sends sameAgain and gives every Make a new seed unless Same result again is on, so its
    seed is the picture's too: on, the last picture comes back. A monster has its own seed (Roll gives each one its
    own). An ask without sameAgain (an older app sent 71204 every time, Dec 21) gets a new picture each run."""
    if 'sameAgain' in ask or ask.get('pipeline') == 'monster':
        return int(ask.get('seed') or 1)
    return random.SystemRandom().randrange(1, 2 ** 31 - 1)


def figure_cover(img):
    """How much of the picture the cut-out figure covers (0..1): its bounding box's share of the picture, but a long
    thin thing (a sword across the frame) that reaches across at least half the picture counts as filling it."""
    a = img.getchannel('A')
    box = a.point(lambda v: 255 if v > 16 else 0).getbbox()
    if not box:
        return 0.0
    bw, bh = (box[2] - box[0]) / float(img.width), (box[3] - box[1]) / float(img.height)
    return 1.0 if max(bw, bh) >= 0.5 else bw * bh


def negative_words(ask):
    """What the picture shouldn't have: no people, unless the words ask for a character, person, agent, soldier or figure."""
    words = '%s %s' % (ask.get('words', ''), ask.get('change', ''))
    return 'cropped, several objects, text, blurry' + ('' if PERSON_WORDS.search(words) else ', people')


def comfy_free():
    """Asks Hearth Imagine's ComfyUI to let go of its models and the card's memory (POST /free): on a 12 GB card the
    picture model and the 3D model don't fit together. Nothing happens when ComfyUI isn't running."""
    try:
        req = urllib.request.Request(COMFY + '/free', data=json.dumps({'unload_models': True, 'free_memory': True}).encode(), method='POST',
                                     headers={'Content-Type': 'application/json'})
        with urllib.request.urlopen(req, timeout=15):
            pass
        time.sleep(1)
    except Exception:  # noqa: BLE001 - ComfyUI off or older: nothing to free
        pass


def gpu_users():
    """The other programs using the graphics card (nvidia-smi's compute apps, named from /proc), for a model that ran
    out of the card's memory."""
    try:
        out = subprocess.run(['nvidia-smi', '--query-compute-apps=pid,used_memory', '--format=csv,noheader,nounits'], capture_output=True, text=True, timeout=10).stdout
    except (OSError, subprocess.SubprocessError):
        return []
    me = os.getpid()
    users = []
    for line in out.splitlines():
        bits = [x.strip() for x in line.split(',')]
        if len(bits) < 2 or not bits[0].isdigit() or int(bits[0]) == me:
            continue
        try:
            with open('/proc/%s/cmdline' % bits[0], 'rb') as f:
                argv = [a.decode(errors='replace') for a in f.read().split(b'\0') if a]
        except OSError:
            argv = []
        name = ' '.join(os.path.basename(a) if i == 0 else a for i, a in enumerate(argv[:3])) or 'pid %s' % bits[0]
        users.append('%s (%s MB)' % (name[:80], bits[1]))
    return users


def out_of_memory_words(text):
    """A CUDA out-of-memory error said plainly, with what else holds the card; None for any other error."""
    if 'out of memory' not in text.lower():
        return None
    others = gpu_users()
    if others:
        return 'The graphics card ran out of memory. Also using it: %s. Close those (or pick a smaller detail) and make it again' % '; '.join(others[:5])
    return 'The graphics card ran out of memory: pick a smaller detail or a lighter model and make it again'


def checkpoints(info):
    """The picture models ComfyUI has (/object_info/CheckpointLoaderSimple), in its older answer ([[names]]) or its
    newer one (["COMBO", {"options": [names]}])."""
    try:
        v = info['CheckpointLoaderSimple']['input']['required']['ckpt_name']
    except (KeyError, TypeError):
        return []
    if v and isinstance(v[0], list):
        return [x for x in v[0] if isinstance(x, str)]
    if len(v) > 1 and isinstance(v[1], dict):
        return [x for x in v[1].get('options') or [] if isinstance(x, str)]
    return []


def pick_checkpoint(names):
    """The picture model Forge draws with: Hearth's own XL first, then any other SDXL model (not a refiner), else the
    first (the pictures are 1024 across, what XL models are made for)."""
    low = [(n, n.lower()) for n in names]
    for want in (lambda x: 'hearth' in x and 'xl' in x, lambda x: 'xl' in x and 'refiner' not in x):
        for n, x in low:
            if want(x):
                return n
    return names[0]


def picture_from_words(ask, d, start=None):
    """Words → picture with Hearth Imagine's ComfyUI on this PC (its own API): one object on a plain background,
    or (Change it with words…) your photo changed by the words."""
    def call(method, path, body=None):
        req = urllib.request.Request(COMFY + path, data=json.dumps(body).encode() if body is not None else None, method=method,
                                     headers={'Content-Type': 'application/json'})
        with urllib.request.urlopen(req, timeout=30) as r:
            return json.load(r)
    try:
        info = call('GET', '/object_info/CheckpointLoaderSimple')
    except Exception:
        raise Fail('Words need Hearth Imagine\'s ComfyUI on this PC (turn it on in Hearth Imagine)')
    ckpts = checkpoints(info)
    if not ckpts:
        raise Fail('ComfyUI has no picture model yet: get one in Hearth Imagine (Your picture models)')
    monster = ask.get('pipeline') == 'monster'
    person = not monster and is_person(ask)
    neg = negative_words(ask)
    if monster:
        # a monster's concept picture: its own prompt (forge_gen.monster_prompt: full body, a neutral pose, a plain
        # background) and what it must never look like (a toy, plastic, a figurine), on the square: many are wide
        words = '%s, %s' % (ask.get('words', ''), ask.get('change', ''))
        neg = ask.get('negative') or neg
    elif person:
        # a character, person or creature: full body on a tall canvas (a 315 px figure in a 1024 px square became a coin, Dec 21)
        words = '%s, %s, full body from head to feet, standing, front view, arms slightly away from the body, fills the frame, plain light grey background, sharp, real materials' % (ask.get('words', ''), ask.get('change', ''))
    else:
        words = '%s, %s, a single object, centred, whole, plain light grey background, product photo, sharp, real materials' % (ask.get('words', ''), ask.get('change', ''))
    seed = picture_seed(ask)
    g = {'1': {'class_type': 'CheckpointLoaderSimple', 'inputs': {'ckpt_name': pick_checkpoint(ckpts)}},
         '2': {'class_type': 'CLIPTextEncode', 'inputs': {'text': words.strip(', '), 'clip': ['1', 1]}},
         '3': {'class_type': 'CLIPTextEncode', 'inputs': {'text': neg, 'clip': ['1', 1]}},
         '5': {'class_type': 'KSampler', 'inputs': {'seed': seed, 'steps': 32 if monster else 28, 'cfg': 6.0 if monster else 6.5, 'sampler_name': 'dpmpp_2m', 'scheduler': 'karras',
                                                    'denoise': 1.0, 'model': ['1', 0], 'positive': ['2', 0], 'negative': ['3', 0], 'latent_image': ['4', 0]}},
         '6': {'class_type': 'VAEDecode', 'inputs': {'samples': ['5', 0], 'vae': ['1', 2]}},
         '7': {'class_type': 'SaveImage', 'inputs': {'images': ['6', 0], 'filename_prefix': 'Forge/picture'}}}
    if start:
        with open(start, 'rb') as f:
            img = f.read()
        b = '----hearthforge%d' % int(time.time())
        body = ('--%s\r\nContent-Disposition: form-data; name="image"; filename="forge-%s.png"\r\nContent-Type: image/png\r\n\r\n' % (b, os.path.basename(d))).encode() + img + ('\r\n--%s--\r\n' % b).encode()
        req = urllib.request.Request(COMFY + '/upload/image', data=body, method='POST', headers={'Content-Type': 'multipart/form-data; boundary=' + b})
        with urllib.request.urlopen(req, timeout=60) as r:
            up = json.load(r)['name']
        g['8'] = {'class_type': 'LoadImage', 'inputs': {'image': up}}
        g['4'] = {'class_type': 'VAEEncode', 'inputs': {'pixels': ['8', 0], 'vae': ['1', 2]}}
        g['5']['inputs']['denoise'] = 0.55
    else:
        w, h = (832, 1216) if person else (1024, 1024)
        g['4'] = {'class_type': 'EmptyLatentImage', 'inputs': {'width': w, 'height': h, 'batch_size': 1}}
    pid = call('POST', '/prompt', {'prompt': g, 'client_id': 'hearth-forge'})['prompt_id']
    for _ in range(900):
        time.sleep(2)
        h = call('GET', '/history/' + pid).get(pid)
        if h and h.get('outputs'):
            im = next(iter(o['images'][0] for o in h['outputs'].values() if o.get('images')))
            q = urllib.parse.urlencode({'filename': im['filename'], 'subfolder': im.get('subfolder', ''), 'type': im.get('type', 'output')})
            with urllib.request.urlopen(COMFY + '/view?' + q, timeout=60) as r:
                data = r.read()
            if start:
                os.replace(start, os.path.join(d, 'photo-before.png'))
            with open(os.path.join(d, 'photo.png'), 'wb') as f:
                f.write(data)
            ask2 = read_json(os.path.join(d, 'ask.json'), {})
            ask2['photos'] = ['photo.png']
            write_json(os.path.join(d, 'ask.json'), ask2)
            return
    raise Fail('ComfyUI didn\'t make the picture')


# ------------------------------------------------------------------ inside a runner's own Python: one model made

DETAIL = {'draft': (192, 20), 'good': (256, 30), 'high': (320, 40), 'highest': (384, 50)}
TEXSIZE = {'1k': 1024, '2k': 2048, '4k': 4096}


class Ctx:
    """One model being made, as forge_runners sees it (its folder, the ask, the model's run settings, its code, this
    card's memory, the photo, how far it is)."""
    Fail = Fail

    def __init__(self, d, m, cat, ask, out='model.glb', textures=None):
        rid = m['runner']
        self.d, self.m, self.ask, self.cat = d, m, ask, cat
        self.run = m.get('run') or {}
        self.src = runner_src(rid, cat['runners'][rid])
        self.py = runner_python(rid) if os.path.isfile(runner_python(rid)) else sys.executable
        self.bin = os.path.dirname(self.py)
        self.work = os.path.join(d, '.work')
        os.makedirs(self.work, exist_ok=True)
        self.seed = int(ask.get('seed') or 1)
        self.detail = ask.get('detail', 'high') if ask.get('detail') in DETAIL else 'high'
        self.res, self.steps = DETAIL[self.detail]
        self.tex = textures or ask.get('textures', 'pbr')
        self.tsize = TEXSIZE.get(str(ask.get('textureSize', '2k')).lower(), 2048)
        self.vram = vram_gb()
        self.photo = os.path.join(d, 'photo.png')
        self.photos = [os.path.join(d, x) for x in ask.get('photos') or [] if os.path.isfile(os.path.join(d, x)) and '/' not in x] or ([self.photo] if os.path.isfile(self.photo) else [])
        self.words = (ask.get('words') or '').strip()
        self.out = os.path.join(d, out)
        self.coarse = os.path.join(d, 'coarse.glb') if out != 'coarse.glb' and os.path.isfile(os.path.join(d, 'coarse.glb')) else ''
        self.timing = {}
        self.prefix = 'first shape: ' if out == 'coarse.glb' else ''

    def stage(self, s, pct):
        set_progress(self.d, {'stage': self.prefix + s, 'progress': pct, 'timing': self.timing})

    def snapshot(self, repo):
        return snapshot(repo)

    def links(self, mapping, folder):
        """A folder of links to Hearth's checked files, laid out as the model's own code looks for them."""
        base = folder if os.path.isabs(folder) else os.path.join(self.work, folder)
        for k, v in mapping.items():
            dest = os.path.join(base, *k.split('/'))
            os.makedirs(os.path.dirname(dest), exist_ok=True)
            if os.path.islink(dest):
                os.unlink(dest)
            if not os.path.exists(dest):
                os.symlink(v, dest)
        return base

    def cli(self, argv, cwd=None, env=None, timeout=12 * 3600):
        """The model's own command line (its README's), in this runtime; its output into the model's log."""
        sys.stdout.flush()
        e = dict(os.environ)
        e.update(env or {})
        try:
            p = subprocess.run(argv, cwd=cwd or self.src, env=e, stdin=subprocess.DEVNULL, timeout=timeout)
        except (OSError, subprocess.SubprocessError) as x:
            raise Fail('%s couldn\'t run: %s' % (os.path.basename(argv[1] if len(argv) > 1 else argv[0]), x))
        if p.returncode != 0:
            raise Fail('%s stopped (%d)' % (self.m['name'], p.returncode))

    def cutout(self, remover=None):
        """The photo with its background taken out (kept as photo-cut.png): kept as it is when it already has its own
        see-through background, else the model's own remover, else rembg."""
        from PIL import Image
        img = Image.open(self.photo).convert('RGBA')
        if img.getextrema()[3][0] == 255:
            if remover is not None:
                img = remover(img).convert('RGBA')
            else:
                import rembg
                img = rembg.remove(img.convert('RGB'), session=rembg.new_session()).convert('RGBA')
        img.save(os.path.join(self.d, 'photo-cut.png'))
        cover = figure_cover(img)
        if cover < MIN_COVER:
            # a small figure in a big frame becomes a coin, a screenshot becomes a slab (Dec 21)
            raise Fail('The thing to make only fills %d%% of the picture (it needs at least %d%%): crop the photo close '
                       'around it, or make it again from words for a new picture' % (round(cover * 100), round(MIN_COVER * 100)))
        return img


def load_runners():
    """forge_runners.py, next to this file (written by the app with it)."""
    import importlib.util
    spec = importlib.util.spec_from_file_location('forge_runners', os.path.join(HERE, 'forge_runners.py'))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def job_run(d, as_model=None, out='model.glb', textures=None):
    if out not in ('model.glb', 'coarse.glb'):
        raise Fail('bad output name')
    ask = read_json(os.path.join(d, 'ask.json'), {})
    cat = catalog()
    m = model_of(as_model or ask['model'], cat)
    ctx = Ctx(d, m, cat, ask, out=out, textures=textures)
    timing = ctx.timing
    stage = ctx.stage
    t = time.time()
    if m['runner'] not in ('hunyuan3d2', 'triposr', 'sf3d'):
        res = load_runners().make(ctx)
        timing['shape'] = int(time.time() - t)
        if out == 'model.glb':
            write_json(os.path.join(d, 'result.json'), res)
        stage('done', 100)
        return res
    import torch
    from PIL import Image
    seed = ctx.seed
    torch.manual_seed(seed)
    vram = torch.cuda.get_device_properties(0).total_memory / 1e9 if torch.cuda.is_available() else 0
    photo = Image.open(ctx.photo)
    res, steps = ctx.res, ctx.steps
    tex = ctx.tex
    tsize = ctx.tsize
    out = ctx.out
    if m['runner'] == 'hunyuan3d2':
        from hy3dgen.rembg import BackgroundRemover
        from hy3dgen.shapegen import Hunyuan3DDiTFlowMatchingPipeline, FloaterRemover, DegenerateFaceRemover
        run = m.get('run') or {}
        stage('taking out the background', 4)
        img = photo.convert('RGBA')
        img = BackgroundRemover()(img.convert('RGB')) if img.getextrema()[3][0] == 255 else img
        img.save(os.path.join(d, 'photo-cut.png'))
        stage('making the shape', 10)
        mesh, how = hy3d2_shape(torch, Hunyuan3DDiTFlowMatchingPipeline, run, img, int(run.get('steps') or steps), res, seed)
        if how != 'card':
            timing['note'] = {'shared': 'Made with the card and the PC\'s memory together (the card was short of free memory)',
                              'cpu': 'Made on the processor (the card had no room): slower'}[how]
        mesh = DegenerateFaceRemover()(FloaterRemover()(mesh))
        torch.cuda.empty_cache()
        timing['shape'] = int(time.time() - t)
        if tex != 'none':
            t = time.time()
            stage('painting its textures', 55)
            prog = texture_progress(d, 55, 97, timing, ctx.prefix)
            try:
                mesh = paint_mesh(mesh, img, tsize, vram, run.get('paint', 'hunyuan3d-paint-v2-0'), progress=prog)
                timing['textures'] = int(time.time() - t)
            except Exception as e:  # noqa: BLE001 - the shape is kept, and why it has no textures is said
                timing['texturesFailed'] = ('Its textures couldn\'t be painted (%s): the shape is kept' % e)[:300]
            if prog:
                prog.begin('write')
        mesh.export(out)
        if tex != 'none' and prog:
            timing['textureSteps'] = prog.finish()
            timing['textures'] = int(time.time() - t)
    elif m['runner'] == 'triposr':
        import numpy as np
        import rembg
        from tsr.system import TSR
        from tsr.utils import remove_background, resize_foreground
        stage('taking out the background', 5)
        img = resize_foreground(remove_background(photo, rembg.new_session()), 0.85)
        img.save(os.path.join(d, 'photo-cut.png'))
        a = np.array(img).astype(np.float32) / 255.0
        a = a[:, :, :3] * a[:, :, 3:4] + (1 - a[:, :, 3:4]) * 0.5
        img = Image.fromarray((a * 255.0).astype(np.uint8))
        stage('making the shape', 20)
        dev = 'cuda:0' if torch.cuda.is_available() else 'cpu'
        mdl = TSR.from_pretrained(snapshot('stabilityai/TripoSR'), config_name='config.yaml', weight_name='model.ckpt')
        mdl.renderer.set_chunk_size(8192)
        mdl.to(dev)
        with torch.no_grad():
            codes = mdl([img], device=dev)
        mesh = mdl.extract_mesh(codes, True, resolution=res)[0]
        timing['shape'] = int(time.time() - t)
        mesh.export(out)
    elif m['runner'] == 'sf3d':
        import rembg
        from sf3d.system import SF3D
        from sf3d.utils import remove_background, resize_foreground
        stage('taking out the background', 5)
        img = resize_foreground(remove_background(photo.convert('RGBA'), rembg.new_session()), 0.85)
        img.save(os.path.join(d, 'photo-cut.png'))
        stage('making the shape and its textures', 20)
        dev = 'cuda' if torch.cuda.is_available() else 'cpu'
        mdl = SF3D.from_pretrained(snapshot('stabilityai/stable-fast-3d'), config_name='config.yaml', weight_name='model.safetensors')
        mdl.to(dev)
        mdl.eval()
        with torch.no_grad():
            with torch.autocast(device_type=dev, dtype=torch.bfloat16) if dev == 'cuda' else _nothing():
                mesh, _ = mdl.run_image(img, bake_resolution=min(tsize, 2048), remesh='none', vertex_count=-1)
        timing['shape'] = int(time.time() - t)
        mesh.export(out, include_normals=True)
    res = {'mesh': True, 'splat': False, 'shapeOnly': tex == 'none', 'note': ''}
    if ctx.out.endswith('model.glb'):
        write_json(os.path.join(d, 'result.json'), res)
    stage('done', 100)
    return res


def hy3d2_shape(torch, Pipe, run, img, steps, res, seed):
    """Hunyuan3D 2's shape, loaded by the card's free memory (the owner's fix on the Nvidia PC, Nov 28): all on the card
    with 7.5 GB free or more; else "shared" (loaded on the processor in fp16, accelerate's cpu_offload_with_hook
    chaining conditioner → model → vae onto the card one at a time, the pipeline told it's on cuda, octree ≤ 256); else
    the processor in fp32. Out of the card's memory, it goes down the list. hy3dgen's own enable_model_cpu_offload() is
    broken (its pipeline has no .components). Returns the mesh and how it was made: card, shared or cpu."""
    import gc
    repo, sub = run.get('shapeRepo', 'tencent/Hunyuan3D-2'), run['shape']
    cuda = torch.cuda.is_available()
    free = torch.cuda.mem_get_info()[0] / 1e9 if cuda else 0.0
    tiers = (['card'] if free >= 7.5 else []) + (['shared'] if cuda else []) + ['cpu']
    last = None
    for how in tiers:
        pipe = None
        try:
            if how == 'card':
                pipe = Pipe.from_pretrained(repo, subfolder=sub, variant='fp16')
                octree = res
            elif how == 'shared':
                from accelerate import cpu_offload_with_hook
                pipe = Pipe.from_pretrained(repo, subfolder=sub, variant='fp16', device='cpu', dtype=torch.float16)
                hook = None
                for part in (pipe.conditioner, pipe.model, pipe.vae):
                    _, hook = cpu_offload_with_hook(part, 'cuda', prev_module_hook=hook)
                pipe.device = torch.device('cuda')
                octree = min(res, 256)
            else:
                pipe = Pipe.from_pretrained(repo, subfolder=sub, variant='fp16', device='cpu', dtype=torch.float32)
                octree = min(res, 256)
            if run.get('flashvdm') and how != 'cpu':
                pipe.enable_flashvdm()
            g = torch.Generator().manual_seed(seed)
            mesh = pipe(image=img, num_inference_steps=steps, octree_resolution=octree, guidance_scale=5.0, generator=g, output_type='trimesh')[0]
            return mesh, how
        except torch.cuda.OutOfMemoryError as e:
            last = e
            print('hearth-forge: out of the card\'s memory %s; trying the next way' % how, flush=True)
        finally:
            del pipe
            gc.collect()
            if cuda:
                torch.cuda.empty_cache()
    raise Fail('The graphics card ran out of memory every way (%s)' % str(last)[:120])


def trust_own_pipelines(cls):
    """Newer diffusers (0.36 on) won't load a pipeline's own code (`custom_pipeline=`) without trust_remote_code, so
    Hunyuan3D 2's painter, which loads its multiview pipeline from its own pinned source folder, stopped with "contains
    custom code ... which must be executed" and every model came out unpainted (the owner's Eris, Dec 19). That code is
    the maker's, installed by Forge at a pinned commit, so it's trusted here; a pipeline from anywhere else isn't."""
    if getattr(cls.from_pretrained, '_hearth_trusts', False):
        return
    plain = cls.from_pretrained.__func__

    def from_pretrained(klass, *args, **kw):
        custom = kw.get('custom_pipeline')
        if custom and os.path.isdir(str(custom)) and os.path.realpath(str(custom)).startswith(os.path.realpath(RUNTIMES) + os.sep):
            kw.setdefault('trust_remote_code', True)
        return plain(klass, *args, **kw)

    from_pretrained._hearth_trusts = True
    cls.from_pretrained = classmethod(from_pretrained)


def onto_card(pipe):
    """With model offload on, Hunyuan3D 2's multiview painter builds its prompt from its network's stored embeddings,
    which sit in memory while that network waits its turn, and its denoise step then mixed them with the card's
    tensors ("Expected all tensors to be on the same device", the owner's Eris in armour, Dec 19). Every tensor
    handed to denoise is moved to the device the pipeline runs on first."""
    if getattr(pipe, '_hearth_onto_card', False):
        return
    plain = pipe.denoise

    def denoise(*args, **kw):
        dev = pipe._execution_device
        kw = {k: (v.to(dev) if hasattr(v, 'to') and hasattr(v, 'device') else v) for k, v in kw.items()}
        return plain(*args, **kw)

    pipe.denoise = denoise
    pipe._hearth_onto_card = True


def load_texture():
    """forge_texture.py, next to this file (written by the app with it): the texture step on every core; None if it
    isn't there (an older app's helper), and the painter runs as it always did."""
    try:
        if HERE not in sys.path:
            sys.path.insert(0, HERE)
        import forge_texture
        return forge_texture
    except Exception as e:  # noqa: BLE001 - red flag 22: painting still works without it
        print('hearth-forge: the texture step runs on one core (%s)' % e, flush=True)
        return None


def texture_progress(d, start, end, timing=None, prefix=''):
    """The texture stage's sub-steps in the job's progress.json (forge_texture.Progress), or None without it."""
    ft = load_texture()
    return ft.Progress(d, start, end, timing=timing, prefix=prefix) if ft else None


def paint_mesh(mesh, img, tsize, vram, sub='hunyuan3d-paint-v2-0', progress=None):
    """Hunyuan3D 2.0's painter (hy3dgen.texgen): the shape's textures from the photo; on a card under 20 GB its parts
    moved to memory while the others work (its own enable_model_cpu_offload). Its unwrap runs on every core (less two)
    with the full mesh kept, its gap fill in tiles, and each sub-step is timed into progress.json (forge_texture.py;
    the owner, Dec 20: 589 s of textures on one core of 28)."""
    try:
        import diffusers
        trust_own_pipelines(diffusers.DiffusionPipeline)
    except ImportError:
        pass
    from hy3dgen.texgen import Hunyuan3DPaintPipeline
    paint = Hunyuan3DPaintPipeline.from_pretrained('tencent/Hunyuan3D-2', subfolder=sub)
    if tsize != paint.config.texture_size:
        from hy3dgen.texgen.differentiable_renderer.mesh_render import MeshRender
        paint.config.texture_size = tsize
        paint.render = MeshRender(default_resolution=paint.config.render_size, texture_size=tsize)
    if vram < 20:
        paint.enable_model_cpu_offload()
        onto_card(paint.models['multiview_model'].pipeline)
    ft = load_texture()
    if ft:
        info = ft.instrument(paint, progress or ft.Progress(None), playing=game_running, log=lambda m: print(m, flush=True))
    try:
        out = paint(mesh, image=img)
        if ft and info:
            print('hearth-forge: unwrap %s' % json.dumps(info), flush=True)
        return out
    except Exception as e:  # noqa: BLE001 - only the card running out of memory is tried again
        import torch
        if not isinstance(e, torch.cuda.OutOfMemoryError):
            raise
        # A 12 GB card (the owner's RTX 5070) short of room with the whole models taking turns: one layer at a time
        # instead (diffusers' sequential offload: slower, a fraction of the card's memory), once.
        print('hearth-forge: out of the card\'s memory painting; once more a layer at a time', flush=True)
        import gc
        gc.collect()
        torch.cuda.empty_cache()
        for k in ('delight_model', 'multiview_model'):
            paint.models[k].pipeline.enable_sequential_cpu_offload()
        return paint(mesh, image=img)


def paint_run(d):
    """A shape-only model's shape painted by Hunyuan3D 2.0 (inside Hunyuan3D 2.0's own runtime): model.glb, from the
    cut-out photo (the background taken out by Hunyuan3D's own remover when the model didn't keep one)."""
    import torch
    import trimesh
    from PIL import Image
    ask = read_json(os.path.join(d, 'ask.json'), {})
    vram = torch.cuda.get_device_properties(0).total_memory / 1e9 if torch.cuda.is_available() else 0
    cut = os.path.join(d, 'photo-cut.png')
    if os.path.isfile(cut):
        img = Image.open(cut).convert('RGBA')
    else:
        from hy3dgen.rembg import BackgroundRemover
        img = Image.open(os.path.join(d, 'photo.png')).convert('RGBA')
        img = BackgroundRemover()(img.convert('RGB')) if img.getextrema()[3][0] == 255 else img
        img.save(cut)
    mesh = trimesh.load(os.path.join(d, 'model.glb'), force='mesh')
    prog = texture_progress(d, 60, 97, prefix='')
    if prog:
        prog.label = 'painting its textures (Hunyuan3D 2.0)'
    mesh = paint_mesh(mesh, img, TEXSIZE.get(str(ask.get('textureSize', '2k')).lower(), 2048), vram, progress=prog)
    if prog:
        prog.begin('write')
    mesh.export(os.path.join(d, 'model.glb'))
    if prog:
        write_json(os.path.join(d, 'texture-steps.json'), prog.finish())


class _nothing:
    def __enter__(self):
        return self

    def __exit__(self, *a):
        return False


def snapshot(repo):
    """The folder Hearth got this repo into (the commit refs/main names)."""
    base = os.path.join(HUB, 'models--' + repo.replace('/', '--'))
    try:
        with open(os.path.join(base, 'refs', 'main')) as f:
            return os.path.join(base, 'snapshots', f.read().strip())
    except OSError:
        raise Fail('%s isn\'t got yet' % repo)


# ------------------------------------------------------------------ a .glb read with Python alone: the preview

def glb_read(path):
    """(json, bin) of a binary glTF."""
    with open(path, 'rb') as f:
        data = f.read()
    if data[:4] != b'glTF':
        raise Fail('not a .glb')
    js, bn = None, b''
    off = 12
    while off + 8 <= len(data):
        ln, kind = struct.unpack_from('<II', data, off)
        chunk = data[off + 8: off + 8 + ln]
        if kind == 0x4E4F534A:
            js = json.loads(chunk.decode('utf-8'))
        elif kind == 0x004E4942:
            bn = chunk
        off += 8 + ln
    if js is None:
        raise Fail('a .glb without its JSON')
    return js, bn


CTYPES = {5120: 'b', 5121: 'B', 5122: 'h', 5123: 'H', 5125: 'I', 5126: 'f'}
NCOMP = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}


def accessor(js, bn, i):
    a = js['accessors'][i]
    bv = js['bufferViews'][a['bufferView']]
    n, c = a['count'], NCOMP[a['type']]
    fmt = CTYPES[a['componentType']]
    size = struct.calcsize(fmt)
    stride = bv.get('byteStride') or size * c
    base = bv.get('byteOffset', 0) + a.get('byteOffset', 0)
    out = []
    for k in range(n):
        vals = struct.unpack_from('<' + fmt * c, bn, base + k * stride)
        if a.get('normalized') and fmt in 'BH':
            vals = tuple(v / (255.0 if fmt == 'B' else 65535.0) for v in vals)
        out.append(vals)
    return out


def mat_mul(a, b):
    return [sum(a[r + 4 * k] * b[k + 4 * c] for k in range(4)) for c in range(4) for r in range(4)]


def node_matrix(n):
    if 'matrix' in n:
        return list(n['matrix'])
    t = n.get('translation', [0, 0, 0])
    q = n.get('rotation', [0, 0, 0, 1])
    s = n.get('scale', [1, 1, 1])
    x, y, z, w = q
    r = [1 - 2 * (y * y + z * z), 2 * (x * y + z * w), 2 * (x * z - y * w), 0,
         2 * (x * y - z * w), 1 - 2 * (x * x + z * z), 2 * (y * z + x * w), 0,
         2 * (x * z + y * w), 2 * (y * z - x * w), 1 - 2 * (x * x + y * y), 0, 0, 0, 0, 1]
    for c in range(3):
        for k in range(3):
            r[c * 4 + k] *= s[c]
    r[12], r[13], r[14] = t
    return r


def texture_image(js, bn, glb_dir, tex):
    """A texture as a PIL picture (when Pillow is here), or None."""
    try:
        from PIL import Image
        import io
    except ImportError:
        return None
    try:
        src = js['images'][js['textures'][tex['index']]['source']]
        if 'bufferView' in src:
            bv = js['bufferViews'][src['bufferView']]
            raw = bn[bv.get('byteOffset', 0): bv.get('byteOffset', 0) + bv['byteLength']]
            return Image.open(io.BytesIO(raw)).convert('RGBA')
        uri = src.get('uri', '')
        if uri.startswith('data:'):
            return Image.open(io.BytesIO(base64.b64decode(uri.split(',', 1)[1]))).convert('RGBA')
        return Image.open(os.path.join(glb_dir, uri)).convert('RGBA')
    except Exception:  # noqa: BLE001 - a texture that can't be read: the preview goes without it
        return None


def make_preview(d, max_faces=14000):
    """preview.json (at most 14 000 faces with their colours, for the app's own viewport), stats.json (faces, points,
    size, closed), and the materials' small pictures (map-colour.png, map-roughness.png, map-metal.png, map-bumps.png:
    the model's own maps; a model with only a colour map gets the other three worked out from it, said so in stats)."""
    js, bn = glb_read(os.path.join(d, 'model.glb'))
    verts, faces, cols = [], [], []
    maps = {}
    derived = False

    def walk(ni, m):
        n = js['nodes'][ni]
        m = mat_mul(m, node_matrix(n))
        if 'mesh' in n:
            for prim in js['meshes'][n['mesh']]['primitives']:
                if prim.get('mode', 4) != 4:
                    continue
                pos = accessor(js, bn, prim['attributes']['POSITION'])
                base = len(verts)
                for p in pos:
                    verts.append((m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12], m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13], m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14]))
                idx = [i[0] for i in accessor(js, bn, prim['indices'])] if 'indices' in prim else list(range(len(pos)))
                mat = js.get('materials', [{}])[prim['material']] if 'material' in prim else {}
                pbr = mat.get('pbrMetallicRoughness', {})
                factor = pbr.get('baseColorFactor', [0.8, 0.8, 0.8, 1])
                vc = accessor(js, bn, prim['attributes']['COLOR_0']) if 'COLOR_0' in prim['attributes'] else None
                uv = accessor(js, bn, prim['attributes']['TEXCOORD_0']) if 'TEXCOORD_0' in prim['attributes'] else None
                img = texture_image(js, bn, d, pbr['baseColorTexture']) if 'baseColorTexture' in pbr and uv else None
                for key, tex in (('colour', pbr.get('baseColorTexture')), ('roughness', pbr.get('metallicRoughnessTexture')), ('bumps', mat.get('normalTexture'))):
                    if tex and key not in maps:
                        im = texture_image(js, bn, d, tex)
                        if im is not None:
                            maps[key] = im
                for k in range(0, len(idx) - 2, 3):
                    a, b, c = idx[k], idx[k + 1], idx[k + 2]
                    faces.append((base + a, base + b, base + c))
                    if img is not None:
                        u = (uv[a][0] + uv[b][0] + uv[c][0]) / 3.0
                        v = (uv[a][1] + uv[b][1] + uv[c][1]) / 3.0
                        px = img.getpixel((min(img.width - 1, max(0, int(u % 1.0 * img.width))), min(img.height - 1, max(0, int(v % 1.0 * img.height)))))
                        cols.append((px[0] / 255.0 * factor[0], px[1] / 255.0 * factor[1], px[2] / 255.0 * factor[2]))
                    elif vc is not None:
                        cols.append(tuple(sum(vc[i][j] for i in (a, b, c)) / 3.0 for j in range(3)))
                    else:
                        cols.append(tuple(factor[:3]))
        for ch in n.get('children', []):
            walk(ch, m)
    ident = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]
    scene = js.get('scenes', [{'nodes': list(range(len(js.get('nodes', []))))}])[js.get('scene', 0)]
    for ni in scene.get('nodes', []):
        walk(ni, ident)
    if not faces:
        raise Fail('the model has no faces')
    # closed (every edge in exactly two faces): it prints as a solid
    edges = {}
    for f in faces:
        for e in ((f[0], f[1]), (f[1], f[2]), (f[2], f[0])):
            k = (min(e), max(e))
            edges[k] = edges.get(k, 0) + 1
    closed = all(v == 2 for v in edges.values())
    lo = [min(v[i] for v in verts) for i in range(3)]
    hi = [max(v[i] for v in verts) for i in range(3)]
    keep = faces if len(faces) <= max_faces else [faces[int(i * len(faces) / max_faces)] for i in range(max_faces)]
    kcol = cols if len(faces) <= max_faces else [cols[int(i * len(faces) / max_faces)] for i in range(max_faces)]
    used = sorted({i for f in keep for i in f})
    remap = {o: n for n, o in enumerate(used)}
    pv = [round(c, 5) for i in used for c in verts[i]]
    pf = [remap[i] for f in keep for i in f]
    pc = [int(max(0.0, min(1.0, c)) * 255) for col in kcol for c in col]
    pj = {'v': pv, 'f': pf, 'c': pc, 'up': 'y'}
    splat = splat_preview(d)
    if splat:
        pj['s'], pj['sc'] = splat
    write_json(os.path.join(d, 'preview.json'), pj)
    if 'colour' in maps:
        derived = 'roughness' not in maps
        maps.update(derive_maps(maps, derived_from='colour'))
    for k, im in maps.items():
        try:
            im.copy().resize((256, 256)).save(os.path.join(d, 'map-%s.png' % k))
        except Exception:  # noqa: BLE001
            pass
    write_json(os.path.join(d, 'stats.json'), {'faces': len(faces), 'points': len(verts), 'size': [hi[i] - lo[i] for i in range(3)], 'closed': closed,
                                               'maps': sorted(maps), 'mapsWorkedOut': derived, 'splat': bool(splat), 'splatPoints': len(splat[0]) // 3 if splat else 0,
                                               'meshFromSplat': read_json(os.path.join(d, 'result.json'), {}).get('meshFromSplat') is True})


def splat_preview(d, most=20000):
    """The splat's points for the viewport's Splat view (at most 20 000, its solid ones, the right way up), or None."""
    sp = os.path.join(d, 'splat.ply')
    if not os.path.isfile(sp):
        return None
    up = 'y'
    try:
        m = model_of(read_json(os.path.join(d, 'ask.json'), {}).get('model', ''))
        up = (m.get('run') or {}).get('up', 'y')
    except Fail:
        pass
    try:
        pts = [p for p in ply_points(sp, limit=most * 2) if p[6] > 0.3][:most]
    except (Fail, OSError, struct.error, ValueError):
        return None
    if not pts:
        return None
    s = [round(c, 4) for p in pts for c in turn_up(p[:3], up)]
    sc = [int(max(0.0, min(1.0, c)) * 255) for p in pts for c in p[3:6]]
    return s, sc


def derive_maps(maps, derived_from='colour'):
    """Roughness, metal and bumps from the model's own maps when it has them (glTF keeps roughness in green and metal
    in blue of one picture), else worked out from its colour: darker and less coloured reads as metal, the colour's
    fine detail as bumps."""
    from PIL import Image, ImageFilter, ImageOps, ImageChops
    out = {}
    col = maps[derived_from].convert('RGB').resize((256, 256))
    if 'roughness' in maps:
        r, g, b = maps['roughness'].convert('RGB').resize((256, 256)).split()
        out['roughness'] = Image.merge('RGB', (g, g, g))
        out['metal'] = Image.merge('RGB', (b, b, b))
    else:
        grey = ImageOps.grayscale(col)
        out['roughness'] = Image.merge('RGB', [ImageOps.invert(grey)] * 3)
        sat = col.convert('HSV').split()[1]
        metal = ImageOps.invert(ImageChops.lighter(sat, grey.point(lambda v: 255 - v)))
        out['metal'] = Image.merge('RGB', [metal] * 3)
    if 'bumps' not in maps:
        grey = ImageOps.grayscale(col).filter(ImageFilter.GaussianBlur(1))
        dx = grey.filter(ImageFilter.Kernel((3, 3), [-1, 0, 1, -2, 0, 2, -1, 0, 1], 1, 128))
        dy = grey.filter(ImageFilter.Kernel((3, 3), [-1, -2, -1, 0, 0, 0, 1, 2, 1], 1, 128))
        out['bumps'] = Image.merge('RGB', (dx, dy, Image.new('L', grey.size, 255)))
    return out


# ------------------------------------------------------------------ splats (.ply): read with Python alone, and a mesh made from one

PLY_TYPES = {'char': 'b', 'int8': 'b', 'uchar': 'B', 'uint8': 'B', 'short': 'h', 'int16': 'h', 'ushort': 'H', 'uint16': 'H',
             'int': 'i', 'int32': 'i', 'uint': 'I', 'uint32': 'I', 'float': 'f', 'float32': 'f', 'double': 'd', 'float64': 'd'}
SH_C0 = 0.28209479177387814


def ply_points(path, limit=0):
    """A splat's (or a point cloud's) points: [(x, y, z, r, g, b, opacity)], colours 0..1. Gaussian splats keep their
    colour as the SH DC term (f_dc_0..2) and opacity as a logit; plain point clouds as red, green, blue (0..255).
    Binary little-endian or ASCII; only the vertex element is read. limit: every n-th point so at most that many."""
    with open(path, 'rb') as f:
        if f.readline().strip() != b'ply':
            raise Fail('not a .ply')
        fmt, props, count, el = '', [], 0, None
        while True:
            line = f.readline()
            if not line:
                raise Fail('a .ply without its header end')
            w = line.decode('ascii', 'replace').split()
            if not w:
                continue
            if w[0] == 'format':
                fmt = w[1]
            elif w[0] == 'element':
                el = w[1]
                if el == 'vertex':
                    count = int(w[2])
            elif w[0] == 'property' and el == 'vertex':
                if w[1] == 'list':
                    raise Fail('a .ply whose points have lists')
                props.append((w[2], PLY_TYPES.get(w[1], 'f')))
            elif w[0] == 'end_header':
                break
        names = [n for n, _ in props]
        if not {'x', 'y', 'z'} <= set(names):
            raise Fail('a .ply without points')
        step = max(1, count // limit) if limit else 1
        rows = []
        if fmt == 'binary_little_endian':
            st = struct.Struct('<' + ''.join(c for _, c in props))
            data = f.read(st.size * count)
            for k in range(0, min(count, len(data) // st.size), step):
                rows.append(st.unpack_from(data, k * st.size))
        elif fmt == 'ascii':
            for k, line in enumerate(f.read().decode('ascii', 'replace').splitlines()[:count]):
                if k % step == 0 and line.strip():
                    rows.append(tuple(float(x) for x in line.split()[:len(props)]))
        else:
            raise Fail('a .ply Hearth Forge can\'t read (%s)' % fmt)
    ix = {n: i for i, n in enumerate(names)}
    out = []
    for r in rows:
        if 'f_dc_0' in ix:
            col = tuple(min(1.0, max(0.0, 0.5 + SH_C0 * r[ix['f_dc_%d' % i]])) for i in range(3))
        elif 'red' in ix:
            col = tuple(r[ix[c]] / (255.0 if r[ix[c]] > 1.0 or props[ix[c]][1] in 'BbHh' else 1.0) for c in ('red', 'green', 'blue'))
        else:
            col = (0.8, 0.8, 0.8)
        op = 1.0 / (1.0 + math.exp(-max(-30.0, min(30.0, r[ix['opacity']])))) if 'opacity' in ix else 1.0
        out.append((r[ix['x']], r[ix['y']], r[ix['z']], col[0], col[1], col[2], op))
    return out


def turn_up(p, up):
    """Y up, as Forge shows and exports: a splat made in a camera's own frame (y down, looking along +z) is turned
    the right way up ("up": "-y")."""
    return (p[0], -p[1], -p[2]) if up == '-y' else (p[0], p[1], p[2])


SPLAT_GRID = {'draft': 64, 'good': 96, 'high': 128, 'highest': 160}


def splat_to_mesh(ply, glb, up='y', detail='high'):
    """A closed mesh with the splat's colours, so a splat can be sent to Godot, O3DE, Hearth CAD and saved like any
    model (the splat itself is kept beside it as splat.ply). The splat's solid points (opacity over 0.3, the farthest
    1 % on each side left out) are put in a grid, its pinholes closed (filled where 5 of a cell's 6 neighbours are
    full), and every face between a full and an empty cell becomes two triangles; the corners are then smoothed twice
    so it isn't blocky. Python alone: it runs in the service."""
    pts = [p for p in ply_points(ply, limit=600000) if p[6] > 0.3] or ply_points(ply, limit=600000)
    if len(pts) < 8:
        raise Fail('the splat has too few points to make a mesh')
    pts = [turn_up(p[:3], up) + p[3:6] for p in pts]
    lo, hi = [], []
    for i in range(3):
        v = sorted(p[i] for p in pts)
        lo.append(v[int(len(v) * 0.01)])
        hi.append(v[min(len(v) - 1, int(len(v) * 0.99))])
    span = max(hi[i] - lo[i] for i in range(3)) or 1.0
    # a cell for about every three points of its surface, at most Detail's grid: fine enough, without holes
    n = max(16, min(SPLAT_GRID.get(detail, 128), int(math.sqrt(len(pts) / 3.0))))
    cell = span / n
    dims = [max(1, int(math.ceil((hi[i] - lo[i]) / cell)) + 1) for i in range(3)]
    full, col = {}, {}
    for p in pts:
        k = tuple(int((p[i] - lo[i]) / cell) for i in range(3))
        if all(0 <= k[i] < dims[i] for i in range(3)):
            full[k] = full.get(k, 0) + 1
            c = col.setdefault(k, [0.0, 0.0, 0.0])
            c[0] += p[3]
            c[1] += p[4]
            c[2] += p[5]
    occ = set(full)
    nb = ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))
    holes = {(k[0] + a, k[1] + b, k[2] + c) for k in occ for a, b, c in nb} - occ
    for h in holes:
        if sum((h[0] + a, h[1] + b, h[2] + c) in occ for a, b, c in nb) >= 5:
            occ.add(h)
    verts, vcol, index, faces = [], [], {}, []

    def corner(c, k):
        if c not in index:
            index[c] = len(verts)
            verts.append([lo[0] + c[0] * cell, lo[1] + c[1] * cell, lo[2] + c[2] * cell])
            s = col.get(k)
            w = full.get(k, 0)
            vcol.append([s[0] / w, s[1] / w, s[2] / w] if s and w else [0.6, 0.6, 0.6])
        return index[c]
    # the four corners of each side of a cell, wound to face out
    sides = {(1, 0, 0): ((1, 0, 0), (1, 1, 0), (1, 1, 1), (1, 0, 1)), (-1, 0, 0): ((0, 0, 0), (0, 0, 1), (0, 1, 1), (0, 1, 0)),
             (0, 1, 0): ((0, 1, 0), (0, 1, 1), (1, 1, 1), (1, 1, 0)), (0, -1, 0): ((0, 0, 0), (1, 0, 0), (1, 0, 1), (0, 0, 1)),
             (0, 0, 1): ((0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)), (0, 0, -1): ((0, 0, 0), (0, 1, 0), (1, 1, 0), (1, 0, 0))}
    for k in sorted(occ):
        for d3, cs in sides.items():
            if (k[0] + d3[0], k[1] + d3[1], k[2] + d3[2]) in occ:
                continue
            q = [corner((k[0] + c[0], k[1] + c[1], k[2] + c[2]), k) for c in cs]
            faces.append((q[0], q[1], q[2]))
            faces.append((q[0], q[2], q[3]))
    if not faces:
        raise Fail('the splat made no surface')
    near = [set() for _ in verts]
    for a, b, c in faces:
        near[a].update((b, c))
        near[b].update((a, c))
        near[c].update((a, b))
    for _ in range(2):
        verts = [[sum(verts[j][i] for j in nb2) / len(nb2) * 0.5 + v[i] * 0.5 for i in range(3)] if nb2 else v for v, nb2 in zip(verts, near)]
    glb_write(glb, verts, faces, vcol)
    return len(faces)


def glb_write(path, verts, faces, cols=None):
    """A binary glTF of one mesh (points, their colours, its triangles), written with Python alone."""
    pos = b''.join(struct.pack('<3f', *v) for v in verts)
    colb = b''.join(struct.pack('<3f', *c) for c in cols) if cols else b''
    idx = b''.join(struct.pack('<3I', *f) for f in faces)
    lo = [min(v[i] for v in verts) for i in range(3)]
    hi = [max(v[i] for v in verts) for i in range(3)]
    views = [{'buffer': 0, 'byteOffset': 0, 'byteLength': len(pos)}]
    accs = [{'bufferView': 0, 'componentType': 5126, 'count': len(verts), 'type': 'VEC3', 'min': lo, 'max': hi}]
    attrs = {'POSITION': 0}
    off = len(pos)
    if colb:
        views.append({'buffer': 0, 'byteOffset': off, 'byteLength': len(colb)})
        accs.append({'bufferView': 1, 'componentType': 5126, 'count': len(cols), 'type': 'VEC3'})
        attrs['COLOR_0'] = 1
        off += len(colb)
    views.append({'buffer': 0, 'byteOffset': off, 'byteLength': len(idx)})
    accs.append({'bufferView': len(views) - 1, 'componentType': 5125, 'count': len(faces) * 3, 'type': 'SCALAR'})
    binb = pos + colb + idx
    js = {'asset': {'version': '2.0', 'generator': 'Hearth Forge'}, 'scene': 0, 'scenes': [{'nodes': [0]}], 'nodes': [{'mesh': 0}],
          'meshes': [{'primitives': [{'attributes': attrs, 'indices': len(accs) - 1, 'material': 0}]}],
          'materials': [{'pbrMetallicRoughness': {'baseColorFactor': [1, 1, 1, 1], 'metallicFactor': 0.0, 'roughnessFactor': 0.9}}],
          'buffers': [{'byteLength': len(binb)}], 'bufferViews': views, 'accessors': accs}
    j = json.dumps(js).encode()
    j += b' ' * ((4 - len(j) % 4) % 4)
    binb += b'\0' * ((4 - len(binb) % 4) % 4)
    tmp = path + '.part'
    with open(tmp, 'wb') as f:
        f.write(struct.pack('<III', 0x46546C67, 2, 28 + len(j) + len(binb)) + struct.pack('<II', len(j), 0x4E4F534A) + j + struct.pack('<II', len(binb), 0x004E4942) + binb)
    os.replace(tmp, path)


# ------------------------------------------------------------------ exports (through Blender)

BLENDER_SCRIPT = r'''
import bpy, bmesh, sys, json, math
a = json.loads(sys.argv[sys.argv.index("--") + 1])
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=a["src"])
objs = [o for o in bpy.context.scene.objects if o.type == "MESH"]
bpy.ops.object.select_all(action="DESELECT")
for o in objs:
    o.select_set(True)
bpy.context.view_layer.objects.active = objs[0]
if len(objs) > 1:
    bpy.ops.object.join()
o = bpy.context.view_layer.objects.active
bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
h = max(o.dimensions) or 1.0
if a.get("height"):
    s = a["height"] / (o.dimensions.z or h)
    o.scale = (s, s, s)
    bpy.ops.object.transform_apply(scale=True)
def mod(kind, **kw):
    m = o.modifiers.new(kind.lower(), kind)
    for k, v in kw.items():
        setattr(m, k, v)
    bpy.ops.object.modifier_apply(modifier=m.name)
if a.get("solid"):
    mod("REMESH", mode="VOXEL", voxel_size=max(o.dimensions) / 300.0)
if a.get("flat"):
    bm = bmesh.new(); bm.from_mesh(o.data)
    zmin = min(v.co.z for v in bm.verts); cut = zmin + (max(v.co.z for v in bm.verts) - zmin) * 0.01
    r = bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(0, 0, cut), plane_no=(0, 0, 1), clear_inner=True)
    edges = [e for e in r["geom_cut"] if isinstance(e, bmesh.types.BMEdge)]
    if edges:
        bmesh.ops.holes_fill(bm, edges=edges)
    bm.to_mesh(o.data); bm.free()
if a.get("hollow"):
    mod("SOLIDIFY", thickness=a["hollow"] / 1000.0 * (1.0 if a.get("height") else h / 0.3), offset=-1.0, use_even_offset=True)
if a.get("faces") and len(o.data.polygons) > a["faces"]:
    mod("DECIMATE", ratio=max(0.001, a["faces"] / len(o.data.polygons)))
if a.get("texture"):
    for img in bpy.data.images:
        if img.size[0] > a["texture"]:
            img.scale(a["texture"], a["texture"])
            img.pack()
f, out = a["format"], a["out"]
if f == "glb":
    bpy.ops.export_scene.gltf(filepath=out, export_format="GLB")
elif f == "obj":
    bpy.ops.wm.obj_export(filepath=out, path_mode="COPY")
elif f == "fbx":
    bpy.ops.export_scene.fbx(filepath=out, path_mode="COPY", embed_textures=True)
elif f == "stl":
    try:
        bpy.ops.wm.stl_export(filepath=out, global_scale=1000.0 if a.get("height") else 1.0)
    except AttributeError:
        bpy.ops.export_mesh.stl(filepath=out, global_scale=1000.0 if a.get("height") else 1.0)
elif f == "usdz":
    bpy.ops.wm.usd_export(filepath=out)
elif f == "blend":
    bpy.ops.wm.save_as_mainfile(filepath=out)
'''

FORMATS = ('glb', 'obj', 'fbx', 'stl', 'usdz', 'blend')


def blender():
    b = shutil.which('blender')
    if b:
        return [b]
    if shutil.which('flatpak') and cmd(['flatpak', 'info', 'org.blender.Blender'], 20)[0] == 0:
        return ['flatpak', 'run', '--filesystem=home', 'org.blender.Blender']
    return []


def anime_finish(d, out='', faces=60000, colours=20, ink=2):
    """The Anime finish (forge_anime.py): the painted model turned into flat anime colours with drawn ink lines and a
    lighter mesh, saved next to it as model-anime.glb. It runs in a runtime that already has OpenCV and trimesh (the
    Hunyuan3D ones do); meshoptimizer is added to it once, and without it the model just keeps its triangles."""
    src = os.path.join(d, 'model.glb')
    if not os.path.isfile(src):
        raise Fail('This model has no painted .glb yet: make it with textures first')
    out = out or os.path.join(d, 'model-anime.glb')
    tool = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'forge_anime.py')
    py = None
    for name in sorted(os.listdir(RUNTIMES)) if os.path.isdir(RUNTIMES) else []:
        cand = os.path.join(RUNTIMES, name, 'venv', 'bin', 'python')
        if os.path.isfile(cand) and subprocess.run([cand, '-c', 'import cv2, trimesh'], capture_output=True).returncode == 0:
            py = cand
            break
    if not py:
        raise Fail('The Anime finish needs a model runtime with OpenCV (Hunyuan3D has one): get Hunyuan3D in Models first')
    if subprocess.run([py, '-c', 'import meshoptimizer'], capture_output=True).returncode != 0:
        subprocess.run([py, '-m', 'pip', 'install', '--quiet', 'meshoptimizer==0.2.30a0'], capture_output=True, timeout=600)
    tmp = out + '.part.glb'
    r = subprocess.run([py, '-I', tool, src, tmp, '--faces', str(int(faces)), '--colours', str(int(colours)), '--ink', str(int(ink))],
                       capture_output=True, text=True, timeout=1800)
    if r.returncode != 0 or not os.path.isfile(tmp):
        raise Fail('The Anime finish stopped: %s' % ((r.stderr or r.stdout).strip().splitlines() or ['no reason given'])[-1][:200])
    os.replace(tmp, out)
    info = {}
    try:
        info = json.loads(r.stdout.strip().splitlines()[-1])
    except (ValueError, IndexError):
        pass
    return {'file': out, **info}


def export(d, fmt, out, faces=0, texture=0, solid=False, flat=False, hollow=0.0, height=0.0):
    if fmt not in FORMATS:
        raise Fail('Hearth Forge saves .glb .obj .fbx .stl .usdz')
    src = os.path.join(d, 'model.glb')
    if not os.path.isfile(src):
        raise Fail('It isn\'t made yet')
    simple = fmt == 'glb' and not (faces or texture or solid or flat or hollow or height)
    if simple:
        os.makedirs(os.path.dirname(out), exist_ok=True)
        shutil.copyfile(src, out)
        return out
    b = blender()
    if not b:
        raise Fail('Saving as .%s (and fewer faces, smaller textures, printing) needs Blender: Hearth 3D gets it for you' % fmt)
    os.makedirs(os.path.dirname(out), exist_ok=True)
    args = json.dumps({'src': src, 'format': fmt, 'out': out, 'faces': int(faces), 'texture': int(texture), 'solid': bool(solid), 'flat': bool(flat), 'hollow': float(hollow), 'height': float(height)})
    with tempfile.NamedTemporaryFile('w', suffix='.py', delete=False) as f:
        f.write(BLENDER_SCRIPT)
        script = f.name
    try:
        code, log = cmd(b + ['-b', '--factory-startup', '--python', script, '--', args], 1800)
    finally:
        os.unlink(script)
    if code != 0 or not os.path.isfile(out):
        raise Fail('Blender couldn\'t save it: ' + (log.strip().splitlines() or ['no reason'])[-1][:300])
    return out


# ------------------------------------------------------------------ Tripo3D online (your own key)

def tripo_call(method, path, key, body=None, ctype='application/json'):
    data = None
    if body is not None:
        data = body if isinstance(body, bytes) else json.dumps(body).encode()
    req = urllib.request.Request(TRIPO + path, data=data, method=method, headers={'Authorization': 'Bearer ' + key, 'Content-Type': ctype, 'User-Agent': 'Hearth-Forge'})
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            v = json.load(r)
    except urllib.error.HTTPError as e:
        try:
            msg = json.load(e).get('message', '')
        except Exception:  # noqa: BLE001
            msg = ''
        raise Fail('Tripo3D said %s%s' % (e.code, ': ' + msg if msg else ''))
    except (urllib.error.URLError, OSError, ValueError) as e:
        raise Fail('Tripo3D can\'t be reached: %s' % e)
    if v.get('code') not in (0, None):
        raise Fail('Tripo3D said: %s' % (v.get('message') or v.get('code')))
    return v.get('data') or {}


def tripo_key():
    k = secret('tripo3d')
    if not k:
        raise Fail('No Tripo3D key yet: add yours in Hearth Forge (it goes into the system\'s password store)')
    return k


def tripo_balance():
    data = tripo_call('GET', '/user/balance', tripo_key())
    return {'balance': data.get('balance'), 'frozen': data.get('frozen')}


def tripo_make(d):
    """A model made by Tripo3D with your key: never asked twice (its task id is kept in the folder and picked up again),
    then downloaded into the folder like any other."""
    key = tripo_key()
    ask = read_json(os.path.join(d, 'ask.json'), {})
    task = read_json(os.path.join(d, 'tripo.json'), {})
    tid = task.get('task')
    if not tid:
        tex = ask.get('textures', 'pbr')
        body = {'texture': tex != 'none', 'pbr': tex == 'pbr', 'model_version': 'v2.5-20250123'}
        if ask.get('seed'):
            body['model_seed'] = int(ask['seed'])
        if os.path.isfile(os.path.join(d, 'photo.png')) and ask.get('mode') != 'words':
            with open(os.path.join(d, 'photo.png'), 'rb') as f:
                img = f.read()
            b = '----hearthforge%d' % int(time.time())
            mp = ('--%s\r\nContent-Disposition: form-data; name="file"; filename="photo.png"\r\nContent-Type: image/png\r\n\r\n' % b).encode() + img + ('\r\n--%s--\r\n' % b).encode()
            tok = tripo_call('POST', '/upload', key, mp, 'multipart/form-data; boundary=' + b).get('image_token')
            body.update({'type': 'image_to_model', 'file': {'type': 'png', 'file_token': tok}})
        else:
            body.update({'type': 'text_to_model', 'prompt': ask.get('words', '')[:1000]})
        tid = tripo_call('POST', '/task', key, body).get('task_id')
        if not tid:
            raise Fail('Tripo3D didn\'t start it')
        write_json(os.path.join(d, 'tripo.json'), {'task': tid, 'at': int(time.time())})
    t0 = time.time()
    while time.time() - t0 < 1800:
        data = tripo_call('GET', '/task/' + tid, key)
        st = data.get('status')
        set_progress(d, {'stage': 'Tripo3D: %s' % st, 'progress': data.get('progress') or 0})
        if st == 'success':
            o = data.get('output') or {}
            url = o.get('pbr_model') or o.get('model') or o.get('base_model')
            if not url or not url.startswith('https://'):
                raise Fail('Tripo3D gave no model')
            with urllib.request.urlopen(urllib.request.Request(url, headers={'User-Agent': 'Hearth-Forge'}), timeout=300) as r, open(os.path.join(d, 'model.glb'), 'wb') as f:
                shutil.copyfileobj(r, f)
            make_preview(d)
            write_json(os.path.join(d, 'done.json'), {'ok': True, 'at': int(time.time()), 'secs': int(time.time() - t0), 'model': 'Tripo3D', 'credits': data.get('consumed_credit')})
            try:
                os.unlink(os.path.join(d, 'progress.json'))
            except OSError:
                pass
            return
        if st in ('failed', 'cancelled', 'banned', 'expired', 'unknown'):
            raise Fail('Tripo3D: %s' % st)
        time.sleep(5)
    raise Fail('Tripo3D is taking too long: it carries on, and Hearth picks it up next time')


# ------------------------------------------------------------------ the service

def gpu():
    code, out = cmd(['nvidia-smi', '--query-gpu=name,memory.total,memory.used', '--format=csv,noheader,nounits'], 10)
    if code != 0 or not out.strip():
        return {}
    parts = [x.strip() for x in out.strip().splitlines()[0].split(',')]
    try:
        return {'name': parts[0], 'vramTotal': float(parts[1]) * 1048576, 'vramUsed': float(parts[2]) * 1048576}
    except (IndexError, ValueError):
        return {'name': parts[0]}


_gpu_cache = {'at': 0, 'v': {}}


def status():
    if time.time() - _gpu_cache['at'] > 30:
        _gpu_cache['v'] = gpu()
        _gpu_cache['at'] = time.time()
    cat = catalog()
    lk = lock()
    q = queue()
    running = None
    if q:
        d0, k0 = job_dir(q[0])
        pr = read_json(os.path.join(d0, 'progress.json' if k0 == 'make' else 'progress-%s.json' % k0), {})
        # waiting while you play is waiting, not being made
        if pr and pr.get('stage') != 'waiting while you play':
            running = {'id': q[0], 'stage': pr.get('stage', 'starting'), 'progress': pr.get('progress', 0), 'timing': pr.get('timing', {})}
            if isinstance(pr.get('sub'), dict):
                running['sub'] = pr['sub']  # the texture step's part: its name, done of total, seconds left
            if isinstance(pr.get('pipeline'), dict):
                # a monster: each step's state, the whole job's percent and about how long is left
                running['pipeline'] = pr['pipeline']
                running['stepProgress'] = running['progress']
                running['progress'], running['left'] = pipeline_overall(pr['pipeline'], pr.get('progress', 0))
    with _jobs_lock:
        getting = dict(JOBS)
    models = {}
    for m in cat['models']:
        models[m['id']] = {'installed': installed(m, lk), 'bytes': (lk.get(m['id']) or {}).get('bytes', 0),
                           'runner': bool(m.get('runner')) and all(runner_ready(x, cat) for x in [m['runner']] + list(m.get('alsoRunners') or [])),
                           'getting': getting.get(m['id'])}
    def qtitle(x):
        d1, k1 = job_dir(x)
        t = read_json(os.path.join(d1, 'ask.json'), {}).get('title', x)
        return t if k1 == 'make' else '%s · %s' % (t, 'rigging' if k1 == 'rig' else 'a move')
    # host: the PC's own name, shown in Hearth Forge's top bar (the Liquid Glass boards: "chris-hearth.hearth · RTX 5070")
    def qmonster(x):
        d1, k1 = job_dir(x)
        return k1 == 'make' and read_json(os.path.join(d1, 'ask.json'), {}).get('pipeline') == 'monster'
    return {'protocol': 1, 'host': os.uname().nodename, 'gpu': _gpu_cache['v'], 'queue': [{'id': x, 'title': qtitle(x), 'monster': qmonster(x)} for x in q],
            'running': running, 'models': models, 'playing': game_running(), 'buildTools': build_tools_state(), 'kept': {'used': folder_bytes(MODELS), 'free': free_gb(MODELS) * 1e9, 'dir': MODELS}}


def start_get(mid):
    with _jobs_lock:
        j = JOBS.get(mid)
        if j and j.get('busy'):
            return
        JOBS[mid] = {'busy': True, 'step': 'starting', 'progress': 0, 'error': '', 'fix': {}}

    def go():
        try:
            get_model(mid)
            set_job(mid, busy=False, step='', progress=100)
        except Exception as e:  # noqa: BLE001
            set_job(mid, busy=False, error=str(e)[:300] or 'It stopped: %s' % type(e).__name__, fix=getattr(e, 'fix', {}) or {})
    threading.Thread(target=go, daemon=True, name='get-' + mid).start()


# ------------------------------------------------------------------ Rig it and Animate it (forge_rig.py)
#
# A made model's rig is a job of its own in the same queue ("<name>@rig"; a move from words or a video is
# "<name>@move-<slug>"), one at a time, waiting while you play. The rigger runs in its own program in its own runtime
# (UniRig's, Puppeteer's); what it made is put onto the model here (forge_rig.finish), and its walk-type moves made
# straight after (forge_rig.animate), so Animate it is ready when Rig it is done.

RIGGERS = ('unirig', 'puppeteer')


def rig_mod():
    import importlib.util
    spec = importlib.util.spec_from_file_location('forge_rig', os.path.join(HERE, 'forge_rig.py'))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def job_dir(name):
    """A queue entry's model folder and what it is: (dir, 'make' | 'rig' | 'move-<slug>')."""
    base, _, kind = name.partition('@')
    return os.path.join(FORGE, base), kind or 'make'


def job_progress(d, kind, stage, pct, **kw):
    if kind == 'make':
        return set_progress(d, dict({'stage': stage, 'progress': pct}, **kw))
    write_json(os.path.join(d, 'progress-%s.json' % kind), dict({'stage': stage, 'progress': pct}, **kw))


def queue_add(entry):
    state_set(lambda s: s.setdefault('queue', []).append(entry) if entry not in s.get('queue', []) else None)
    WAKE.set()


def rigger_ready(rid, cat, lk=None):
    m = model_of(rid, cat)
    return installed(m, lk) and runner_ready(m['runner'], cat)


def rig_with(d, ask, prog, moves=True):
    """The rigger (or both, the better kept) on model.glb, then the skin put onto the model (forge_rig.finish), then
    its walk-type moves when moves is on. prog(stage, percent). Returns finish's answer; raises Fail."""
    R = rig_mod()
    t0 = time.time()
    cat = catalog()
    want = ask.get('rigger', 'unirig')
    riggers = list(RIGGERS) if want == 'both' else [want]
    for rid in riggers:
        if rid not in RIGGERS:
            raise Fail('Hearth Forge rigs with UniRig or Puppeteer')
        m = model_of(rid, cat)
        if not installed(m):
            raise Fail('Get %s first (Rig it › Rig with)' % m['name'])
        if not runner_ready(m['runner'], cat):
            raise Fail('%s\'s own code isn\'t installed yet: press Get again' % m['name'])
    if not os.path.isfile(os.path.join(d, 'model.glb')):
        raise Fail('Its model isn\'t made yet')
    hints = R.hints_from_words(ask.get('says', ''))
    tried, best = [], None
    js, bn = R.G.glb_read(os.path.join(d, 'model.glb'))
    verts, tris, _ = R.model_points(js, bn)
    for k, rid in enumerate(riggers):
        m = model_of(rid, cat)
        base = 5 + 80 * k // len(riggers)
        prog('finding its skeleton (%s)' % m['name'], base)
        comfy_free()
        for f in ('rig-unirig.glb', 'rig-puppeteer.txt'):
            if f.startswith('rig-' + rid):
                try:
                    os.unlink(os.path.join(d, f))
                except OSError:
                    pass
        code = spawn(d, m['runner'], ['rig', d, '--with', rid], cat, log='rig-log.txt')
        if rid == 'unirig' and code == 0 and os.path.isfile(os.path.join(d, 'rig-unirig.glb')):
            rig, _, _ = R.rig_from_rigger(os.path.join(d, 'model.glb'), os.path.join(d, 'rig-unirig.glb'))
        elif rid == 'puppeteer' and code == 0 and os.path.isfile(os.path.join(d, 'rig-puppeteer.txt')):
            rig, _, _ = R.rig_from_txt(os.path.join(d, 'model.glb'), os.path.join(d, 'rig-puppeteer.txt'))
        else:
            try:
                with open(os.path.join(d, 'rig-log.txt'), errors='replace') as f:
                    oom = out_of_memory_words(f.read()[-4000:])
            except OSError:
                oom = None
            if len(riggers) > 1:
                tried.append({'rigger': m['name'], 'score': 0, 'why': (oom or log_tail(d, 'rig-log.txt'))[:200]})
                continue
            raise Fail(oom or ('%s stopped: %s' % (m['name'], log_tail(d, 'rig-log.txt'))))
        sc = R.score(rig, verts, hints)
        tried.append({'rigger': m['name'], 'score': sc})
        if best is None or sc > best[1]:
            best = (rig, sc, m['name'])
    if best is None:
        raise Fail('Neither rigger made a skeleton: ' + '; '.join('%s: %s' % (x['rigger'], x.get('why', '')) for x in tried))
    prog('putting the skin on the model', 88)
    out = R.finish(d, best[0], verts, tris, opts=ask, rigger=best[2], secs=int(time.time() - t0), tried=tried)
    if moves:
        prog('making its moves', 94)
        try:
            with _anim_lock:
                R.animate(d)
        except Exception as e:  # noqa: BLE001 - the rig is kept; Animate it says why
            write_json(os.path.join(d, 'moves-error.json'), {'error': str(e)[:300]})
    return out


def run_rig(d):
    """Rig it: the rigger (or both, the better kept) on model.glb, then the skin put onto the model, then its moves."""
    ask = read_json(os.path.join(d, 'rig-ask.json'), {})
    t0 = time.time()
    try:
        out = rig_with(d, ask, lambda s, p: job_progress(d, 'rig', s, p))
        write_json(os.path.join(d, 'rig-done.json'), {'ok': True, 'at': int(time.time()), 'secs': int(time.time() - t0), 'rigger': out['rigger']})
    except Exception as e:  # noqa: BLE001 - every reason is told to the person
        write_json(os.path.join(d, 'rig-done.json'), {'ok': False, 'at': int(time.time()), 'error': str(e)[:400]})
    for f in ('progress-rig.json',):
        try:
            os.unlink(os.path.join(d, f))
        except OSError:
            pass


# ------------------------------------------------------------------ monsters made by AI (the owner, Dec 21, 2026)
#
# "Why are the monsters like super low quality and look fake like toys", then "Yes do it for the monsters": a monster
# from Make › Monsters is one job in the queue ("pipeline": "monster", asked by POST /monsters with forge_gen's
# monster_asks), made start to end here so the app can be closed meanwhile: its concept picture (Hearth Imagine's
# picture model), its shape at full detail (Hunyuan3D 2.1, or TRELLIS.2 when picked in Forge › Settings), its PBR
# textures (Hunyuan3D 2.0's painter, the texture step on every core, no face reduction), its rig (UniRig, or
# Puppeteer) and its moves (forge_rig: Idle, Walk, Run, Attack, Hit, Die where its body has them). Each step's state
# is in progress.json's "pipeline"; the app brings the finished one into ~/Hearth/Forge/monsters (forge_gen adopt).

# (name, words, seconds it's expected to take on the owner's RTX 5070 12 GB until it's been timed there)
MONSTER_STEPS = (('picture', 'Concept picture', 40), ('shape', 'Shape', 180), ('textures', 'Textures (PBR)', 420), ('rig', 'Rig', 120), ('moves', 'Moves', 90))
# the part of a step's own percent its writer uses (the painter's sub-steps run from 60 to 97)
STEP_RANGE = {'textures': (60.0, 97.0)}


def gen_mod():
    import importlib.util
    spec = importlib.util.spec_from_file_location('forge_gen', os.path.join(HERE, 'forge_gen.py'))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def pipeline_overall(pl, pct):
    """A monster job's whole percent and the seconds about left, from its steps and the running step's own percent."""
    steps = (pl or {}).get('steps') or []
    total = float(sum(x.get('est', 60) for x in steps)) or 1.0
    done, left = 0.0, 0.0
    for x in steps:
        est = float(x.get('est', 60))
        if x.get('state') in ('done', 'skipped', 'failed'):
            done += est
        elif x.get('state') == 'running':
            lo, hi = STEP_RANGE.get(x['name'], (0.0, 100.0))
            frac = min(1.0, max(0.0, (float(pct or 0) - lo) / (hi - lo)))
            done += est * frac
            left += est * (1 - frac)
        else:
            left += est
    return round(100.0 * done / total, 1), int(left)


class MonsterSteps:
    """A monster job's steps in its progress.json ("pipeline": each step's name, words, state, seconds; the batch it's
    part of: Roll's six), kept there by set_progress whoever else writes the file."""

    def __init__(self, d, ask):
        self.d = d
        self.pl = {'steps': [{'name': n, 'label': w, 'state': 'waiting', 'est': e} for n, w, e in MONSTER_STEPS], 'now': '', 'batch': ask.get('batch') or {}}
        self.t = time.time()
        self.times = {}

    def step(self, name):
        return next(x for x in self.pl['steps'] if x['name'] == name)

    def write(self, stage, pct):
        set_progress(self.d, {'stage': stage, 'progress': pct, 'pipeline': self.pl})

    def start(self, name):
        if self.pl['now'] == name:
            return
        self.end()
        x = self.step(name)
        x['state'] = 'running'
        self.pl['now'] = name
        self.t = time.time()
        self.write({'picture': 'drawing its concept picture', 'shape': 'making its shape', 'textures': 'painting its textures',
                    'rig': 'finding its skeleton', 'moves': 'making its moves'}[name], 0)

    def end(self, state='done', why=''):
        if self.pl['now']:
            x = self.step(self.pl['now'])
            x['state'] = state
            x['secs'] = int(time.time() - self.t)
            self.times[x['name']] = x['secs']
            if why:
                x['why'] = why[:300]
            self.pl['now'] = ''

    def skip(self, name, why):
        x = self.step(name)
        if x['state'] == 'waiting':
            x['state'] = 'skipped'
            x['why'] = why

    def wait_while_playing(self):
        while game_running():
            set_progress(self.d, {'stage': 'waiting while you play', 'progress': 0, 'pipeline': self.pl})
            time.sleep(20)


def monster_ready(model, rigger, cat=None):
    """What stops a monster being made here now, in plain words (empty: nothing)."""
    cat = cat or catalog()
    out = []
    m = model_of(model, cat)
    if not installed(m):
        out.append('Get %s first (All models)' % m['name'])
    elif not ready_to_make(m, cat):
        out.append('%s\'s own code isn\'t installed yet: press Get again (All models)' % m['name'])
    elif m.get('paint') and not painter_ready(cat):
        out.append('%s\'s textures are painted by Hunyuan3D 2.0: Get it too (All models)' % m['name'])
    r = model_of(rigger, cat)
    if not installed(r) or not runner_ready(r['runner'], cat):
        out.append('Get %s first, to rig it (Rig it › Rig with)' % r['name'])
    try:
        with urllib.request.urlopen(COMFY + '/object_info/CheckpointLoaderSimple', timeout=10) as f:
            if not checkpoints(json.load(f)):
                out.append('Hearth Imagine has no picture model yet: get one in Hearth Imagine (Your picture models)')
    except Exception:  # noqa: BLE001 - off, or not there
        out.append('Hearth Imagine\'s picture maker (ComfyUI) isn\'t on: turn it on in Hearth Imagine')
    return out


def monsters_post(v):
    """POST /monsters: n AI monsters (Roll: six with the locked choices kept; Make: the settings as they are) into the
    queue, one job each; or why not (and Quick sketch offered)."""
    model = v.get('model') or 'hunyuan3d-2.1'
    rigger = v.get('rigger') or 'unirig'
    G = gen_mod()
    if model not in G.MONSTER_MODELS or rigger not in G.MONSTER_RIGGERS:
        raise Fail('Monsters are made with Hunyuan3D 2.1 or TRELLIS.2 and rigged with UniRig or Puppeteer')
    problems = monster_ready(model, rigger)
    if problems:
        return {'ok': False, 'error': problems[0], 'problems': problems, 'fallback': 'quick'}
    asks = G.monster_asks(v.get('settings') or {}, int(v.get('n') or 1), model, rigger, bool(v.get('roll')))
    bid = '%x' % int(time.time() * 1000)
    ids = [add_job(dict(a, batch={'id': bid, 'n': len(asks), 'i': i + 1}), []) for i, a in enumerate(asks)]
    return {'ok': True, 'ids': ids, 'playing': game_running(), 'queue': len(queue())}


def run_monster(d):
    """A monster from its settings to a rigged, moving, textured model (see above). A rig or its moves that don't work
    leave the made model kept (it's the long part), with why, to rig again in Rig it."""
    ask = read_json(os.path.join(d, 'ask.json'), {})
    t0 = time.time()
    P = MonsterSteps(d, ask)
    try:
        m, timing = make_model(d, ask, step=lambda name: (P.wait_while_playing(), P.start(name)))
        P.end()
        P.skip('picture', 'its picture was given')
        P.skip('textures', 'made with its shape (%s)' % m['name'])
        if timing.get('texturesFailed'):
            P.step('textures')['state'] = 'failed'
            P.step('textures')['why'] = timing['texturesFailed']
        timing.update(P.times)
        done = {'ok': True, 'model': m['name'], 'timing': timing, 'pipeline': P.pl['steps']}
        try:
            P.wait_while_playing()
            P.start('rig')
            rask = {'rigger': ask.get('rigger') or 'unirig', 'bones': 'usual', 'skin': 'natural', 'mirror': 'mirror', 'names': 'plain', 'says': ask.get('rigSays', '')}
            write_json(os.path.join(d, 'rig-ask.json'), rask)
            out = rig_with(d, rask, lambda st, pct: P.write(st, pct), moves=False)
            write_json(os.path.join(d, 'rig-done.json'), {'ok': True, 'at': int(time.time()), 'secs': int(time.time() - P.t), 'rigger': out['rigger']})
            done['rigger'] = out['rigger']
            P.end()
            P.wait_while_playing()
            P.start('moves')
            p = os.path.join(d, 'moves-ask.json')
            with _anim_lock:
                ma = read_json(p, {})
                have = [x for x in ma.get('moves') or [] if x.get('name') not in (ask.get('moves') or [])]
                ma['moves'] = [{'name': n, 'kind': 'auto'} for n in ask.get('moves') or ['Idle', 'Walk', 'Attack', 'Hit', 'Die']] + have
                write_json(p, ma)
                res = rig_mod().animate(d)
            made = [x['name'] for x in res.get('moves') or [] if x.get('state') == 'made']
            if not made:
                raise Fail('its moves couldn\'t be made for its body')
            done['moves'] = made
            P.end()
        except Exception as e:  # noqa: BLE001 - the model is kept; Rig it says why and rigs it again
            P.end('failed', str(e))
            done['rigFailed'] = ('Made, but its %s didn\'t work (%s): rig it again in Rig it' % ('moves' if P.step('rig')['state'] == 'done' else 'rig', e))[:400]
        timing.update(P.times)
        done.update(at=int(time.time()), secs=int(time.time() - t0), pipeline=P.pl['steps'])
        write_json(os.path.join(d, 'done.json'), done)
        shutil.rmtree(os.path.join(d, '.work'), ignore_errors=True)
    except Exception as e:  # noqa: BLE001 - every reason is told to the person, with Try again and Quick sketch
        P.end('failed', str(e))
        write_json(os.path.join(d, 'done.json'), {'ok': False, 'at': int(time.time()), 'error': str(e)[:400], 'step': next((x['name'] for x in P.pl['steps'] if x['state'] == 'failed'), ''),
                                                  'pipeline': P.pl['steps'], 'fallback': 'quick'})
    try:
        os.unlink(os.path.join(d, 'progress.json'))
    except OSError:
        pass


def comfy_dir():
    """Hearth Imagine's ComfyUI folder on this PC, from ComfyUI itself (/system_stats: the program it runs)."""
    try:
        with urllib.request.urlopen(COMFY + '/system_stats', timeout=10) as r:
            argv = (json.load(r).get('system') or {}).get('argv') or []
    except Exception:  # noqa: BLE001
        return ''
    for a in argv:
        if a.endswith('main.py') and os.path.isfile(a):
            return os.path.dirname(os.path.realpath(a))
    return ''


WAN_FILES = {'diffusion_models': 'split_files/diffusion_models/wan2.2_ti2v_5B_fp16.safetensors',
             'text_encoders': 'split_files/text_encoders/umt5_xxl_fp8_e4m3fn_scaled.safetensors',
             'vae': 'split_files/vae/wan2.2_vae.safetensors'}


def wan_video(first, words, out, seed=1, frames=49):
    """Wan 2.2 (5B, Apache 2.0) films the model doing it, in Hearth Imagine's ComfyUI (its own graph for Wan 2.2's
    image to video): Get put Wan 2.2's files in Hearth's folder, and they're linked into ComfyUI's model folders."""
    snap = snapshot('Comfy-Org/Wan-2.2')
    root = comfy_dir()
    if not root:
        raise Fail('Moves from words need Hearth Imagine\'s ComfyUI on this PC (turn it on in Hearth Imagine)')
    for folder, f in WAN_FILES.items():
        dest = os.path.join(root, 'models', folder, os.path.basename(f))
        os.makedirs(os.path.dirname(dest), exist_ok=True)
        if not os.path.exists(dest):
            os.symlink(os.path.join(snap, *f.split('/')), dest)

    def call(method, path, body=None):
        req = urllib.request.Request(COMFY + path, data=json.dumps(body).encode() if body is not None else None, method=method, headers={'Content-Type': 'application/json'})
        with urllib.request.urlopen(req, timeout=30) as r:
            return json.load(r)
    with open(first, 'rb') as f:
        img = f.read()
    b = '----hearthforge%d' % int(time.time())
    body = ('--%s\r\nContent-Disposition: form-data; name="image"; filename="forge-move.png"\r\nContent-Type: image/png\r\n\r\n' % b).encode() + img + ('\r\n--%s--\r\n' % b).encode()
    req = urllib.request.Request(COMFY + '/upload/image', data=body, method='POST', headers={'Content-Type': 'multipart/form-data; boundary=' + b})
    with urllib.request.urlopen(req, timeout=60) as r:
        up = json.load(r)['name']
    words = '%s. The same creature as in the picture, its whole body in view, the camera still, plain background, smooth natural motion' % words.strip().rstrip('.')
    g = {'1': {'class_type': 'UNETLoader', 'inputs': {'unet_name': os.path.basename(WAN_FILES['diffusion_models']), 'weight_dtype': 'default'}},
         '2': {'class_type': 'ModelSamplingSD3', 'inputs': {'model': ['1', 0], 'shift': 8.0}},
         '3': {'class_type': 'CLIPLoader', 'inputs': {'clip_name': os.path.basename(WAN_FILES['text_encoders']), 'type': 'wan', 'device': 'default'}},
         '4': {'class_type': 'VAELoader', 'inputs': {'vae_name': os.path.basename(WAN_FILES['vae'])}},
         '5': {'class_type': 'CLIPTextEncode', 'inputs': {'text': words, 'clip': ['3', 0]}},
         '6': {'class_type': 'CLIPTextEncode', 'inputs': {'text': 'camera moving, cut, blurry, extra limbs, text, people', 'clip': ['3', 0]}},
         '7': {'class_type': 'LoadImage', 'inputs': {'image': up}},
         '8': {'class_type': 'Wan22ImageToVideoLatent', 'inputs': {'vae': ['4', 0], 'width': 1280, 'height': 704, 'length': int(frames), 'batch_size': 1, 'start_image': ['7', 0]}},
         '9': {'class_type': 'KSampler', 'inputs': {'model': ['2', 0], 'positive': ['5', 0], 'negative': ['6', 0], 'latent_image': ['8', 0], 'seed': int(seed), 'steps': 20, 'cfg': 5.0,
                                                    'sampler_name': 'uni_pc', 'scheduler': 'simple', 'denoise': 1.0}},
         '10': {'class_type': 'VAEDecode', 'inputs': {'samples': ['9', 0], 'vae': ['4', 0]}},
         '11': {'class_type': 'CreateVideo', 'inputs': {'images': ['10', 0], 'fps': 24.0}},
         '12': {'class_type': 'SaveVideo', 'inputs': {'video': ['11', 0], 'filename_prefix': 'Forge/move', 'format': 'mp4', 'codec': 'h264'}}}
    try:
        pid = call('POST', '/prompt', {'prompt': g, 'client_id': 'hearth-forge'})['prompt_id']
    except urllib.error.HTTPError as e:
        raise Fail('ComfyUI couldn\'t run Wan 2.2 (it needs a ComfyUI from August 2025 or newer): %s' % e.read()[:200].decode('utf-8', 'replace'))
    for _ in range(1800):
        time.sleep(2)
        h = call('GET', '/history/' + pid).get(pid)
        if h and (h.get('status') or {}).get('status_str') == 'error':
            raise Fail('Wan 2.2 stopped in ComfyUI')
        if h and h.get('outputs'):
            for o in h['outputs'].values():
                for v in (o.get('images') or []) + (o.get('videos') or []) + (o.get('gifs') or []):
                    if str(v.get('filename', '')).endswith('.mp4'):
                        q = urllib.parse.urlencode({'filename': v['filename'], 'subfolder': v.get('subfolder', ''), 'type': v.get('type', 'output')})
                        with urllib.request.urlopen(COMFY + '/view?' + q, timeout=120) as r, open(out + '.part', 'wb') as f:
                            shutil.copyfileobj(r, f)
                        os.replace(out + '.part', out)
                        return out
            raise Fail('ComfyUI made no film')
    raise Fail('Wan 2.2 took too long')


def move_set(d, name, **kw):
    """One move's state in moves-ask.json (making N%, waiting, failed) and in moves.json, for the app."""
    p = os.path.join(d, 'moves-ask.json')
    with _state_lock:
        ask = read_json(p, {})
        for m in ask.get('moves') or []:
            if m['name'] == name:
                m.update(kw)
        write_json(p, ask)
        mj = os.path.join(d, 'moves.json')
        mv = read_json(mj, {})
        for m in mv.get('moves') or []:
            if m['name'] == name and m.get('state') != 'made':
                m.update(kw)
        if mv:
            write_json(mj, mv)


def run_move(d, kind):
    """A move from words (Wan 2.2 films the model doing it from its own picture, then Puppeteer fits the rig to the
    film) or from a video you gave (Puppeteer fits it)."""
    R = rig_mod()
    s = kind.split('-', 1)[1]
    ask = read_json(os.path.join(d, 'moves-ask.json'), {})
    mv = next((m for m in ask.get('moves') or [] if R.slug(m['name']) == s), None)
    if not mv:
        return
    name = mv['name']
    try:
        cat = catalog()
        pm = model_of('puppeteer', cat)
        if not rigger_ready('puppeteer', cat):
            raise Fail('Moves from words and videos are fitted by Puppeteer: Get it first (Rig it › Rig with › Puppeteer)')
        if not os.path.isfile(os.path.join(d, 'rigged.glb')):
            raise Fail('Rig it first')
        film = os.path.join(d, 'move-%s.mp4' % s)
        if mv.get('kind') == 'words':
            if not installed(model_of('wan-2-2', cat)):
                raise Fail('Moves from words are filmed by Wan 2.2: Get it first (Animate it › Make a move from words)')
            move_set(d, name, state='making', pct=5)
            job_progress(d, kind, 'its first picture', 5)
            if spawn(d, pm['runner'], ['move-prep', d, s], cat, log='move-log.txt') != 0 or not os.path.isfile(os.path.join(d, 'move-%s-first.png' % s)):
                raise Fail('Its first picture couldn\'t be made: ' + log_tail(d, 'move-log.txt'))
            move_set(d, name, pct=15)
            job_progress(d, kind, 'filming it (Wan 2.2)', 15)
            comfy_free()
            wan_video(os.path.join(d, 'move-%s-first.png' % s), mv.get('words') or name, film, seed=int(time.time()) % 99999)
            comfy_free()
        elif not os.path.isfile(film):
            raise Fail('The video isn\'t there anymore')
        move_set(d, name, state='making', pct=60)
        job_progress(d, kind, 'fitting the rig to the film (Puppeteer)', 60)
        if spawn(d, pm['runner'], ['move-fit', d, s], cat, log='move-log.txt') != 0 or not os.path.isfile(os.path.join(d, 'move-%s.json' % s)):
            raise Fail('Puppeteer couldn\'t fit it: ' + log_tail(d, 'move-log.txt'))
        move_set(d, name, state='made', pct=100, why='')
        with _anim_lock:
            R.animate(d)
    except Exception as e:  # noqa: BLE001
        move_set(d, name, state='failed', why=str(e)[:300])
    try:
        os.unlink(os.path.join(d, 'progress-%s.json' % kind))
    except OSError:
        pass


_anim_lock = threading.Lock()


def animate_bg(d, opts):
    """Animate it's choices changed (gait, speed, stride, lift, body, feel, floor, the feet's timing, moves added or
    taken off): the walk-type moves made again (pure Python, seconds), in the background."""
    def go():
        with _anim_lock:
            write_json(os.path.join(d, 'moves-busy.json'), {'at': int(time.time())})
            try:
                rig_mod().animate(d, opts)
                try:
                    os.unlink(os.path.join(d, 'moves-error.json'))
                except OSError:
                    pass
            except Exception as e:  # noqa: BLE001
                write_json(os.path.join(d, 'moves-error.json'), {'error': str(e)[:300]})
            try:
                os.unlink(os.path.join(d, 'moves-busy.json'))
            except OSError:
                pass
    threading.Thread(target=go, daemon=True, name='animate').start()


def rig_inside(d, rid):
    """Inside the rigger's own Python: its own command lines, as its README shows, on model.glb."""
    R = rig_mod()
    cat = catalog()
    m = model_of(rid, cat)
    ctx = Ctx(d, m, cat, read_json(os.path.join(d, 'ask.json'), {}))
    ctx.stage = lambda st, pct: job_progress(d, 'rig', st, pct)
    src = ctx.src
    model = os.path.join(d, 'model.glb')
    seed = str(int(read_json(os.path.join(d, 'rig-ask.json'), {}).get('seed') or 12345))
    if rid == 'unirig':
        w = os.path.join(ctx.work, 'unirig')
        os.makedirs(w, exist_ok=True)
        ctx.stage('finding its skeleton (UniRig)', 10)
        ctx.cli(['bash', 'launch/inference/generate_skeleton.sh', '--input', model, '--output', os.path.join(w, 'skeleton.fbx'), '--seed', seed])
        ctx.stage('weighting its skin (UniRig)', 45)
        ctx.cli(['bash', 'launch/inference/generate_skin.sh', '--input', os.path.join(w, 'skeleton.fbx'), '--output', os.path.join(w, 'skin.fbx')])
        ctx.stage('putting it together (UniRig)', 80)
        ctx.cli(['bash', 'launch/inference/merge.sh', '--source', os.path.join(w, 'skin.fbx'), '--target', model, '--output', os.path.join(d, 'rig-unirig.glb')])
        return
    # Puppeteer: its skeleton (skeleton/demo.py) and skin (skinning/main.py), on the model written as an .obj
    w = os.path.join(ctx.work, 'puppeteer')
    ex = os.path.join(w, 'examples')
    res = os.path.join(w, 'results')
    shutil.rmtree(w, ignore_errors=True)
    os.makedirs(ex)
    R.export_obj(model, os.path.join(ex, 'model.obj'))
    puppeteer_links(ctx)
    ctx.stage('finding its skeleton (Puppeteer)', 10)
    ctx.cli([ctx.py, 'demo.py', '--input_dir', ex, '--pretrained_weights', 'skeleton_ckpts/puppeteer_skeleton_w_diverse_pose.pth', '--output_dir', res,
             '--save_name', 'skel_results', '--input_pc_num', '8192', '--apply_marching_cubes', '--joint_token', '--seq_shuffle', '--seed', seed], cwd=os.path.join(src, 'skeleton'))
    os.makedirs(os.path.join(res, 'skeletons'), exist_ok=True)
    pred = os.path.join(res, 'skel_results', 'model_pred.txt')
    if not os.path.isfile(pred):
        raise Fail('Puppeteer made no skeleton')
    shutil.copyfile(pred, os.path.join(res, 'skeletons', 'model.txt'))
    ctx.stage('weighting its skin (Puppeteer)', 50)
    ctx.cli([os.path.join(ctx.bin, 'torchrun'), '--nproc_per_node=1', '--master_port=10009', 'main.py', '--num_workers', '1', '--batch_size', '1', '--generate', '--save_skin_npy',
             '--pretrained_weights', 'skinning_ckpts/puppeteer_skin_w_diverse_pose_depth1.pth', '--input_skel_folder', os.path.join(res, 'skeletons'), '--mesh_folder', ex,
             '--post_filter', '--depth', '1', '--save_folder', os.path.join(res, 'skin_results')], cwd=os.path.join(src, 'skinning'))
    skin = os.path.join(res, 'skin_results', 'generate', 'model_skin.txt')
    if not os.path.isfile(skin):
        raise Fail('Puppeteer made no skin')
    shutil.copyfile(skin, os.path.join(d, 'rig-puppeteer.txt'))


PUPPETEER_LINKS = {
    # (Hugging Face repo, file in it) → where Puppeteer's own code looks for it (its download.py files' local_dir)
    'skeleton/skeleton_ckpts/puppeteer_skeleton_w_diverse_pose.pth': ('Seed3D/Puppeteer', 'skeleton_ckpts/puppeteer_skeleton_w_diverse_pose.pth'),
    'skinning/skinning_ckpts/puppeteer_skin_w_diverse_pose_depth1.pth': ('Seed3D/Puppeteer', 'skinning_ckpts/puppeteer_skin_w_diverse_pose_depth1.pth'),
    'skeleton/third_partys/Michelangelo/checkpoints/aligned_shape_latents/shapevae-256.ckpt': ('Maikou/Michelangelo', 'checkpoints/aligned_shape_latents/shapevae-256.ckpt'),
    'skinning/third_partys/PartField/ckpt/model_objaverse.ckpt': ('mikaelaangel/partfield-ckpt', 'model_objaverse.ckpt'),
    'animation/third_partys/co_tracker/ckpt/scaled_offline.pth': ('facebook/cotracker3', 'scaled_offline.pth'),
    'animation/third_partys/Video_Depth_Anything/ckpt/video_depth_anything_vitl.pth': ('depth-anything/Video-Depth-Anything-Large', 'video_depth_anything_vitl.pth'),
}


def puppeteer_links(ctx):
    """Links to Hearth's checked files where Puppeteer's code looks (its download.py places them in its own folders),
    CLIP ViT-L/14 where Michelangelo's config names it, Michelangelo where the skinning step imports it from, and the
    optical-flow weights where ptlflow's torch hub looks."""
    src = ctx.src
    mapping = {}
    for dest, (repo, f) in PUPPETEER_LINKS.items():
        try:
            mapping[dest] = os.path.join(snapshot(repo), *f.split('/'))
        except Fail:
            continue
    try:
        clip = snapshot('openai/clip-vit-large-patch14')
        for part in ('skeleton', 'skinning'):
            mapping['%s/checkpoints/clip/clip-vit-large-patch14' % part] = clip
    except Fail:
        pass
    mic = os.path.join(src, 'skeleton', 'third_partys', 'Michelangelo')
    if os.path.isdir(mic) and not os.path.exists(os.path.join(src, 'skinning', 'third_partys', 'Michelangelo')):
        mapping['skinning/third_partys/Michelangelo'] = mic
    ctx.links(mapping, src)
    hub = os.path.join(runner_dir('puppeteer'), 'torch', 'hub', 'checkpoints')
    os.makedirs(hub, exist_ok=True)
    for u in model_of('puppeteer', ctx.cat).get('urls') or []:
        got = os.path.join(MODELS, 'direct', u['name'])
        dest = os.path.join(hub, u['name'])
        if os.path.isfile(got) and not os.path.exists(dest):
            os.symlink(got, dest)


def move_inside(d, step, s):
    """Inside Puppeteer's Python: a move's first picture (move-prep), or Puppeteer's fit of the rig to its film
    (move-fit), then the fit kept as move-<slug>.json."""
    R = rig_mod()
    cat = catalog()
    m = model_of('puppeteer', cat)
    ctx = Ctx(d, m, cat, read_json(os.path.join(d, 'ask.json'), {}))
    ctx.stage = lambda st, pct: job_progress(d, 'move-' + s, st, pct)
    src = os.path.join(ctx.src, 'animation')
    puppeteer_links(ctx)
    w = os.path.join(ctx.work, 'move-' + s)
    seq = os.path.join(w, 'inputs', 'seq')
    objs = os.path.join(seq, 'objs')
    os.makedirs(objs, exist_ok=True)
    n = R.export_obj(os.path.join(d, 'model.glb'), os.path.join(objs, 'mesh.obj'))
    rig = R.read_rigged(os.path.join(d, 'rigged.glb'))
    if len(rig.vj) != n:
        raise Fail('the rig doesn\'t fit the model (rig it again)')
    R.rig_txt_write(os.path.join(objs, 'rig.txt'), rig, verts=True)
    if step == 'move-prep':
        ctx.cli([ctx.py, 'utils/render_first_frame.py', '--input_path', os.path.join(w, 'inputs'), '--seq_name', 'seq', '-s', '704'], cwd=src)
        first = os.path.join(seq, 'first_frames', 'render_front.png')
        if not os.path.isfile(first):
            raise Fail('Puppeteer drew no first picture')
        # Wan 2.2 films at 1280 x 704: the picture centred on a plain ground that wide
        from PIL import Image
        im = Image.open(first).convert('RGB')
        canvas = Image.new('RGB', (1280, 704), im.getpixel((0, 0)))
        im = im.resize((704, 704))
        canvas.paste(im, ((1280 - 704) // 2, 0))
        canvas.save(os.path.join(d, 'move-%s-first.png' % s))
        return
    film = os.path.join(d, 'move-%s.mp4' % s)
    imgs = os.path.join(seq, 'imgs')
    shutil.rmtree(imgs, ignore_errors=True)
    os.makedirs(imgs)
    shutil.copyfile(film, os.path.join(seq, 'input.mp4'))
    ctx.cli(['ffmpeg', '-loglevel', 'error', '-y', '-i', os.path.join(seq, 'input.mp4'), '-vf', 'fps=10', os.path.join(imgs, 'frame_%04d.png')])
    ctx.stage('the film\'s motion (optical flow)', 65)
    ctx.cli([ctx.py, 'utils/save_flow.py', '--input_path', os.path.join(w, 'inputs'), '--seq_name', 'seq'], cwd=src)
    ctx.stage('fitting the rig to the film (Puppeteer)', 75)
    ctx.cli([ctx.py, 'optimization.py', '--save_path', os.path.join(w, 'results'), '--iter', '200', '--input_path', os.path.join(w, 'inputs'), '--img_size', '512',
             '--seq_name', 'seq', '--save_name', 'fit', '--main_renderer', 'front', '--additional_renderers', ''], cwd=src)
    raw = os.path.join(w, 'results', 'seq', 'fit', 'raw')
    ask = read_json(os.path.join(d, 'moves-ask.json'), {})
    mv = next((x for x in ask.get('moves') or [] if R.slug(x['name']) == s), {'name': s, 'kind': 'video'})
    R.puppeteer_motion(raw, os.path.join(objs, 'rig.txt'), os.path.join(objs, 'mesh.obj'), os.path.join(d, 'move-%s.json' % s), mv['name'], mv.get('kind', 'video'))


BLENDER_RIG_SCRIPT = r'''
import bpy, sys, json
a = json.loads(sys.argv[sys.argv.index("--") + 1])
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=a["src"])
if a["format"] == "blend":
    bpy.ops.wm.save_as_mainfile(filepath=a["out"])
else:
    axes = {"o3de": ("-Y", "Z"), "unity": ("-Z", "Y"), "godot": ("-Z", "Y")}.get(a.get("engine"), ("-Z", "Y"))
    bpy.ops.export_scene.fbx(filepath=a["out"], use_selection=False, object_types={"ARMATURE", "MESH"}, add_leaf_bones=False, bake_anim=True,
                             bake_anim_use_all_actions=True, bake_anim_use_nla_strips=False, axis_forward=axes[0], axis_up=axes[1], path_mode="COPY", embed_textures=True)
'''


def import_model(title, ext, data):
    """Or drop a .glb .fbx .obj from anywhere: a model of its own in ~/Hearth/Forge (Blender makes a .glb of an .fbx or
    .obj), its preview made, ready to rig."""
    if ext not in ('glb', 'fbx', 'obj') or not data:
        raise Fail('Rig it takes a .glb, .fbx or .obj')
    base = slug(title)
    name, k = base, 2
    while os.path.exists(os.path.join(FORGE, name)):
        name = '%s-%d' % (base, k)
        k += 1
    d = os.path.join(FORGE, name)
    os.makedirs(d)
    src = os.path.join(d, 'brought-in.' + ext)
    with open(src, 'wb') as f:
        f.write(data)
    if ext == 'glb':
        shutil.copyfile(src, os.path.join(d, 'model.glb'))
    else:
        b = blender()
        if not b:
            shutil.rmtree(d, ignore_errors=True)
            raise Fail('Bringing in an .%s needs Blender: Hearth 3D gets it for you' % ext)
        script = 'import bpy, sys\nbpy.ops.wm.read_factory_settings(use_empty=True)\n' + \
            ('bpy.ops.import_scene.fbx(filepath=sys.argv[-2])\n' if ext == 'fbx' else 'bpy.ops.wm.obj_import(filepath=sys.argv[-2])\n') + \
            'bpy.ops.export_scene.gltf(filepath=sys.argv[-1], export_format="GLB")\n'
        with tempfile.NamedTemporaryFile('w', suffix='.py', delete=False) as f:
            f.write(script)
            sp = f.name
        try:
            code, log = cmd(b + ['-b', '--factory-startup', '--python', sp, '--', src, os.path.join(d, 'model.glb')], 900)
        finally:
            os.unlink(sp)
        if code != 0 or not os.path.isfile(os.path.join(d, 'model.glb')):
            shutil.rmtree(d, ignore_errors=True)
            raise Fail('Blender couldn\'t read it')
    write_json(os.path.join(d, 'ask.json'), {'title': title[:80], 'mode': 'import', 'model': 'imported', 'at': int(time.time())})
    make_preview(d)
    write_json(os.path.join(d, 'done.json'), {'ok': True, 'at': int(time.time()), 'secs': 0, 'model': 'brought in'})
    return name


def export_rigged(d, fmt, out, src='animated.glb', engine='any'):
    """The rigged model with its moves as .glb (as it is), .fbx (Blender: the armature, the skin, every move baked and
    named; axes for the engine) or .blend."""
    p = os.path.join(d, src if src in ('rigged.glb', 'animated.glb') else 'animated.glb')
    if not os.path.isfile(p):
        p = os.path.join(d, 'rigged.glb')
    if not os.path.isfile(p):
        raise Fail('Rig it first')
    os.makedirs(os.path.dirname(out), exist_ok=True)
    if fmt == 'glb':
        shutil.copyfile(p, out)
        return out
    b = blender()
    if not b:
        raise Fail('Saving a rigged model as .%s needs Blender: Hearth 3D gets it for you' % fmt)
    with tempfile.NamedTemporaryFile('w', suffix='.py', delete=False) as f:
        f.write(BLENDER_RIG_SCRIPT)
        script = f.name
    try:
        code, log = cmd(b + ['-b', '--factory-startup', '--python', script, '--', json.dumps({'src': p, 'format': fmt, 'out': out, 'engine': engine})], 1800)
    finally:
        os.unlink(script)
    if code != 0 or not os.path.isfile(out):
        raise Fail('Blender couldn\'t save it: ' + (log.strip().splitlines() or ['no reason'])[-1][:300])
    return out


def rig_post(handler, d, parts, v):
    """POST /made/<id>/rig, /rig-edit, /animate, /move, /rig-stop."""
    R = rig_mod()
    name = os.path.basename(d)
    if parts[2] == 'rig':
        ask = {k: v[k] for k in ('rigger', 'bones', 'skin', 'mirror', 'engine', 'names', 'says', 'seed') if k in v}
        old = read_json(os.path.join(d, 'rig-ask.json'), {})
        write_json(os.path.join(d, 'rig-ask.json'), dict(old, **ask))
        # only the choices after the rigger changed, and the rigger's own result is here: put on again now (seconds)
        if os.path.isfile(os.path.join(d, 'rig-raw.json')) and old.get('rigger', 'unirig') == ask.get('rigger', old.get('rigger', 'unirig')) and not v.get('again'):
            out = R.finish(d)
            animate_bg(d, None)
            return {'ok': True, 'rig': out, 'now': True}
        queue_add(name + '@rig')
        # Something new? Tell Forge how it moves: after the rig, the move the words say (Wan 2.2 and Puppeteer)
        if v.get('moveWords'):
            words = str(v['moveWords']).strip()[:400]
            mname = ' '.join(re.split(r'[,.;]', words)[0].split()[:5]) or 'A move'
            mname = mname[:1].upper() + mname[1:]
            p = os.path.join(d, 'moves-ask.json')
            with _anim_lock:
                ma = read_json(p, {})
                ma['moves'] = [x for x in ma.get('moves') or [] if x['name'] != mname] + [{'name': mname, 'kind': 'words', 'words': words, 'state': 'waiting', 'pct': 0}]
                write_json(p, ma)
            queue_add('%s@move-%s' % (name, R.slug(mname)))
        return {'ok': True, 'queued': True}
    if parts[2] == 'rig-edit':
        out = R.edit(d, v)
        animate_bg(d, None)
        return {'ok': True, 'rig': out}
    if parts[2] == 'animate':
        opts = v.get('opts') or {}
        p = os.path.join(d, 'moves-ask.json')
        with _anim_lock:
            ask = read_json(p, {})
            if v.get('add'):
                mv = dict(v['add'])
                mv['name'] = str(mv.get('name') or '').strip()[:60]
                if not mv['name']:
                    raise Fail('a move needs a name')
                ask.setdefault('moves', [])
                ask['moves'] = [x for x in ask['moves'] if x['name'] != mv['name']] + [mv]
                write_json(p, ask)
            if v.get('remove'):
                ask['moves'] = [x for x in ask.get('moves') or [] if x['name'] != v['remove']]
                write_json(p, ask)
        animate_bg(d, opts)
        return {'ok': True}
    if parts[2] == 'move':
        kind = v.get('from', 'words')
        mname = str(v.get('name') or v.get('words') or 'A move').strip()
        mname = mname[:1].upper() + mname[1:60]
        s = R.slug(mname)
        if kind == 'video':
            b = base64.b64decode(v.get('video') or '')
            if not b:
                raise Fail('no video')
            with open(os.path.join(d, 'move-%s.mp4' % s), 'wb') as f:
                f.write(b)
        p = os.path.join(d, 'moves-ask.json')
        # One writer of moves-ask.json and moves.json at a time: a background Animate it pass that started before this
        # move was added wrote moves.json without it afterwards (CI, Dec 16, 2026: "Crawl up a wall" lost in
        # test_rig_job_then_its_moves). Under the same lock, whichever pass comes last reads the newest list.
        with _anim_lock:
            ask = read_json(p, {})
            ask['moves'] = [x for x in ask.get('moves') or [] if x['name'] != mname] + [{'name': mname, 'kind': kind, 'words': v.get('words', ''), 'state': 'waiting', 'pct': 0}]
            write_json(p, ask)
            try:
                R.animate(d)
            except Fail:
                pass
        queue_add('%s@move-%s' % (name, s))
        return {'ok': True, 'name': mname}
    if parts[2] == 'rig-stop':
        q = queue()
        mine = [x for x in q if x.startswith(name + '@')]
        if mine and q and q[0] in mine:
            open(os.path.join(d, 'stop'), 'w').close()
        state_set(lambda st: st.__setitem__('queue', [x for x in st.get('queue', []) if x not in mine[1:] and (x not in mine or x == q[0])]))
        return {'ok': True}
    raise Fail('no such thing')


MAX_BODY = 64 << 20


class Handler(http.server.BaseHTTPRequestHandler):
    server_version = 'HearthForge/1'

    def log_message(self, *a):
        pass

    def allowed(self):
        ip = self.client_address[0]
        return ip.startswith('127.') or ip == '::1' or TS_IP_RE.fullmatch(ip) is not None or HEARTH_IP_RE.fullmatch(ip) is not None

    def send(self, code, body, ctype='application/json'):
        b = body if isinstance(body, bytes) else json.dumps(body).encode()
        self.send_response(code)
        self.send_header('Content-Type', ctype)
        self.send_header('Content-Length', str(len(b)))
        self.end_headers()
        self.wfile.write(b)

    def body(self):
        n = int(self.headers.get('Content-Length') or 0)
        if n > MAX_BODY:
            raise Fail('too big')
        return self.rfile.read(n) if n else b''

    def made_dir(self, name):
        if not re.fullmatch(r'[a-z0-9][a-z0-9-]{0,48}', name or ''):
            raise Fail('no such model')
        d = os.path.join(FORGE, name)
        if not os.path.isfile(os.path.join(d, 'ask.json')):
            raise Fail('no such model')
        return d

    def do_GET(self):
        if not self.allowed():
            return self.send(403, {'error': 'only this PC and your own devices'})
        try:
            parts = [urllib.parse.unquote(x) for x in urllib.parse.urlparse(self.path).path.strip('/').split('/')]
            if parts == ['status']:
                return self.send(200, status())
            if parts == ['made']:
                items = sorted((made_item(d) for d in made_dirs()), key=lambda x: -x['at'])
                return self.send(200, items)
            if len(parts) == 4 and parts[0] == 'made' and parts[2] == 'file':
                d = self.made_dir(parts[1])
                fn = parts[3]
                if fn not in os.listdir(d) or fn.startswith('.') or '/' in fn:
                    return self.send(404, {'error': 'no such file'})
                with open(os.path.join(d, fn), 'rb') as f:
                    data = f.read()
                ct = 'image/png' if fn.endswith('.png') else 'application/json' if fn.endswith('.json') else 'model/gltf-binary' if fn.endswith('.glb') else 'application/octet-stream'
                return self.send(200, data, ct)
            return self.send(404, {'error': 'no such thing'})
        except Fail as e:
            return self.send(400, {'error': str(e)})

    def do_POST(self):
        if not self.allowed():
            return self.send(403, {'error': 'only this PC and your own devices'})
        try:
            parts = [urllib.parse.unquote(x) for x in urllib.parse.urlparse(self.path).path.strip('/').split('/')]
            if len(parts) == 3 and parts[0] == 'models' and parts[2] in ('get', 'remove'):
                model_of(parts[1])
                if parts[2] == 'get':
                    start_get(parts[1])
                else:
                    remove_model(parts[1])
                return self.send(200, {'ok': True})
            if parts == ['buildtools']:
                start_build_tools()
                return self.send(200, {'ok': True})
            if parts == ['import']:
                v = json.loads(self.body() or b'{}')
                return self.send(200, {'id': import_model(v.get('title') or 'A model', v.get('ext') or 'glb', base64.b64decode(v.get('data') or ''))})
            if parts == ['monsters']:
                return self.send(200, monsters_post(json.loads(self.body() or b'{}')))
            if parts == ['make']:
                v = json.loads(self.body() or b'{}')
                photos = [base64.b64decode(p) for p in v.pop('photos', []) if isinstance(p, str)]
                model_of(v.get('model', ''))
                return self.send(200, {'id': add_job(v, photos)})
            if len(parts) == 3 and parts[0] == 'made' and parts[2] in ('rig', 'rig-edit', 'animate', 'move', 'rig-stop'):
                d = self.made_dir(parts[1])
                return self.send(200, rig_post(self, d, parts, json.loads(self.body() or b'{}')))
            if len(parts) == 3 and parts[0] == 'made' and parts[2] == 'stop':
                d = self.made_dir(parts[1])
                if parts[1] in queue()[1:]:
                    state_set(lambda s: s.__setitem__('queue', [x for x in s.get('queue', []) if x != parts[1]]))
                else:
                    open(os.path.join(d, 'stop'), 'w').close()
                return self.send(200, {'ok': True})
            return self.send(404, {'error': 'no such thing'})
        except (Fail, ValueError) as e:
            return self.send(400, {'error': str(e)})


class Server(socketserver.ThreadingMixIn, http.server.HTTPServer):
    daemon_threads = True
    allow_reuse_address = True


HEARTH_IP_RE = re.compile(r'10\.77\.\d{1,3}\.\d{1,3}')


def hearth_ip():
    """This PC's Hearth network address (your own devices, the owner's Dec 11 move off Tailscale), or ''."""
    if not shutil.which('hearth-link'):
        return ''
    try:
        code, o = cmd(['hearth-link', 'call', 'net.status'], 8)
        st = json.loads(o.strip().splitlines()[-1]) if code == 0 and o.strip() else {}
    except (ValueError, IndexError, Fail):
        return ''
    ip = str(st.get('address') or '') if isinstance(st, dict) and st.get('running') is True else ''
    return ip if HEARTH_IP_RE.fullmatch(ip) else ''


def listen_addrs():
    """This PC, its Hearth network address, and Tailscale's while it's there."""
    out = ['127.0.0.1'] + [x for x in (hearth_ip(),) if x]
    if shutil.which('tailscale'):
        code, o = cmd(['tailscale', 'ip', '-4'], 8)
        ip = o.strip().splitlines()[0].strip() if code == 0 and o.strip() else ''
        if TS_IP_RE.fullmatch(ip):
            out.append(ip)
    return out


def serve():
    os.makedirs(FORGE, exist_ok=True)
    try:
        os.nice(5)
    except OSError:
        pass
    servers = []
    for a in listen_addrs():
        try:
            servers.append(Server((a, PORT), Handler))
        except OSError as e:
            print('can\'t listen on %s:%d: %s' % (a, PORT, e), file=sys.stderr)
    if not servers:
        raise Fail('nothing to listen on')
    for s in servers[1:]:
        threading.Thread(target=s.serve_forever, daemon=True).start()
    threading.Thread(target=worker, daemon=True, name='worker').start()
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))
    servers[0].serve_forever()


UNIT_TEXT = '''# Hearth Forge (written by the app when you set it up; docs/mockups/checklists/hearth-forge.md): it makes 3D models
# on this PC's graphics card, as you. No install section: started only by its timer (a minute after you sign in,
# enabled only while it's on) or by the app. Never part of starting the PC, the session or Game Mode; low priority;
# it waits while you play. Listens on 127.0.0.1 and this PC's Tailscale address only.
[Unit]
Description=Hearth Forge: 3D models on this PC
ConditionPathExists=%h/.local/share/hearth/forge/hearth-forge.py
After=network.target

[Service]
ExecStart=/usr/bin/python3 %h/.local/share/hearth/forge/hearth-forge.py serve
Restart=on-failure
RestartSec=30
Nice=10
CPUWeight=20
IOWeight=20
IOSchedulingClass=idle
TimeoutStopSec=30
'''
TIMER_TEXT = '''# Hearth Forge: started a minute after you sign in, only while it's on (the app enables this for you).
[Unit]
Description=Hearth Forge, a minute after sign-in

[Timer]
OnStartupSec=1min

[Install]
WantedBy=timers.target
'''


def units_dir():
    return os.path.join(os.environ.get('XDG_CONFIG_HOME') or os.path.join(HOME, '.config'), 'systemd', 'user')


def switch(on):
    d = units_dir()
    if on:
        os.makedirs(d, exist_ok=True)
        for name, text in ((UNIT, UNIT_TEXT), (TIMER, TIMER_TEXT)):
            p = os.path.join(d, name)
            cur = ''
            try:
                with open(p) as f:
                    cur = f.read()
            except OSError:
                pass
            if cur != text:
                with open(p + '.tmp', 'w') as f:
                    f.write(text)
                os.replace(p + '.tmp', p)
        cmd(['systemctl', '--user', 'daemon-reload'], 30)
        cmd(['systemctl', '--user', 'enable', TIMER], 30)
        code, out = cmd(['systemctl', '--user', 'restart', UNIT], 30)
        if code != 0:
            raise Fail('It didn\'t start: ' + out.strip()[-200:])
        return {'on': True}
    cmd(['systemctl', '--user', 'disable', TIMER], 30)
    cmd(['systemctl', '--user', 'stop', UNIT], 60)
    return {'on': False}


def local_status():
    active = cmd(['systemctl', '--user', 'is-active', '--quiet', UNIT], 10)[0] == 0
    timer = cmd(['systemctl', '--user', 'is-enabled', '--quiet', TIMER], 10)[0] == 0
    return {'active': active, 'on': timer, 'unit': os.path.isfile(os.path.join(units_dir(), UNIT)), 'nvidia': bool(shutil.which('nvidia-smi')),
            'git': bool(shutil.which('git')), 'blender': bool(blender()), 'secretTool': bool(shutil.which('secret-tool')), 'free': free_gb(MODELS) * 1e9}


def main(argv):
    if not argv:
        print(__doc__)
        return 0
    try:
        c = argv[0]
        if c == 'serve':
            serve()
        elif c in ('on', 'off'):
            print(json.dumps(switch(c == 'on')))
        elif c == 'status':
            print(json.dumps(local_status()))
        elif c == 'run':
            opts = dict(zip(argv[2::2], argv[3::2]))
            job_run(argv[1], as_model=opts.get('--as'), out=opts.get('--out', 'model.glb'), textures=opts.get('--textures'))
        elif c == 'rig':
            opts = dict(zip(argv[2::2], argv[3::2]))
            rig_inside(argv[1], opts.get('--with', 'unirig'))
        elif c in ('move-prep', 'move-fit'):
            move_inside(argv[1], c, argv[2])
        elif c == 'export-rigged':
            opts = dict(zip(argv[4::2], argv[5::2]))
            print(json.dumps({'ok': True, 'file': export_rigged(argv[1], argv[2], argv[3], src=opts.get('--from', 'animated.glb'), engine=opts.get('--engine', 'any'))}))
        elif c == 'paint':
            paint_run(argv[1])
        elif c == 'preview':
            make_preview(argv[1])
            print(json.dumps({'ok': True}))
        elif c == 'anime':
            opts = dict(zip(argv[3::2], argv[4::2]))
            print(json.dumps({'ok': True, **anime_finish(argv[1], argv[2] if len(argv) > 2 else '', faces=int(opts.get('--faces', 60000)),
                                                         colours=int(opts.get('--colours', 20)), ink=int(opts.get('--ink', 2)))}))
        elif c == 'export':
            opts = {'faces': 0, 'texture': 0, 'solid': False, 'flat': False, 'hollow': 0.0, 'height': 0.0}
            rest = argv[4:]
            i = 0
            while i < len(rest):
                k = rest[i].lstrip('-')
                if k in ('solid', 'flat'):
                    opts[k] = True
                    i += 1
                elif k in ('faces', 'texture', 'hollow', 'height') and i + 1 < len(rest):
                    opts[k] = float(rest[i + 1]) if k in ('hollow', 'height') else int(rest[i + 1])
                    i += 2
                else:
                    raise Fail('unknown: ' + rest[i])
            print(json.dumps({'ok': True, 'file': export(argv[1], argv[2], argv[3], **opts)}))
        elif c == 'tripo' and argv[1:2] == ['balance']:
            print(json.dumps(tripo_balance()))
        elif c == 'tripo' and argv[1:2] == ['make']:
            try:
                tripo_make(argv[2])
            except Fail as e:
                write_json(os.path.join(argv[2], 'done.json'), {'ok': False, 'at': int(time.time()), 'error': str(e)[:400]})
                raise
            print(json.dumps({'ok': True}))
        else:
            print(__doc__)
            return 2
        return 0
    except Fail as e:
        print(json.dumps({'ok': False, 'error': str(e)}))
        return 1


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))

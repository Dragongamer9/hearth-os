#!/usr/bin/env python3
"""The model mirror (model-mirror.yml; docs/MODEL-STORAGE.md): every model file a Hearth AI part knows about, copied
straight from its original source (Hugging Face, a maker's GitHub release, ollama.com) into the owner's private R2
bucket `hearth-models`, under the same keys Hearth's model storage asks for (hosts/linux/desktop/shell/
hearth_model_store.py). Each file is streamed (multipart, a part at a time in memory: nothing on the runner's disk),
its hash worked out as it goes and checked against the hash its source published before the upload is completed; one
that doesn't match is aborted, so the bucket never holds a bad copy. Files already in the bucket at the same size are
skipped.

  model-mirror.py plan  [--only a,b] [--shard-gb N]      plan.json: every file, what's there, the shards
  model-mirror.py copy  --plan plan.json --shard I [--dry-run]

Credentials come from the environment (R2_ACCOUNT_ID, R2_ACCESS_KEY_ID, R2_SECRET_ACCESS_KEY; HF_TOKEN for gated
models) and are never printed. It only ever writes to `hearth-models`.
"""
import argparse
import hashlib
import importlib.machinery
import importlib.util
import json
import os
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
SHELL = os.path.join(ROOT, 'hosts', 'linux', 'desktop', 'shell')
sys.path.insert(0, SHELL)
import hearth_model_store as ms  # noqa: E402

BUCKET = 'hearth-models'          # the only bucket this ever writes to (the public download site is another one)
UA = 'Hearth-OS model mirror'


def load_source(name, path):
    loader = importlib.machinery.SourceFileLoader(name, path)
    spec = importlib.util.spec_from_loader(name, loader)
    mod = importlib.util.module_from_spec(spec)
    loader.exec_module(mod)
    return mod


def note(kind, title, text):
    print('::%s title=%s::%s' % (kind, title, text.replace('\n', ' ')[:900]), flush=True)


def hf_token():
    return os.environ.get('HF_TOKEN') or ''


def hf_listing(repo, rev):
    """(commit, files) at REV, or raises ms.Fail('gated') / ms.Fail('missing')."""
    try:
        return ms.hf_list(repo, rev, hf_token())
    except urllib.error.HTTPError as e:
        if e.code in (401, 403):
            raise ms.Fail('gated')
        if e.code == 404:
            raise ms.Fail('missing')
        raise ms.Fail('Hugging Face answered %s' % e.code)
    except (OSError, ValueError) as e:
        raise ms.Fail('Hugging Face couldn\'t be reached (%s)' % e)


def hf_small(repo, commit, path):
    url = 'https://huggingface.co/%s/resolve/%s/%s' % (repo, commit, urllib.parse.quote(path))
    req = urllib.request.Request(url, headers={'User-Agent': UA, **({'Authorization': 'Bearer ' + hf_token()} if hf_token() else {})})
    with urllib.request.urlopen(req, timeout=60) as r:
        return r.read(2 << 20).decode('utf-8', 'replace')


def item_hf(group, repo, commit, f):
    return {'group': group, 'key': 'hf/%s/%s/%s' % (repo, commit, f['path']), 'size': f['size'],
            'url': 'https://huggingface.co/%s/resolve/%s/%s' % (repo, commit, urllib.parse.quote(f['path'])),
            'sha256': f.get('sha256') or '', 'blob': '' if f.get('sha256') else f.get('blob') or '', 'auth': 'hf'}


# ------------------------------------------------------------------ every model file every Hearth AI part knows

def forge_items(want, skipped):
    forge = load_source('hearth_forge', os.path.join(ROOT, 'hosts/hearth-ui/apps/forge/helper/hearth-forge.py'))
    with open(os.path.join(ROOT, 'hosts/hearth-ui/apps/forge/helper/models.json')) as f:
        cat = json.load(f)
    for m in cat.get('models') or []:
        g = 'forge:' + m['id']
        if not want(g) or m.get('noSource') or not m.get('files'):
            continue
        seen = set()
        for src in m['files']:
            try:
                commit, files = hf_listing(src['repo'], src.get('revision') or 'main')
            except ms.Fail as e:
                skipped.append({'group': g, 'repo': src['repo'], 'why': str(e)})
                continue
            seen.add(src['repo'])
            need = forge.wanted(files, src['include'])
            for f in need:
                yield item_hf(g, src['repo'], commit, f)
            # the other repos its own config files name (Hearth Forge's scan_repos, the same patterns)
            for f in need:
                if not any(forge.fnmatch.fnmatchcase(f['path'], p) for p in m.get('scan') or []) or f['size'] > 2 << 20:
                    continue
                try:
                    text = hf_small(src['repo'], commit, f['path'])
                except OSError:
                    continue
                for hit in forge.SCAN_KEY.findall(text):
                    if hit in seen or not forge.REPO_RE.fullmatch(hit) or hit.endswith(('.json', '.yaml', '.safetensors', '.pt', '.ckpt', '.png')):
                        continue
                    if any(x['path'].split('/')[0] == hit.split('/')[0] for x in files):
                        continue
                    seen.add(hit)
                    try:
                        c2, f2 = hf_listing(hit, 'main')
                    except ms.Fail as e:
                        if str(e) == 'gated':
                            skipped.append({'group': g, 'repo': hit, 'why': 'gated'})
                        continue
                    for x in forge.wanted(f2, forge.SCAN_INCLUDE):
                        yield item_hf(g, hit, c2, x)
        for u in m.get('urls') or []:
            key = ms.github_key(u.get('url', ''))
            if key and (u.get('sha256') or u.get('sha256Prefix')):
                yield {'group': g, 'key': key, 'size': 0, 'url': u['url'], 'sha256': u.get('sha256') or '',
                       'sha256Prefix': u.get('sha256Prefix') or '', 'auth': ''}


def listen_items(want, skipped):
    text = open(os.path.join(ROOT, 'hosts/hearth-ui/apps/listen/src/whisper.rs')).read()
    ids = re.findall(r'\(\s*"([A-Za-z0-9._-]+)",\s*"[^"]*",\s*"[^"]*",\s*"([0-9a-f]{40})"\)', text)
    ids += re.findall(r'TDRZ: \(&str, &str\) = \("([A-Za-z0-9._-]+)", "([0-9a-f]{40})"\)', text)
    if not ids:
        raise SystemExit('whisper.rs\'s model list wasn\'t found')
    try:
        _c, files = hf_listing('ggerganov/whisper.cpp', 'main')
    except ms.Fail as e:
        skipped.append({'group': 'listen', 'repo': 'ggerganov/whisper.cpp', 'why': str(e)})
        return
    size = {f['path']: f['size'] for f in files}
    for mid, sha1 in ids:
        g = 'listen:' + mid
        name = 'ggml-%s.bin' % mid
        if want(g) and name in size:
            yield {'group': g, 'key': ms.listen_key(mid), 'size': size[name], 'url': 'https://huggingface.co/ggerganov/whisper.cpp/resolve/main/' + name,
                   'sha1': sha1, 'auth': 'hf'}


def colibri_items(want, skipped):
    os.environ.setdefault('HEARTH_AI_MODELS', os.path.join(ROOT, 'os/system_files/usr/share/hearth/ai-models.json'))
    trees = {}
    for b in ms.colibri_builds():
        g = 'colibri:' + b['id']
        if not want(g):
            continue
        if b['repo'] not in trees:
            try:
                trees[b['repo']] = hf_tree(b['repo'], 'main')
            except ms.Fail as x:
                trees[b['repo']] = None
                skipped.append({'group': g, 'repo': b['repo'], 'why': str(x)})
        tree = trees[b['repo']]
        if tree is None:
            continue
        for path in b['files']:
            t = tree.get(path)
            if t and re.fullmatch(r'[0-9a-f]{64}', t['sha256']):
                yield {'group': g, 'key': ms.colibri_key(b['repo'], 'main', path), 'size': t['size'], 'sha256': t['sha256'], 'auth': 'hf',
                       'url': 'https://huggingface.co/%s/resolve/main/%s' % (b['repo'], urllib.parse.quote(path))}
            else:
                skipped.append({'group': g, 'repo': b['repo'], 'why': '%s isn\'t listed with a SHA-256 on Hugging Face' % path})


def hf_tree(repo, rev):
    url = 'https://huggingface.co/api/models/%s/tree/%s?recursive=true' % (repo, rev)
    req = urllib.request.Request(url, headers={'User-Agent': UA, **({'Authorization': 'Bearer ' + hf_token()} if hf_token() else {})})
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            items = json.loads(r.read(16 << 20))
    except urllib.error.HTTPError as e:
        raise ms.Fail('gated' if e.code in (401, 403) else 'missing')
    except (OSError, ValueError) as e:
        raise ms.Fail('Hugging Face couldn\'t be reached (%s)' % e)
    return {i['path']: {'size': int((i.get('lfs') or {}).get('size') or i.get('size') or 0), 'sha256': str((i.get('lfs') or {}).get('oid') or '')}
            for i in items if isinstance(i, dict) and i.get('type') == 'file'}


def video_items(want, skipped):
    if not want('video') and not want('video:ltx-2.5'):
        return
    hs = load_source('hearth_home_server', os.path.join(SHELL, 'hearth-home-server'))
    try:
        def ltx(repo, folder, got=[]):
            got.append(got[0] if got else hf_listing(repo, 'main')[1])
            return [f for f in got[0] if f['path'].startswith(folder + '/')]
        files = hs.ltx_files(ltx) if want('video:ltx-2.5') else []
    except Exception as e:  # noqa: BLE001
        files = []
        skipped.append({'group': 'video:ltx-2.5', 'repo': hs.LTX_REPO, 'why': str(e)[:200]})
    for f in files:
        yield {'group': 'video:ltx-2.5', 'key': 'hf/%s/main/%s' % (f['repo'], f['path']), 'size': f['size'], 'sha256': f['sha256'],
               'auth': 'hf', 'url': 'https://huggingface.co/%s/resolve/main/%s' % (f['repo'], f['path'])}
    if not want('video'):
        return
    for quant in ('Q4_K_M', 'Q3_K_M'):
        try:
            files = hs.video_files(quant)
        except Exception as e:  # noqa: BLE001
            skipped.append({'group': 'video', 'repo': quant, 'why': str(e)[:200]})
            continue
        for f in files:
            key = 'hf/%s/main/%s' % (f['repo'], f['path'])
            yield {'group': 'video', 'key': key, 'size': f['size'], 'sha256': f['sha256'], 'auth': 'hf',
                   'url': 'https://huggingface.co/%s/resolve/main/%s' % (f['repo'], f['path'])}


def voices_items(want, skipped):
    if not want('voices'):
        return
    text = open(os.path.join(SHELL, 'hearth-voice-studio')).read()
    for name in ('OMNI_MODEL', 'WHISPER_REPO'):
        repo = re.search(r"^%s = '([^']+)'" % name, text, re.M).group(1)
        try:
            commit, files = hf_listing(repo, 'main')
        except ms.Fail as e:
            skipped.append({'group': 'voices', 'repo': repo, 'why': str(e)})
            continue
        for f in files:
            yield item_hf('voices', repo, commit, f)


def ollama_items(want, skipped):
    hs = load_source('hearth_home_server_o', os.path.join(SHELL, 'hearth-home-server'))
    for m in hs.MODELS + hs.ADULT_MODELS:
        g = 'ollama:' + m['id']
        n = ms.ollama_name(m['id'])
        if not want(g) or not n:
            continue
        try:
            man, _w = ms.ollama_manifest(*n, c=None)
        except ms.Fail as e:
            skipped.append({'group': g, 'repo': m['id'], 'why': str(e)})
            continue
        for l in ms.ollama_layers(man):
            yield {'group': g, 'key': 'ollama/%s/%s/%s' % (n[0], n[1], l['digest'].replace(':', '-')), 'size': l['size'],
                   'sha256': l['digest'][7:], 'url': '%s/v2/%s/%s/blobs/%s' % (ms.OLLAMA_REGISTRY, n[0], n[1], l['digest']), 'auth': ''}
        yield {'group': g, 'key': 'ollama/%s/%s/manifests/%s.json' % n, 'size': 0, 'manifest': man, 'auth': ''}


# `imagine`: the picture and film models Hearth itself knows for ComfyUI (Hearth Imagine's engine): AI pictures' video
# (Wan 2.2 14B, LTX-2.5) and Hearth Forge's Wan 2.2 5B. Hearth never downloads a picture model (checkpoints, LoRAs… are put in
# ComfyUI's models folders by hand, docs/HOME-SERVER.md), so those have no maker to copy from: they go to the bucket
# from the PC (Upload what this PC has, under their SHA-256) and come back with Put them on this PC.
IMAGINE = {'imagine': ('video', 'video:ltx-2.5', 'forge:wan-2-2')}

PARTS = (forge_items, listen_items, colibri_items, video_items, voices_items, ollama_items)


def r2():
    acct = os.environ.get('R2_ACCOUNT_ID') or ''
    c = {'endpoint': 'https://%s.r2.cloudflarestorage.com' % acct, 'bucket': BUCKET,
         'access': os.environ.get('R2_ACCESS_KEY_ID') or '', 'secret': os.environ.get('R2_SECRET_ACCESS_KEY') or ''}
    if os.environ.get('MODEL_MIRROR_ENDPOINT'):            # the tests' stand-in on this PC
        c['endpoint'] = os.environ['MODEL_MIRROR_ENDPOINT']
    if c['bucket'] != BUCKET:
        raise SystemExit('this only writes to %s' % BUCKET)
    if not (acct or os.environ.get('MODEL_MIRROR_ENDPOINT')) or not c['access'] or not c['secret']:
        return None
    return c


def plan(only, shard_gb):
    wanted = [w.strip() for w in (only or '').split(',') if w.strip() and w.strip() != 'all']

    def want(g):
        return not wanted or any(g == w or g.startswith(w + ':') or g.split(':')[0] == w or g in IMAGINE.get(w, ()) for w in wanted)
    items, skipped, keys = [], [], set()
    for part in PARTS:
        try:
            for it in part(want, skipped):
                if it['key'] not in keys and ms.key_ok(it['key']):
                    keys.add(it['key'])
                    items.append(it)
        except (OSError, ValueError) as e:
            skipped.append({'group': part.__name__, 'repo': '', 'why': str(e)[:200]})
    c = r2()
    have = {}
    if c:
        try:
            have = ms.listing(c)
        except (OSError, ms.Fail) as e:
            note('warning', 'model mirror', 'the bucket can\'t be listed: %s' % ms.why(e))
    todo = [it for it in items if not (it['key'] in have and (not it['size'] or have[it['key']] == it['size']))]
    # shards: whole groups together where they fit, each at most SHARD_GB (6 hours, the runner's memory, not its disk)
    shards, cur, cur_b = [], [], 0
    for it in sorted(todo, key=lambda x: (x['group'], x['key'])):
        if cur and cur_b + it['size'] > shard_gb * 1e9:
            shards.append(cur)
            cur, cur_b = [], 0
        cur.append(it)
        cur_b += it['size']
    if cur:
        shards.append(cur)
    return {'items': len(items), 'bytes': sum(i['size'] for i in items), 'there': len(items) - len(todo),
            'todoBytes': sum(i['size'] for i in todo), 'shards': shards[:256], 'skipped': skipped,
            'groups': sorted({i['group'] for i in items})}


def _opener():
    class Safe(urllib.request.HTTPRedirectHandler):
        def redirect_request(self, req, fp, code, msg, headers, newurl):
            if urllib.parse.urlparse(newurl).scheme != 'https':
                raise ms.Fail('a download tried to leave https')
            new = super().redirect_request(req, fp, code, msg, headers, newurl)
            if new is not None and urllib.parse.urlparse(newurl).hostname not in ('huggingface.co',):
                new.remove_header('Authorization')          # the Hugging Face key never goes to its file servers' CDN
            return new
    return urllib.request.build_opener(Safe)


def source(it, hd):
    """The file at its maker's. A refusal there is said as the maker's, never as R2 not taking the key (Dec 21: 46 gated
    files were blamed on the owner's R2 key)."""
    try:
        return _opener().open(urllib.request.Request(it['url'], headers=hd), timeout=120)
    except urllib.error.HTTPError as e:
        host = urllib.parse.urlparse(it['url']).hostname
        if e.code in (401, 403) and it.get('auth') == 'hf':
            raise ms.Fail('gated: %s' % ('the Hugging Face key\'s account hasn\'t been let in yet (accept its licence on huggingface.co)' if hf_token()
                                         else 'add the HF_TOKEN secret (and accept its licence on huggingface.co)'))
        if e.code in RETRY:
            raise
        raise ms.Fail('%s answered %d' % (host, e.code))


RETRY = (408, 429, 500, 502, 503, 504)


def copy_retry(c, it, dry, tries=4, sleep=time.sleep):
    """copy_one, again from the start when either side only stumbled (one file was lost to a single 502, Dec 21)."""
    for n in range(tries):
        try:
            return copy_one(c, it, dry)
        except ms.Fail:
            raise
        except OSError as e:
            if n == tries - 1 or (isinstance(e, urllib.error.HTTPError) and e.code not in RETRY):
                raise
            sleep(10 * 3 ** n)


def copy_one(c, it, dry):
    if c is not None and c['bucket'] != BUCKET:
        raise SystemExit('this only writes to %s' % BUCKET)
    if it.get('manifest') is not None:
        if not dry:
            ms.put_small(c, it['key'], json.dumps(it['manifest']).encode())
        return 0
    hd = {'User-Agent': UA}
    if it.get('auth') == 'hf' and hf_token():
        hd['Authorization'] = 'Bearer ' + hf_token()
    if it.get('sha256'):
        h, want = hashlib.sha256(), it['sha256'].lower()
    elif it.get('sha1'):
        h, want = hashlib.sha1(), it['sha1'].lower()
    elif it.get('blob'):
        h, want = hashlib.sha1(b'blob %d\0' % it['size']), it['blob'].lower()
    elif it.get('sha256Prefix'):
        h, want = hashlib.sha256(), ''
    else:
        raise ms.Fail('no published hash: not copied')
    if dry:
        return it['size']
    with source(it, hd) as r:
        size = it['size'] or int(r.headers.get('Content-Length') or 0)
        part_size = max(ms.PART, -(-size // ms.MAX_PARTS)) if size else ms.PART

        def chunk():
            buf = bytearray()
            while len(buf) < part_size:
                b = r.read(min(8 << 20, part_size - len(buf)))
                if not b:
                    break
                buf += b
            return bytes(buf)
        first = chunk()
        h.update(first)
        nxt = chunk()
        if not nxt:                                       # small: one PUT after the check
            if not (h.hexdigest() == want or (it.get('sha256Prefix') and h.hexdigest().startswith(it['sha256Prefix']))):
                raise ms.Fail('didn\'t match its published hash: not copied')
            ms.put_small(c, it['key'], first)
            return len(first)
        with ms.request(c, 'POST', it['key'], 'uploads=', headers={'Content-Type': 'application/octet-stream'}, timeout=60) as resp:
            uid = re.search(rb'<UploadId>([^<]+)</UploadId>', resp.read(1 << 20)).group(1).decode()
        etags, n, total, data = [], 0, 0, first
        try:
            while data:
                n += 1
                if n > 1:
                    h.update(data)
                with ms.request(c, 'PUT', it['key'], 'partNumber=%d&uploadId=%s' % (n, ms._q(uid)), body=data, timeout=900) as resp:
                    etags.append((n, (resp.headers.get('ETag') or '').strip('"')))
                total += len(data)
                data, nxt = nxt, (chunk() if nxt else b'')
            if it['size'] and total != it['size']:
                raise ms.Fail('came to %d bytes, not the %d its source lists' % (total, it['size']))
            if not (h.hexdigest() == want or (it.get('sha256Prefix') and h.hexdigest().startswith(it['sha256Prefix']))):
                raise ms.Fail('didn\'t match its published hash: not copied')
            body = '<CompleteMultipartUpload>%s</CompleteMultipartUpload>' % ''.join(
                '<Part><PartNumber>%d</PartNumber><ETag>"%s"</ETag></Part>' % x for x in etags)
            with ms.request(c, 'POST', it['key'], 'uploadId=' + ms._q(uid), body=body.encode(), headers={'Content-Type': 'application/xml'}, timeout=900) as resp:
                resp.read(1 << 20)
        except BaseException:
            try:
                with ms.request(c, 'DELETE', it['key'], 'uploadId=' + ms._q(uid), timeout=60):
                    pass
            except OSError:
                pass
            raise
        return total


def copy(plan_path, shard, dry):
    with open(plan_path) as f:
        p = json.load(f)
    items = p['shards'][shard] if shard < len(p['shards']) else []
    c = r2()
    if not c and not dry:
        raise SystemExit('the R2 secrets are missing')
    done = failed = 0
    t0 = time.time()
    for it in items:
        try:
            n = copy_retry(c, it, dry)
            done += n
            print('%s %s (%.1f GB)' % ('would copy' if dry else 'copied', it['key'], n / 1e9), flush=True)
        except (OSError, ms.Fail, AttributeError) as e:
            failed += 1
            note('error', 'model mirror', '%s: %s' % (it['key'], ms.why(e) if not isinstance(e, ms.Fail) else e))
    note('notice', 'model mirror shard %d' % shard, '%s %d files, %.1f GB in %d min; %d failed' % (
        'would copy' if dry else 'copied', len(items) - failed, done / 1e9, (time.time() - t0) / 60, failed))
    return 1 if failed and not dry else 0


def main(argv):
    a = argparse.ArgumentParser()
    a.add_argument('what', choices=('plan', 'copy'))
    a.add_argument('--only', default='')
    a.add_argument('--shard-gb', type=float, default=500)
    a.add_argument('--plan', default='plan.json')
    a.add_argument('--shard', type=int, default=0)
    a.add_argument('--dry-run', action='store_true')
    a.add_argument('--shards-out', default='shards.json')
    o = a.parse_args(argv)
    if o.what == 'plan':
        p = plan(o.only, o.shard_gb)
        with open(o.plan, 'w') as f:
            json.dump(p, f)
        note('notice', 'model mirror plan', '%d files (%.1f GB) in %d groups; %d already in %s; %.1f GB to copy in %d shards' % (
            p['items'], p['bytes'] / 1e9, len(p['groups']), p['there'], BUCKET, p['todoBytes'] / 1e9, len(p['shards'])))
        by = {}
        for sh in p['shards']:
            for it in sh:
                k = it['group'].split(':')[0]
                by[k] = by.get(k, 0) + it['size']
        note('notice', 'model mirror by part', ' · '.join('%s %.1f GB' % (k, v / 1e9) for k, v in sorted(by.items())) or 'nothing to copy')
        for s in p['skipped']:
            note('warning', 'model mirror skipped', '%s %s: %s' % (s['group'], s['repo'], 'gated: add the HF_TOKEN secret (and accept its licence on huggingface.co)' if s['why'] == 'gated' else s['why']))
        with open(o.shards_out, 'w') as f:
            f.write(json.dumps(list(range(len(p['shards'])))))
        return 0
    return copy(o.plan, o.shard, o.dry_run)


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))

#!/usr/bin/env python3
"""The newest releases of the programs in extras.json, from their makers, with their size and SHA-256 (run by hand or in a workflow
when extras.json is brought up to date: what it prints is read by a person before it's written there).

  extras_newest.py [FOLDER]     FOLDER: keep the downloads there"""
import hashlib
import json
import os
import re
import sys
import urllib.request

GITHUB = {'syncthing': ('syncthing/syncthing', r'syncthing-linux-amd64-v[\d.]+\.tar\.gz$'), 'ludusavi': ('mtkennerly/ludusavi', r'ludusavi-v[\d.]+-linux\.tar\.gz$'),
          'podman': ('mgoltzsche/podman-static', r'podman-linux-amd64\.tar\.gz$'), 'rclone': ('rclone/rclone', r'rclone-v[\d.]+-linux-amd64\.zip$'),
          'restic': ('restic/restic', r'restic_[\d.]+_linux_amd64\.bz2$'), '7zip': ('ip7z/7zip', r'7z\d+-linux-x64\.tar\.xz$')}


def get(url):
    h = {'User-Agent': 'hearth-extras'}
    if 'api.github.com' in url and os.environ.get('GH_TOKEN'):
        h['Authorization'] = 'Bearer ' + os.environ['GH_TOKEN']
    with urllib.request.urlopen(urllib.request.Request(url, headers=h), timeout=300) as r:
        return r.read()


def main():
    keep = sys.argv[1] if len(sys.argv) > 1 else None
    todo = []
    for i, (repo, name) in GITHUB.items():
        r = json.loads(get('https://api.github.com/repos/%s/releases/latest' % repo))
        a = next((a for a in r['assets'] if re.search(name, a['name'])), None)
        todo.append((i, r['tag_name'].lstrip('v'), a['browser_download_url'] if a else None, (a or {}).get('digest') or ''))
    ts = json.loads(get('https://pkgs.tailscale.com/stable/?mode=json'))
    f = ts['Tarballs']['amd64']
    todo.append(('tailscale', ts['TarballsVersion'], 'https://pkgs.tailscale.com/stable/' + f, 'sha256:' + get('https://pkgs.tailscale.com/stable/%s.sha256' % f).decode().split()[0]))
    for i, v, url, said in todo:
        if not url:
            print(i, v, 'no file of that name')
            continue
        b = get(url)
        sha = hashlib.sha256(b).hexdigest()
        print(i, v, url, len(b), sha, "its maker's own list says the same" if said.endswith(sha) else 'NOT CONFIRMED by its maker (%s)' % said, flush=True)
        if keep:
            open(os.path.join(keep, i + '-' + url.rsplit('/', 1)[1]), 'wb').write(b)


if __name__ == '__main__':
    main()

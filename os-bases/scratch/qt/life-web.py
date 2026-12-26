#!/usr/bin/env python3
"""The web for life.py's "web" part, on the build machine: a page that plays a film of each kind and says so in its title, a quick
download and a slow one.   life-web.py FOLDER PORT      (web.sha in the current folder: the quick one's checksum)"""
import hashlib
import http.server
import os
import subprocess
import sys
import time

folder, port = os.path.abspath(sys.argv[1]), int(sys.argv[2])
make = ['ffmpeg', '-loglevel', 'error', '-y', '-f', 'lavfi', '-i', 'testsrc=s=640x360:d=20:r=30', '-f', 'lavfi', '-i', 'sine=440:d=20']
subprocess.run(make + ['-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-c:a', 'aac', '-movflags', '+faststart', folder + '/film.mp4'], check=False)
subprocess.run(make + ['-c:v', 'libvpx-vp9', '-deadline', 'realtime', '-cpu-used', '8', '-c:a', 'libopus', folder + '/film.webm'], check=False)
subprocess.run(['ffmpeg', '-loglevel', 'error', '-y', '-f', 'lavfi', '-i', 'sine=440:d=20', folder + '/song.mp3'], check=False)
quick = os.urandom(3_000_000)
open(folder + '/quick.zip', 'wb').write(quick)
open('web.sha', 'w').write(hashlib.sha256(quick).hexdigest())
open(folder + '/media.html', 'w').write('''<!doctype html><title>starting</title><body style="font:22px sans-serif">
<h1>Films and sound</h1><video id=mp4 src=film.mp4 muted autoplay width=560></video> <video id=webm src=film.webm muted autoplay width=560></video><br><audio id=mp3 src=song.mp3 muted autoplay controls></audio>
<script>setInterval(() => { document.title = ['mp4', 'webm', 'mp3'].map(i => { const v = document.getElementById(i);
  return i + ':' + (v.error ? 'error' + v.error.code : v.currentTime > 0.5 ? 'plays' : 'no'); }).join(' '); }, 500)</script>''')


class Web(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *a):
        super().__init__(*a, directory=folder)

    def do_GET(self):
        if self.path != '/slow.bin':
            return super().do_GET()
        self.send_response(200)
        self.send_header('Content-Type', 'application/octet-stream')
        self.send_header('Content-Length', '60000000')
        self.end_headers()
        for _ in range(60):
            self.wfile.write(bytes(1_000_000))
            time.sleep(0.5)


http.server.ThreadingHTTPServer(('0.0.0.0', port), Web).serve_forever()

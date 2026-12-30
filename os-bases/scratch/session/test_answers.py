#!/usr/bin/env python3
"""The tests' own line into the virtual PC (pc.py, answers and run) gets a shell that answers, wherever the first thing sent is cut: the shell starts
while it's on its way and hears only the end of it. A real bash on a terminal of its own, opened the way hearth-init opens it.   test_answers.py [CUTS]"""
import os
import pty
import socket
import subprocess
import sys
import threading
import time
import types
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pc

INIT = "import os,sys,subprocess; os.setsid(); f=os.open(sys.argv[1],os.O_RDWR); subprocess.Popen(['sh'],executable='/bin/bash',stdin=f,stdout=f,stderr=f).wait()"
WANT = [('hello\nthere', 0), ('a b', 1)]


def one(cut):
    ours, theirs = pty.openpty()
    a, b = socket.socketpair()
    left, over = [cut], []
    shell = subprocess.Popen([sys.executable, '-c', INIT, os.ttyname(theirs)], env={'PATH': os.environ['PATH'], 'HOME': '/nonexistent', 'TERM': 'linux'})
    time.sleep(1)

    def there():
        while not over:
            try:
                d = b.recv(4096)
                n = min(left[0], len(d))
                left[0] -= n
                if d[n:]:
                    os.write(ours, d[n:])
            except OSError:
                return
            if not d:
                return

    def back():
        while not over:
            try:
                b.sendall(os.read(ours, 4096))
            except OSError:
                return
    for f in (there, back):
        threading.Thread(target=f, daemon=True).start()
    p = object.__new__(pc.Pc)
    p.idle, p.sh, p.p, p.tag = False, a, types.SimpleNamespace(poll=lambda: None), 'test'
    said = []
    if p.answers():
        said = [p.run('echo hello; echo there', 5), p.run('printf "a b\\n"; false', 5)]
    over.append(1)
    shell.terminate()
    os.close(theirs)
    return cut, said


if __name__ == '__main__':
    with ThreadPoolExecutor(8) as many:
        bad = [r for r in many.map(one, range(int(sys.argv[1]) if len(sys.argv) > 1 else 90)) if r[1] != WANT]
    for r in bad:
        print('WRONG: with the first %d letters not heard: %s' % r)
    print('%d wrong' % len(bad))
    sys.stdout.flush()
    os._exit(1 if bad else 0)

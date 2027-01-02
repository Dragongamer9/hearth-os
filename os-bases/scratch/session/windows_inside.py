"""What a person does with two real Windows programs, inside the system, as that person (windows_programs.py starts it). No desktop is needed: a program that
needs no installing opens right away, and a window only comes when something's wrong."""
import filecmp
import glob
import json
import os
import shutil
import subprocess
import sys

home = os.environ['HOME']
here = os.path.dirname(os.path.abspath(__file__))
rooms = home + '/.local/share/brackhorn/windows'
docs = home + '/Documents/Packed'
wrong = []


def check(what, good, more=''):
    print('%s %s%s' % ('ok   ' if good else 'WRONG', what, '' if good else ' · ' + str(more).replace('\n', ' | ')[-600:]), flush=True)
    if not good:
        wrong.append(what)
    return good


def read(path):
    try:
        return open(path, errors='replace').read()
    except OSError:
        return ''


def opened(i, args=()):
    """Opens it the way Start does, with these words of its own; (how that ended, what the program said)."""
    at = '%s/%s.json' % (rooms, i)
    r = json.load(open(at))
    r['entries'][0].update(args=list(args), dir=docs)
    json.dump(r, open(at, 'w'))
    p = subprocess.run(['/usr/lib/brackhorn/brackhorn-programs', '--run', i], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors='replace', timeout=120)
    return p.returncode, p.stdout[-700:] + read('%s/%s.log' % (rooms, i))[-1500:]


win = 'C:\\Users\\%s\\' % os.environ['USER']
shutil.rmtree(docs, ignore_errors=True)
os.makedirs(docs + '/in/deep')
os.makedirs(home + '/Tools', exist_ok=True)
open(docs + '/in/deep/numbers.txt', 'w').write('\n'.join(map(str, range(200000))))
open(docs + '/in/with é.txt', 'w').write('é\n')
os.makedirs(home + '/.config', exist_ok=True)
open(home + '/.config/secret.txt', 'w').write('what nobody else may read\n')
for bits, name, i in ((32, '7zr.exe', 'seven'), (64, 'zstd.exe', 'zstandard')):
    exe = '%s/Tools/%s' % (home, name)
    shutil.copy(here + '/' + name, exe)
    can = subprocess.run(['brackhorn-exe', '--can', exe], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    print('%s, %d bit: --can ends with %d: %s' % (name, bits, can.returncode, can.stdout.replace('\n', ', ')[:500]), flush=True)
    # (Brackhorn's own way, as somebody picks it in Settings: by itself Proton is taken as soon as one thing it might ask for isn't there)
    os.makedirs(rooms, exist_ok=True)
    json.dump({'id': i, 'name': i, 'from': exe, 'bits': bits, 'way': 'ours', 'picked': True, 'files': 'all', 'internet': False, 'devices': False, 'entries': [{'name': i, 'exe': exe, 'args': [], 'dir': docs}]}, open('%s/%s.json' % (rooms, i), 'w'))
    if bits == 32:
        pack, unpack, packed = ['a', '-mx=5', 'x.7z', 'in'], ['x', 'x.7z', '-oout', '-y'], docs + '/x.7z'
        steal, back = ['a', 'stolen.7z', win + '.config\\secret.txt'], docs + '/stolen.7z'
        put = ['x', 'x.7z', '-o' + win + '.config\\put', '-y']
    else:
        pack, unpack, packed = ['-q', '-f', '-T2', 'in\\deep\\numbers.txt', '-o', 'n.zst'], ['-q', '-f', '-d', 'n.zst', '-o', 'n.txt'], docs + '/n.zst'
        steal, back = ['-q', '-f', win + '.config\\secret.txt', '-o', 'stolen.zst'], docs + '/stolen.zst'
        put = ['-q', '-f', '-d', 'n.zst', '-o', win + '.config\\put']
    c, said = opened(i, pack)
    check('%s packs the person\'s files' % name, c == 0 and os.path.exists(packed) and 1000 < os.path.getsize(packed) < 900000, (c, os.listdir(docs), said))
    c, said = opened(i, unpack)
    same = not filecmp.dircmp(docs + '/in', docs + '/out/in').diff_files and filecmp.cmp(docs + '/in/with é.txt', docs + '/out/in/with é.txt', False) and filecmp.cmp(docs + '/in/deep/numbers.txt', docs + '/out/in/deep/numbers.txt', False) if bits == 32 and os.path.isdir(docs + '/out/in/deep') else bits == 64 and os.path.exists(docs + '/n.txt') and filecmp.cmp(docs + '/in/deep/numbers.txt', docs + '/n.txt', False)
    check('and unpacks them the same', same, (c, os.listdir(docs), said))
    r = json.load(open('%s/%s.json' % (rooms, i)))
    check('it was our own layer, twice, and it never closed by itself', (r['way'], r['used'], r['closed']) == ('ours', 2, 0), r)
    # What it isn't allowed: the person's hidden folders. (it's the same person, so only the box stops it)
    opened(i, steal)
    got = b''
    if os.path.exists(back):
        got = open(back, 'rb').read()
    check('it can\'t read what\'s hidden', b'nobody else' not in got and len(got) < 120, got[:200])
    opened(i, put)
    check('nor write there', not os.path.exists(home + '/.config/put'), glob.glob(home + '/.config/*'))
print('ALL RIGHT' if not wrong else 'WRONG: ' + ', '.join(wrong), flush=True)
sys.exit(1 if wrong else 0)

"""Nothing of the owner's own is on anybody's PC: a new PC showed the owner's 3D printer as its own (Dec 26, 2026). His PC's name, home
network, Tailscale addresses, email and printers are in no file that goes on a PC. (His GitHub name and the address reports are sent to are
meant to be there. Tests, and the tests inside Rust files, aren't on a PC.)"""
import hashlib
import re
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
GOES_ON_A_PC = ['hosts/linux/desktop', 'hosts/linux/session', 'hosts/linux/src', 'hosts/hearth-*', 'hosts/pc-remote-play', 'hosts/firebox/hearth',
                'os', 'os-bases/peppermint', 'os-bases/scratch', 'ui']
SKIP = re.compile(r'(^|/)(tests?|vendor|fixtures|node_modules|tests\.d|checks\.d)/|\.(md|dic|lock|png|jpe?g|webm|mp4|ogg|wav|ttf|woff2?|ico|gz|xz|bin|svg)$|/osk/words/|^os-bases/scratch/(qt|session)/[a-z]+\.py$')
HIS = re.compile(r'chris-(hearth|pc|ally|laptop)|/home/chris\b|SNMOMC|Anycubic Chiron', re.I)
# The whole tree is public. A Tailscale address in it is a made-up one (100.64.x.x, or the edges of Tailscale's range), a tailnet's name too.
TAILSCALE = re.compile(r'(?<![\d.])100\.(?:6[4-9]|[7-9]\d|1[01]\d|12[0-7])\.\d{1,3}\.\d{1,3}(?!\d|\.\d)')
MADE_UP = re.compile(r'100\.64\.|100\.127\.255\.254$|100\.100\.100\.100$')
TAILNET = re.compile(r'\btail(?!1234\b|5678\b)[0-9a-f]{4,6}(?=\.ts\.net|\b)')
# His email's name, as a hash: what it is isn't written here either.
MAIL = re.compile(r'([a-z0-9][a-z0-9._%+-]*)@', re.I)
HIS_MAIL = {'0fcebf1ac7f2533cd06f3dcb08916ef325e6de381d21f2fdbf30a4a533411b0f'}
NOT_OURS = re.compile(r'^archive/os-bases/|\.(png|jpe?g|webp|webm|mp4|ogg|opus|mp3|wav|ttf|woff2?|ico|gz|xz|zst|bin|gif|glb|stl|pdf)$')


def personal(text):
    """The real-looking addresses in it."""
    out = [a for a in TAILSCALE.findall(text) if not MADE_UP.match(a)] + TAILNET.findall(text)
    return out + ['an email address of the owner\'s' for n in set(MAIL.findall(text)) if hashlib.sha256(n.lower().encode()).hexdigest() in HIS_MAIL]


def on_a_pc(path, text):
    """The file without its comments and, in Rust, without its tests."""
    if path.endswith('.rs'):
        text = re.split(r'^#\[cfg\(test\)\]\s*\n(?:#\[.*\]\s*\n)*\s*(?:pub )?mod ', text, maxsplit=1, flags=re.M)[0]
        text = re.sub(r'^\s*//.*$', '', text, flags=re.M)
    return text


class NothingPersonal(unittest.TestCase):
    def test_nothing_of_the_owners_goes_on_a_pc(self):
        files = subprocess.run(['git', '-C', str(ROOT), 'ls-files', '--'] + GOES_ON_A_PC, capture_output=True, text=True).stdout.split('\n')
        if len(files) < 500:
            self.skipTest('no git here')
        bad = []
        for f in files:
            p = ROOT / f
            if not f or SKIP.search(f) or not p.is_file() or p.is_symlink():
                continue
            raw = p.read_bytes()
            if b'\0' in raw[:4096]:
                continue
            text = on_a_pc(f, raw.decode('utf-8', 'replace'))
            for n, line in enumerate(text.split('\n'), 1):
                m = HIS.search(line)
                if m and not (f.endswith('hearth_printers.py') and line.startswith('CHIRON = ')):   # (for a PC that had it: before_lists)
                    bad.append(f'{f}: {m[0]}: {line.strip()[:120]}')
        self.assertFalse(bad, "\n" + "\n".join(bad))

    def test_no_real_address_anywhere_in_the_tree(self):
        files = subprocess.run(['git', '-C', str(ROOT), 'ls-files'], capture_output=True, text=True).stdout.split('\n')
        if len(files) < 500:
            self.skipTest('no git here')
        bad = []
        for f in files:
            p = ROOT / f
            if not f or NOT_OURS.search(f) or not p.is_file() or p.is_symlink():
                continue
            raw = p.read_bytes()
            if b'\0' not in raw[:4096]:
                bad += [f'{f}: {w}' for w in personal(raw.decode('utf-8', 'replace'))]
        self.assertFalse(bad, 'use 100.64.x.x, tail1234.ts.net and example.com:\n' + '\n'.join(bad))

    def test_it_knows_one_when_it_sees_one(self):
        self.assertEqual(personal('100.64.0.9 tail1234.ts.net a@example.com 100.6.1.2 1.100.70.1.2 the tail end'), [])
        self.assertEqual(personal('at 100.' + '70.1.9:8080, pc.tail' + '0a1b2c.ts.net'), ['100.' + '70.1.9', 'tail' + '0a1b2c'])


if __name__ == '__main__':
    unittest.main()

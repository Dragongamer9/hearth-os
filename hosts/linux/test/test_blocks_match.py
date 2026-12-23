"""Every part an app draws is one its Blocks editor knows, and the other way round (Dec 22, 2026: Settings Home's
"Recommended settings" vanished the moment another part was sized: the page was redrawn in November, its list wasn't)."""
import re
import unittest
from pathlib import Path

HOSTS = Path(__file__).resolve().parents[2]
DEF = re.compile(r'PageDef\s*\{\s*id:\s*"([\w-]+)",\s*title:\s*"[^"]*",\s*blocks:\s*&\[(.*?)\]\s*,?\s*\}', re.S)
CALL = re.compile(r'(?:parts_in|parts|page_parts|page_parts_fill|ps_parts)\s*\(')


def code(app):
    return '\n'.join(re.sub(r'^\s*//.*$', '', p.read_text(), flags=re.M) for p in sorted((app / 'src').rglob('*.rs')))


def calls(src):
    """(page, ids) of every call that names its page and its parts there and then."""
    for m in CALL.finditer(src):
        i, depth, j = m.end(), 1, m.end()
        while depth and j < len(src) and j - i < 9000:
            depth += {'(': 1, ')': -1}.get(src[j], 0)
            j += 1
        body = src[i:j]
        pg = re.search(r'"([\w-]+)"', body)
        v = re.search(r'vec!\[', body)
        if not pg or not v or v.start() < pg.start():
            continue
        k, d = v.end(), 1
        while d and k < len(body):
            d += {'[': 1, ']': -1}.get(body[k], 0)
            k += 1
        inner = body[v.end():k - 1]
        ids, d = [], 0
        for n, ch in enumerate(inner):
            if ch in '([{':
                if ch == '(' and d == 0:
                    q = re.match(r'\(\s*"([\w:-]+)"\s*,', inner[n:])
                    if q:
                        ids.append(q.group(1))
                d += 1
            elif ch in ')]}':
                d -= 1
        if ids:
            yield pg.group(1), [x for x in ids if not x.startswith('pane:')]


class BlocksMatch(unittest.TestCase):
    maxDiff = None

    def test_every_part_drawn_is_in_the_list(self):
        seen = 0
        bad = []
        for app in sorted((HOSTS / 'hearth-ui/apps').iterdir()) + [HOSTS / 'pc-remote-play']:
            if not (app / 'src').is_dir():
                continue
            src = code(app)
            defs = {p: re.findall(r'\w+\(\s*"([\w-]+)"', b) for p, b in DEF.findall(src)}
            for page, ids in calls(src):
                if page not in defs:
                    continue
                seen += 1
                gone = set(ids) - set(defs[page])
                ghost = set(defs[page]) - set(ids)
                if gone:
                    bad.append(f"{app.name} › {page}: drawn but not in its list (it would vanish when another is sized): {sorted(gone)}")
                if ghost:
                    bad.append(f"{app.name} › {page}: in its list but never drawn: {sorted(ghost)}")
        self.assertGreater(seen, 15)
        self.assertEqual(bad, [])


if __name__ == '__main__':
    unittest.main()

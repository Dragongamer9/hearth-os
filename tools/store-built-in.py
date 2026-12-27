#!/usr/bin/env python3
"""Which Store versions the apps built into Hearth from scratch are as new as (also-for.json's "builtIn"): a Store version whose
source is all in this tree. Each part's release says which commit it was built from; GitHub says whether this tree has that commit.
Without this the Store offers an "update" to what's already there, or keeps a real one back.

  store-built-in.py check [LIST]    says what's out of date; exit 1 when something is (before a version goes out)
  store-built-in.py write [LIST]    puts it right in also-for.json

LIST: the Store's list (the store branch's without). Needs gh, and this tree's commit to be on GitHub
(COMMIT in the environment: the commit also-for.json is from, when it isn't this tree's)."""
import json
import os
import re
import subprocess
import sys

ROOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
ALSO = os.path.join(ROOT, "os-bases/scratch/apps/also-for.json")
REPO = os.environ.get("GITHUB_REPOSITORY", "Dragongamer9/hearth-os")


def gh(path, jq):
    r = subprocess.run(["gh", "api", "repos/%s/%s" % (REPO, path), "--jq", jq], capture_output=True, text=True, timeout=60)
    if r.returncode:
        raise RuntimeError("%s: %s" % (path, r.stderr.strip()[-200:]))
    return r.stdout.strip()


def number(v):
    return [int(x) for x in re.findall(r"\d+", v)]


def newest(lst, built, has, source):
    """{id: version} to change. has(commit): this tree has it; source(id, version): the commit it was built from, or ''."""
    out = {}
    for a in lst["apps"]:
        p = a.get("part") or {}
        if p.get("id") in built and number(p["version"]) > number(built[p["id"]]):
            c = source(p["id"], p["version"])
            if c and has(c):
                out[p["id"]] = p["version"]
    return out


def main(argv):
    if len(argv) < 2 or argv[1] not in ("check", "write"):
        print(__doc__)
        return 2
    if len(argv) > 2:
        with open(argv[2], encoding="utf-8") as f:
            lst = json.load(f)
    else:
        lst = json.loads(subprocess.run(["gh", "api", "-H", "Accept: application/vnd.github.raw", "repos/%s/contents/catalog.json?ref=store" % REPO],
                                        capture_output=True, text=True, check=True, timeout=60).stdout)
    head = os.environ.get("COMMIT") or subprocess.run(["git", "-C", ROOT, "rev-parse", "HEAD"], capture_output=True, text=True, check=True).stdout.strip()
    with open(ALSO, encoding="utf-8") as f:
        text = f.read()
    also, known = json.loads(text), {}

    def has(c):
        if c not in known:
            known[c] = gh("compare/%s...%s?per_page=1" % (c, head), ".status") in ("ahead", "identical")
        return known[c]

    def source(i, v):
        m = re.search(r"Built from ([0-9a-f]{40})", gh("releases/tags/part-%s-%s" % (i, v), ".body"))
        return m.group(1) if m else ""
    new = newest(lst, also["builtIn"], has, source)
    for i, v in sorted(new.items()):
        print("%s: %s is built in, the list says %s" % (i, v, also["builtIn"][i]))
    if argv[1] == "write" and new:
        also["builtIn"].update(new)
        with open(ALSO + ".tmp", "w", encoding="utf-8") as f:
            f.write(json.dumps(also, indent=1, ensure_ascii=False) + "\n")
        os.replace(ALSO + ".tmp", ALSO)
        return 0
    print("nothing is out of date" if not new else "%d out of date: tools/store-built-in.py write" % len(new))
    return 1 if new else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
